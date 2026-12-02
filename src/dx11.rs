// Ported from the user-supplied Reolink Desktop 0.21.81 / AirPlay compositor.
//! Native Windows renderer. One D3D11 device, shared egui textures and a
//! premultiplied DXGI composition swap chain per HWND. No EGL/OpenGL runtime.
use anyhow::{Context, Result, anyhow, bail};
use egui::{Color32, TextureFilter, TextureId, TexturesDelta};
use std::{collections::HashMap, mem::size_of};
use windows::{
    Win32::{
        Foundation::{HMODULE, HWND, RECT},
        Graphics::{
            Direct3D::{Fxc::D3DCompile, *},
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{BOOL, Interface, PCSTR, s},
};

// egui's vertices and font/colour images are gamma-space premultiplied RGBA.
// Blend in the same colour space, without an sRGB render-target conversion.
// This also gives DWM the premultiplied BGRA it expects.
const SHADER: &str = r#"
struct Vertex { float2 pos : POSITION; float2 uv : TEXCOORD0; float4 color : COLOR0; };
struct Pixel { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; float4 color : COLOR0; };
Pixel vs_main(Vertex v) { Pixel p; p.pos=float4(v.pos,0,1); p.uv=v.uv; p.color=v.color; return p; }
Texture2D tex : register(t0);
SamplerState tex_sampler : register(s0);
float4 ps_main(Pixel p) : SV_TARGET { return p.color * tex.Sample(tex_sampler,p.uv); }
"#;
fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    let mut blob = None;
    let mut errors: Option<ID3DBlob> = None;
    unsafe {
        if let Err(e) = D3DCompile(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            PCSTR::null(),
            None,
            None::<&ID3DInclude>,
            entry,
            target,
            0,
            0,
            &mut blob,
            Some(&mut errors),
        ) {
            let detail = errors
                .map(|b| {
                    String::from_utf8_lossy(std::slice::from_raw_parts(
                        b.GetBufferPointer().cast::<u8>(),
                        b.GetBufferSize(),
                    ))
                    .into_owned()
                })
                .unwrap_or_default();
            bail!("D3DCompile: {e}: {detail}");
        }
    }
    blob.context("D3DCompile returned no bytecode")
}
fn bytecode(blob: &ID3DBlob) -> &[u8] {
    unsafe {
        std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [u8; 4],
}
struct Draw {
    texture: TextureId,
    clip: RECT,
    start: u32,
    count: u32,
}
struct Texture {
    resource: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    size: [usize; 2],
    nearest: bool,
}
struct Buffer {
    resource: ID3D11Buffer,
    capacity: usize,
}

pub struct Renderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    factory: IDXGIFactory2,
    composition: IDCompositionDevice,
    layout: ID3D11InputLayout,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    linear: ID3D11SamplerState,
    nearest: ID3D11SamplerState,
    textures: HashMap<TextureId, Texture>,
    vertices: Option<Buffer>,
    indices: Option<Buffer>,
}

// Field order plus Drop detach the visual before the window is destroyed.
enum SurfaceBackend {
    Legacy {
        composition: IDCompositionDevice,
        target: IDCompositionTarget,
        _visual: IDCompositionVisual,
    },
    Composed(crate::composed_glass::ComposedGlass),
}
pub struct Surface {
    backend: SurfaceBackend,
    popup_style: Option<(crate::glass::PopupMaterial, f32)>,
    chain: IDXGISwapChain1,
    view: Option<ID3D11RenderTargetView>,
    size: [u32; 2],
}
impl Surface {
    pub fn composed(&self) -> bool {
        matches!(&self.backend, SurfaceBackend::Composed(_))
    }
    pub fn set_opacity(&self, value: f32) -> bool {
        if let SurfaceBackend::Composed(s) = &self.backend {
            s.set_opacity(value).is_ok()
        } else {
            false
        }
    }
    pub fn animate_opacity(&self, from: f32, to: f32, duration: std::time::Duration) -> bool {
        if let SurfaceBackend::Composed(s) = &self.backend {
            s.animate(from, to, duration).is_ok()
        } else {
            false
        }
    }
    pub fn sync_popup(&mut self, hwnd: isize, scale: f32) {
        let Some(material) = crate::glass::composed_material(hwnd) else {
            return;
        };
        if self.popup_style == Some((material, scale)) {
            return;
        }
        if let SurfaceBackend::Composed(s) = &mut self.backend {
            let radius = if material.rounded { 10. * scale } else { 0. };
            match s
                .backdrop_visible(material.acrylic)
                .and_then(|_| s.set_corner_radius(radius))
            {
                Ok(()) => self.popup_style = Some((material, scale)),
                Err(e) => crate::desktop::trace(&format!("Popup material sync: {e:#}")),
            }
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        if let SurfaceBackend::Legacy {
            target,
            composition,
            ..
        } = &self.backend
        {
            unsafe {
                let _ = target.SetRoot(None::<&IDCompositionVisual>);
                let _ = composition.Commit();
            }
        }
    }
}

impl Renderer {
    pub fn new() -> Result<Self> {
        unsafe {
            let mut device = None;
            let mut ctx = None;
            D3D11CreateDevice(
                None::<&IDXGIAdapter>,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )
            .context("D3D11CreateDevice (hardware FL11)")?;
            let device = device.context("D3D11 device missing")?;
            let ctx = ctx.context("D3D11 context missing")?;
            let dxgi: IDXGIDevice = device.cast()?;
            let adapter = dxgi.GetAdapter()?;
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            let composition: IDCompositionDevice =
                DCompositionCreateDevice(&dxgi).context("DCompositionCreateDevice")?;
            let desc = adapter.GetDesc()?;
            let adapter_name = String::from_utf16_lossy(&desc.Description)
                .trim_end_matches('\0')
                .to_owned();
            let vs_blob = compile(s!("vs_main"), s!("vs_4_0"))?;
            let ps_blob = compile(s!("ps_main"), s!("ps_4_0"))?;
            let input = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("POSITION"),
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    AlignedByteOffset: 0,
                    ..Default::default()
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("TEXCOORD"),
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    AlignedByteOffset: 8,
                    ..Default::default()
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: s!("COLOR"),
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    AlignedByteOffset: 16,
                    ..Default::default()
                },
            ];
            let mut layout = None;
            let mut vs = None;
            let mut ps = None;
            device.CreateInputLayout(&input, bytecode(&vs_blob), Some(&mut layout))?;
            device.CreateVertexShader(
                bytecode(&vs_blob),
                None::<&ID3D11ClassLinkage>,
                Some(&mut vs),
            )?;
            device.CreatePixelShader(
                bytecode(&ps_blob),
                None::<&ID3D11ClassLinkage>,
                Some(&mut ps),
            )?;
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend = None;
            device.CreateBlendState(&blend_desc, Some(&mut blend))?;
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ScissorEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            let sampler = |filter| -> Result<ID3D11SamplerState> {
                let mut s = None;
                device.CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: filter,
                        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                        MaxAnisotropy: 1,
                        ComparisonFunc: D3D11_COMPARISON_ALWAYS,
                        MaxLOD: f32::MAX,
                        ..Default::default()
                    },
                    Some(&mut s),
                )?;
                s.context("CreateSamplerState")
            };
            let linear = sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR)?;
            let nearest = sampler(D3D11_FILTER_MIN_MAG_MIP_POINT)?;
            let info = format!(
                "renderer=NativeD3D11 adapter={adapter_name} composition=DirectComposition alpha=PremultipliedBGRA feature_level=11_0"
            );
            crate::desktop::trace(&info);
            crate::glass::set_renderer_info(info);
            Ok(Self {
                device,
                ctx,
                factory,
                composition,
                layout: layout.context("input layout")?,
                vs: vs.context("vertex shader")?,
                ps: ps.context("pixel shader")?,
                blend: blend.context("blend state")?,
                raster: raster.context("raster state")?,
                linear,
                nearest,
                textures: HashMap::new(),
                vertices: None,
                indices: None,
            })
        }
    }
    pub fn surface(&self, hwnd: isize, size: [u32; 2], popup: bool) -> Result<Surface> {
        unsafe {
            let size = [size[0].max(1), size[1].max(1)];
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size[0],
                Height: size[1],
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: BOOL(0),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let chain = self
                .factory
                .CreateSwapChainForComposition(&self.device, &desc, None::<&IDXGIOutput>)
                .context("CreateSwapChainForComposition")?;
            let view = self.target(&chain)?;
            self.ctx.ClearRenderTargetView(&view, &[0.; 4]);
            chain.Present(0, DXGI_PRESENT(0)).ok()?;
            if popup && std::env::var_os("BIOS_MANAGER_LEGACY_ACRYLIC").is_none() {
                match crate::glass::enable_composed_backdrop(hwnd)
                    .and_then(|_| crate::composed_glass::ComposedGlass::new(hwnd, &chain, size))
                {
                    Ok(s) => {
                        crate::desktop::trace(&format!(
                            "Popup hwnd=0x{hwnd:X} WinRT LayerVisual + HostBackdropBrush (full fade, tint=176/255)"
                        ));
                        return Ok(Surface {
                            backend: SurfaceBackend::Composed(s),
                            popup_style: None,
                            chain,
                            view: Some(view),
                            size,
                        });
                    }
                    Err(e) => {
                        crate::desktop::trace(&format!(
                            "Popup WinRT unavailable, legacy Acrylic: {e:#}"
                        ));
                        crate::glass::disable_composed_backdrop(hwnd);
                    }
                }
            }
            let target = self
                .composition
                .CreateTargetForHwnd(HWND(hwnd as _), true)
                .context("CreateTargetForHwnd")?;
            let visual = self.composition.CreateVisual()?;
            visual.SetContent(&chain)?;
            target.SetRoot(&visual)?;
            self.composition.Commit()?;
            crate::desktop::trace(&format!(
                "DComp surface hwnd=0x{hwnd:X} {}x{} alpha=PREMULTIPLIED",
                size[0], size[1]
            ));
            Ok(Surface {
                backend: SurfaceBackend::Legacy {
                    composition: self.composition.clone(),
                    target,
                    _visual: visual,
                },
                popup_style: None,
                chain,
                view: Some(view),
                size,
            })
        }
    }
    unsafe fn target(&self, chain: &IDXGISwapChain1) -> Result<ID3D11RenderTargetView> {
        let texture: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut view = None;
        self.device
            .CreateRenderTargetView(&texture, None, Some(&mut view))?;
        view.context("CreateRenderTargetView")
    }
    fn resize(&self, s: &mut Surface, size: [u32; 2]) -> Result<()> {
        unsafe {
            if s.size == size && s.view.is_some() {
                return Ok(());
            }
            self.ctx.ClearState();
            s.view.take();
            self.ctx.Flush();
            s.chain
                .ResizeBuffers(
                    2,
                    size[0],
                    size[1],
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )
                .context("ResizeBuffers")?;
            s.view = Some(self.target(&s.chain)?);
            s.size = size;
            if let SurfaceBackend::Composed(layer) = &mut s.backend {
                layer.resize_canvas(size)?;
                layer.resize_viewport(size)?;
            }
            Ok(())
        }
    }
    fn update_textures(&mut self, delta: &TexturesDelta) -> Result<()> {
        unsafe {
            // Unbind previous SRVs before modifying a texture used by the last viewport.
            self.ctx.PSSetShaderResources(0, Some(&[None]));
            for (id, d) in &delta.set {
                let [w, h] = d.image.size();
                if w == 0 || h == 0 || w > 16384 || h > 16384 {
                    bail!("Invalid texture size {w}x{h}");
                }
                let pixels: &[Color32] = match &d.image {
                    egui::ImageData::Color(i) => &i.pixels,
                };
                if pixels.len() != w * h {
                    bail!("Invalid texture pixel count");
                }
                // Color32 is four RGBA bytes (repr(C)); no per-camera extra conversion.
                let ptr = pixels.as_ptr().cast();
                let pitch = (w * 4) as u32;
                let nearest = d.options.magnification == TextureFilter::Nearest
                    && d.options.minification == TextureFilter::Nearest;
                if let Some([x, y]) = d.pos {
                    let t = self
                        .textures
                        .get_mut(id)
                        .ok_or_else(|| anyhow!("Missing texture for partial update {id:?}"))?;
                    if x.saturating_add(w) > t.size[0] || y.saturating_add(h) > t.size[1] {
                        bail!("Texture patch outside bounds");
                    }
                    let rect = D3D11_BOX {
                        left: x as u32,
                        top: y as u32,
                        front: 0,
                        right: (x + w) as u32,
                        bottom: (y + h) as u32,
                        back: 1,
                    };
                    self.ctx
                        .UpdateSubresource(&t.resource, 0, Some(&rect), ptr, pitch, 0);
                    t.nearest = nearest;
                } else if let Some(t) = self.textures.get_mut(id).filter(|t| t.size == [w, h]) {
                    // Reuse GPU allocation for live video frames of the same size.
                    self.ctx
                        .UpdateSubresource(&t.resource, 0, None, ptr, pitch, 0);
                    t.nearest = nearest;
                } else {
                    let desc = D3D11_TEXTURE2D_DESC {
                        Width: w as u32,
                        Height: h as u32,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        ..Default::default()
                    };
                    let data = D3D11_SUBRESOURCE_DATA {
                        pSysMem: ptr,
                        SysMemPitch: pitch,
                        SysMemSlicePitch: 0,
                    };
                    let mut resource = None;
                    self.device
                        .CreateTexture2D(&desc, Some(&data), Some(&mut resource))?;
                    let resource = resource.context("CreateTexture2D")?;
                    let mut view = None;
                    self.device
                        .CreateShaderResourceView(&resource, None, Some(&mut view))?;
                    self.textures.insert(
                        *id,
                        Texture {
                            resource,
                            view: view.context("CreateShaderResourceView")?,
                            size: [w, h],
                            nearest,
                        },
                    );
                }
            }
            Ok(())
        }
    }
    pub fn render(
        &mut self,
        s: &mut Surface,
        size: [u32; 2],
        ctx: &egui::Context,
        shapes: Vec<egui::epaint::ClippedShape>,
        ppp: f32,
        delta: TexturesDelta,
        visible: bool,
        capture: Option<&std::path::Path>,
    ) -> Result<()> {
        self.update_textures(&delta)?;
        let result = if visible && size[0] > 0 && size[1] > 0 {
            self.draw(s, size, ctx.tessellate(shapes, ppp), ppp, capture)
        } else {
            Ok(())
        };
        for id in delta.free {
            self.textures.remove(&id);
        }
        result
    }
    fn draw(
        &mut self,
        s: &mut Surface,
        size: [u32; 2],
        primitives: Vec<egui::ClippedPrimitive>,
        ppp: f32,
        capture: Option<&std::path::Path>,
    ) -> Result<()> {
        unsafe {
            self.resize(s, size)?;
            let view = s.view.as_ref().context("missing backbuffer")?;
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            let mut draws = Vec::new();
            for p in primitives {
                let egui::epaint::Primitive::Mesh(m) = p.primitive else {
                    continue;
                };
                if m.indices.is_empty() {
                    continue;
                }
                let clip = clip_rect(p.clip_rect, ppp, size);
                if clip.right <= clip.left || clip.bottom <= clip.top {
                    continue;
                }
                let base = vertices.len() as u32;
                let start = indices.len() as u32;
                let count = m.indices.len() as u32;
                vertices.extend(m.vertices.iter().map(|v| Vertex {
                    pos: [
                        v.pos.x * ppp * 2. / size[0] as f32 - 1.,
                        1. - v.pos.y * ppp * 2. / size[1] as f32,
                    ],
                    uv: [v.uv.x, v.uv.y],
                    color: v.color.to_array(),
                }));
                indices.extend(m.indices.iter().map(|i| base + *i));
                draws.push(Draw {
                    texture: m.texture_id,
                    clip,
                    start,
                    count,
                });
            }
            self.ctx.ClearRenderTargetView(view, &[0.; 4]);
            if !draws.is_empty() {
                upload(
                    &self.device,
                    &self.ctx,
                    &mut self.vertices,
                    &vertices,
                    D3D11_BIND_VERTEX_BUFFER,
                )?;
                upload(
                    &self.device,
                    &self.ctx,
                    &mut self.indices,
                    &indices,
                    D3D11_BIND_INDEX_BUFFER,
                )?;
                let vb = Some(self.vertices.as_ref().unwrap().resource.clone());
                let stride = size_of::<Vertex>() as u32;
                let offset = 0;
                self.ctx
                    .IASetVertexBuffers(0, 1, Some(&vb), Some(&stride), Some(&offset));
                self.ctx.IASetIndexBuffer(
                    &self.indices.as_ref().unwrap().resource,
                    DXGI_FORMAT_R32_UINT,
                    0,
                );
                self.ctx.IASetInputLayout(&self.layout);
                self.ctx
                    .IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                self.ctx.VSSetShader(&self.vs, None);
                self.ctx.PSSetShader(&self.ps, None);
                self.ctx.RSSetState(&self.raster);
                self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                    TopLeftX: 0.,
                    TopLeftY: 0.,
                    Width: size[0] as f32,
                    Height: size[1] as f32,
                    MinDepth: 0.,
                    MaxDepth: 1.,
                }]));
                self.ctx.OMSetRenderTargets(
                    Some(&[Some(view.clone())]),
                    None::<&ID3D11DepthStencilView>,
                );
                self.ctx.OMSetBlendState(&self.blend, None, u32::MAX);
                for d in draws {
                    let Some(t) = self.textures.get(&d.texture) else {
                        continue;
                    };
                    self.ctx.RSSetScissorRects(Some(&[d.clip]));
                    self.ctx
                        .PSSetShaderResources(0, Some(&[Some(t.view.clone())]));
                    self.ctx.PSSetSamplers(
                        0,
                        Some(&[Some(if t.nearest {
                            self.nearest.clone()
                        } else {
                            self.linear.clone()
                        })]),
                    );
                    self.ctx.DrawIndexed(d.count, d.start, 0);
                }
                self.ctx.PSSetShaderResources(0, Some(&[None]));
                self.ctx
                    .OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
            }
            // The root scheduler provides pacing; don't block on a separate vblank
            // for every cascading menu. Flip-model Present unbinds the backbuffer.
            if let Some(path) = capture {
                self.capture(s, size, path)?;
            }
            s.chain
                .Present(0, DXGI_PRESENT(0))
                .ok()
                .context("DXGI Present")?;
            Ok(())
        }
    }
    unsafe fn capture(&self, s: &Surface, size: [u32; 2], path: &std::path::Path) -> Result<()> {
        let source: ID3D11Texture2D = s.chain.GetBuffer(0)?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        source.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        desc.MiscFlags = 0;
        let mut staging = None;
        self.device
            .CreateTexture2D(&desc, None, Some(&mut staging))?;
        let staging = staging.context("Screenshot staging texture")?;
        self.ctx.CopyResource(&staging, &source);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx
            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
        let mut rgba = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
        for y in 0..size[1] as usize {
            let row = std::slice::from_raw_parts(
                mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize),
                size[0] as usize * 4,
            );
            for px in row.chunks_exact(4) {
                let a = px[3];
                let unpremul = |v: u8| {
                    if a == 0 {
                        0
                    } else {
                        ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
                    }
                };
                rgba.extend_from_slice(&[unpremul(px[2]), unpremul(px[1]), unpremul(px[0]), a]);
            }
        }
        self.ctx.Unmap(&staging, 0);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        image::save_buffer(path, &rgba, size[0], size[1], image::ColorType::Rgba8)?;
        Ok(())
    }
}
unsafe fn upload<T: Copy>(
    device: &ID3D11Device,
    ctx: &ID3D11DeviceContext,
    slot: &mut Option<Buffer>,
    values: &[T],
    bind: D3D11_BIND_FLAG,
) -> Result<()> {
    let bytes = std::mem::size_of_val(values);
    if bytes == 0 {
        return Ok(());
    }
    if slot.as_ref().is_none_or(|b| b.capacity < bytes) {
        let capacity = bytes
            .checked_next_power_of_two()
            .context("buffer too large")?
            .max(4096);
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: u32::try_from(capacity)?,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: bind.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut resource = None;
        device.CreateBuffer(&desc, None, Some(&mut resource))?;
        *slot = Some(Buffer {
            resource: resource.context("CreateBuffer")?,
            capacity,
        });
    }
    let b = slot.as_ref().unwrap();
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    ctx.Map(&b.resource, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map))?;
    std::ptr::copy_nonoverlapping(values.as_ptr().cast::<u8>(), map.pData.cast::<u8>(), bytes);
    ctx.Unmap(&b.resource, 0);
    Ok(())
}
fn clip_rect(r: egui::Rect, ppp: f32, size: [u32; 2]) -> RECT {
    RECT {
        left: (r.min.x * ppp).floor().clamp(0., size[0] as f32) as i32,
        top: (r.min.y * ppp).floor().clamp(0., size[1] as f32) as i32,
        right: (r.max.x * ppp).ceil().clamp(0., size[0] as f32) as i32,
        bottom: (r.max.y * ppp).ceil().clamp(0., size[1] as f32) as i32,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vertex_layout() {
        assert_eq!(size_of::<Vertex>(), 20);
        assert_eq!(size_of::<Color32>(), 4);
    }
    #[test]
    fn clip_is_dpi_scaled_and_bounded() {
        let r = clip_rect(
            egui::Rect::from_min_max(egui::pos2(-3., 2.), egui::pos2(100., 50.)),
            1.5,
            [90, 60],
        );
        assert_eq!((r.left, r.top, r.right, r.bottom), (0, 3, 90, 60));
    }
}
