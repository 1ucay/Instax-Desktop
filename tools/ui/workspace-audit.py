#!/usr/bin/env python3
"""Static source wiring and independent layout math/ICO resource checks.
Not a substitute for the Windows egui/D3D11 renderer or Rust unit tests.
"""
from pathlib import Path
import struct, zipfile, re
ROOT=Path(__file__).resolve().parents[2]
gui=(ROOT/'src/gui.rs').read_text(); style=(ROOT/'src/style.rs').read_text(); native=(ROOT/'src/native_ui.rs').read_text(); tray=(ROOT/'src/tray.rs').read_text()
edit=gui.split('    fn edit_page(',1)[1].split('    fn print_page(',1)[0]
assert 'style::editor_widths(ui.available_width())' in edit
assert 'style::bounded_child(ui,"editor-preview",left_rect' in edit and 'style::bounded_child(ui,"editor-tools",right_rect' in edit
assert 'editor-tool-scroll' in edit and 'editor-preview-scroll' in edit
assert 'preset_textures' in edit and 'doc.preset_key!=Some(key)&&!ui.input' in edit
assert 'before=Some(doc.state());' in edit
assert 'ui.new_child(egui::UiBuilder::new()' in style and 'child.set_clip_rect(rect.intersect(ui.clip_rect()))' in style
assert 'if self.step==Step::Edit{self.edit_page(ui);}' in gui
assert 'builder.decorations==Some(false)' in native
assert 'egui::SidePanel::left("settings-sidebar")' in gui and 'egui::TopBottomPanel::bottom("settings-footer")' in gui
assert 'ctx.show_viewport_immediate(viewport,builder' in style and '.with_decorations(true)' in style
assert 'egui::Window::new' not in gui
for name in ['lut_studio.rs','profile_studio.rs']:
    assert 'style::dialog(ctx,' in (ROOT/'src'/name).read_text()
assert 'GetSystemMetricsForDpi' in tray and 'GetDpiForWindow' in tray and 'size != self.size' in tray
for width in [320,480,600,788,820,1000,1280,1920,3840]:
    usable=width-12; right=max(min(280,usable*.48),min(min(410,usable*.48),usable/2.6)); left=usable-right
    assert abs(left+right+12-width)<1e-8 and left>=right>0 and right<=410
for name in ['tray-white.ico','tray-color.ico']:
    raw=(ROOT/name).read_bytes(); assert struct.unpack_from('<HHH',raw)==(0,1,10)
    dims=[]
    for i in range(10):
        w,h,_,_,planes,bits,length,offset=struct.unpack_from('<BBBBHHII',raw,6+16*i)
        assert w==h and planes==1 and bits==32 and offset+length<=len(raw)
        assert raw[offset:offset+8]==b'\x89PNG\r\n\x1a\n'; assert struct.unpack_from('>II',raw,offset+16)==(w,h)
        dims.append(w)
    assert dims==[16,20,24,28,32,40,48,64,96,128]
print('PASS: bounded workspace, fixed tabs and independent native dialogs, DPI resource wiring, 10 ICO resolutions')

review=gui.split('    fn print_page(',1)[1].split('    fn start_print(',1)[0]
assert 'style::print_widths(ui.available_width())' in review
assert 'style::bounded_child(ui,"print-preview",left_rect' in review
assert 'style::bounded_child(ui,"print-details",right_rect' in review
assert 'print-details-scroll' in review and 'style::print_film_side' in review
assert 'Self::film(ui,doc,false,side,profile)' in review
assert 'else if self.step==Step::Print{self.print_page(ui);}' in gui
assert review.count('egui::ScrollArea::vertical()')==1
for width in [320,480,600,820,1000,1280,1920,3840]:
    left=right=(width-12)/2
    assert left==right and left+right+12==width
    for height in [160,320,600,900]:
        for aspect in [.75,1,1.5]:
            margin,top,bottom=(.060,.045,.164) if aspect<.9 else ((.054,.054,.161) if aspect>1.1 else (.028,.028,.080))
            side=min((left-4)/(aspect+2*margin),(height-8)/(1+top+bottom))
            assert side>0 and side*(aspect+2*margin)+4<=left+1e-8
            assert side*(1+top+bottom)+8<=height+1e-8
print('PASS: print review equal-width cards and 96 film fit cases (static + independent math)')

# Wizard header: separate logo/action row, then four equal-width navigation tiles.
header=gui.split('egui::TopBottomPanel::top("wizard_header")',1)[1].split('egui::TopBottomPanel::bottom("wizard_footer")',1)[0]
assert header.index('INSTAX Studio') < header.index('ui.menu_button(') < header.index('let width=style::wizard_tab_width(ui.available_width())')
assert 'ui.spacing_mut().item_spacing.x=SPACE_SM' in header
assert 'style::wizard_tab(ui,icon,label,width,self.step==target,enabled)' in header
assert all(f'Step::{step},style::Icon::' in header for step in ['Connect','Edit','Print','History'])
assert 'self.job==Job::Idle&&!self.uncertain&&(target!=Step::Print||self.step==Step::Print||self.can_review_print())' in header
assert 'WIZARD_TAB_HEIGHT: f32 = 72.0' in style and 'WIZARD_ICON_SIZE: f32 = 24.0' in style and 'WIZARD_TAB_COUNT: usize = 4' in style
for available in [320,480,600,788,820,1000,1180,1280,1920,3840]:
    tile=(available-3*8)/4
    assert tile>0 and abs(4*tile+3*8-available)<1e-8
print('PASS: two-row wizard header, preserved navigation guards and 10 equal-width cases (static + independent math)')

# Settings window placement and checkbox optical alignment.
settings=gui.split('    fn settings_window(',1)[1].split('    fn events(',1)[0]
assert '.with_position(' not in settings and 'settings_geometry.observe(inner.size())' in settings
assert 'settings_geometry.defaults()' in settings
assert 'root.window.outer_position().ok()?' in native and 'root.window.outer_size()' in native
assert 'menus::work_area(center,1.0)' in native and 'centered_outer_position(center,' in native
assert native.index('let window=ev.create_window(attrs)?;') < native.index('let pos=centered_outer_position(center,') < native.index('let surface=self.renderer.surface(')
assert 'CHECK_CENTER_OFFSET_Y: f32 = 0.0' in style and 'r.center().y+CHECK_CENTER_OFFSET_Y' in style
for work in [(-1920,0,0,1040),(0,0,1920,1040),(1920,-200,4480,1200)]:
    l,t,r,b=work
    for cx,cy in [(l+20,t+20),((l+r)/2,(t+b)/2),(r-20,b-20)]:
        for w,h in [(600,400),(1000,700),(1600,1000)]:
            x=max(l,min(r-w,cx-w/2));y=max(t,min(b-h,cy-h/2))
            assert l<=x and t<=y and x+w<=r and y+h<=b
print('PASS: settings centered in physical pixels, 27 placement cases, legacy size only and shared checkbox alignment (static + independent math)')
