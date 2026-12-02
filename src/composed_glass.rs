// Ported from the user-supplied Reolink Desktop 0.21.81 / AirPlay compositor.
// SPDX-License-Identifier: AGPL-3.0-only
// Ported from user-supplied AirPlay Desktop 0.3.37.
//! Windows.UI.Composition tray backdrop. The OS host backdrop brush samples
//! the real desktop behind the window (with system-provided blur). Unlike
//! DWMWA_SYSTEMBACKDROP_TYPE, it is a child in our opacity layer.
//! Keep the existing DirectComposition backend as a startup fallback.
use anyhow::{Context, Result};
use std::time::Duration;
use windows::{
    Foundation::TimeSpan,
    System::{DispatcherQueue, DispatcherQueueController},
    UI::Composition::{
        AnimationStopBehavior, CompositionRoundedRectangleGeometry, Compositor,
        Desktop::DesktopWindowTarget, LayerVisual, SpriteVisual, Visual,
    },
    Win32::{
        Foundation::HWND,
        Graphics::Dxgi::IDXGISwapChain1,
        System::WinRT::{
            Composition::{ICompositorDesktopInterop, ICompositorInterop},
            CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
            DispatcherQueueOptions, RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize,
        },
    },
    core::{HSTRING, Interface},
};
use windows_numerics::Vector2;

// Several independent menu HWNDs share the same GUI thread/dispatcher.
struct WinrtContext {
    compositor: Compositor,
    _queue: Option<DispatcherQueueController>,
    _apartment: WinrtApartment,
}
thread_local! { static CONTEXT: std::cell::RefCell<Option<WinrtContext>> = const { std::cell::RefCell::new(None) }; }
struct WinrtApartment;
impl Drop for WinrtApartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

pub struct ComposedGlass {
    target: DesktopWindowTarget,
    layer: LayerVisual,
    backdrop: SpriteVisual,
    ui: SpriteVisual,
    viewport: [u32; 2],
    geometry: CompositionRoundedRectangleGeometry,
    compositor: Compositor,
    enabled: bool,
    hwnd: isize,
}
impl ComposedGlass {
    pub fn new(hwnd: isize, chain: &IDXGISwapChain1, size: [u32; 2]) -> Result<Self> {
        let compositor = CONTEXT.with(|slot| -> Result<Compositor> {
            let mut context = slot.borrow_mut();
            if context.is_none() {
                unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.context("WinRT GUI apartment")?;
                let apartment = WinrtApartment;
                let queue = if DispatcherQueue::GetForCurrentThread().is_ok() {
                    None
                } else {
                    Some(
                        unsafe {
                            CreateDispatcherQueueController(DispatcherQueueOptions {
                                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                                threadType: DQTYPE_THREAD_CURRENT,
                                apartmentType: DQTAT_COM_NONE,
                            })
                        }
                        .context("CreateDispatcherQueueController")?,
                    )
                };
                let compositor = Compositor::new().context("Windows Composition activation")?;
                *context = Some(WinrtContext {
                    compositor,
                    _queue: queue,
                    _apartment: apartment,
                });
            }
            Ok(context
                .as_ref()
                .expect("WinRT context initialized")
                .compositor
                .clone())
        })?;
        let interop: ICompositorInterop = compositor.cast()?;
        let desktop: ICompositorDesktopInterop = compositor.cast()?;
        let layer = compositor.CreateLayerVisual()?;
        let dimensions = Vector2::new(size[0] as f32, size[1] as f32);
        layer.SetSize(dimensions)?;
        // Group opacity (rather than separate opacity on each child) keeps
        // foreground and backdrop in sync for the entire transition.
        layer.SetOpacity(0.)?;
        let geometry = compositor.CreateRoundedRectangleGeometry()?;
        geometry.SetSize(dimensions)?;
        geometry.SetCornerRadius(Vector2::new(8., 8.))?;
        let clip = compositor.CreateGeometricClipWithGeometry(&geometry)?;
        layer.SetClip(&clip)?;
        let backdrop = compositor.CreateSpriteVisual()?;
        backdrop.SetRelativeSizeAdjustment(Vector2::new(1., 1.))?;
        backdrop.SetBrush(&compositor.CreateHostBackdropBrush()?)?;
        let ui = compositor.CreateSpriteVisual()?;
        // The UI sprite tracks the allocated swap chain, not the visible clip.
        // Never stretch controls as the native tray window changes height.
        ui.SetSize(dimensions)?;
        let surface = unsafe { interop.CreateCompositionSurfaceForSwapChain(chain) }?;
        ui.SetBrush(&compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        let children = layer.Children()?;
        children.InsertAtBottom(&backdrop)?;
        children.InsertAtTop(&ui)?;
        // Attach last: a failed setup must leave no competing root visual.
        let target = unsafe { desktop.CreateDesktopWindowTarget(HWND(hwnd as _), true) }?;
        if let Err(e) = target.SetRoot(&layer) {
            let _ = target.Close();
            return Err(e.into());
        }
        Ok(Self {
            target,
            layer,
            backdrop,
            ui,
            viewport: size,
            geometry,
            compositor,
            enabled: true,
            hwnd,
        })
    }
    pub fn set_corner_radius(&self, radius: f32) -> Result<()> {
        self.geometry
            .SetCornerRadius(Vector2::new(radius, radius))?;
        Ok(())
    }
    pub fn resize_canvas(&self, size: [u32; 2]) -> Result<()> {
        self.ui
            .SetSize(Vector2::new(size[0] as f32, size[1] as f32))?;
        Ok(())
    }
    pub fn resize_viewport(&mut self, size: [u32; 2]) -> Result<()> {
        if self.viewport == size {
            return Ok(());
        }
        let dimensions = Vector2::new(size[0] as f32, size[1] as f32);
        self.layer.SetSize(dimensions)?;
        self.geometry.SetSize(dimensions)?;
        self.viewport = size;
        Ok(())
    }
    pub fn backdrop_visible(&mut self, visible: bool) -> Result<()> {
        if self.enabled != visible {
            self.backdrop.SetIsVisible(visible)?;
            self.enabled = visible;
        }
        Ok(())
    }
    pub fn set_opacity(&self, alpha: f32) -> Result<()> {
        let _ = self.layer.StopAnimation(&HSTRING::from("Opacity"));
        self.layer.SetOpacity(alpha.clamp(0., 1.))?;
        Ok(())
    }
    pub fn animate(&self, from: f32, to: f32, duration: Duration) -> Result<()> {
        let animation = self.compositor.CreateScalarKeyFrameAnimation()?;
        let easing = self.compositor.CreateLinearEasingFunction()?;
        animation.InsertKeyFrame(0., from)?;
        animation.InsertKeyFrameWithEasingFunction(1., to, &easing)?;
        animation.SetDuration(TimeSpan {
            Duration: (duration.as_nanos() / 100) as i64,
        })?;
        animation.SetStopBehavior(AnimationStopBehavior::SetToFinalValue)?;
        self.layer
            .StartAnimation(&HSTRING::from("Opacity"), &animation)?;
        Ok(())
    }
}
impl Drop for ComposedGlass {
    fn drop(&mut self) {
        let _ = self.target.SetRoot(None::<&Visual>);
        let _ = self.target.Close();
        crate::glass::disable_composed_backdrop(self.hwnd);
    }
}

// Release only after all popup layers have been dropped, before GUI COM teardown.
pub(crate) fn shutdown() {
    CONTEXT.with(|slot| {
        drop(slot.borrow_mut().take());
    });
}
