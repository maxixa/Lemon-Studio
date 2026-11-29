//! `wasm32` stub for `frames` when `plugin-windows` is disabled.

use super::*;

pub struct FrameWindow;

impl FrameWindow {
    pub fn new(
        _owner: isize,
        _info: ChannelInfo,
        _editor: (f32, f32),
        _scale: f32,
        _pos: (i32, i32),
        _detached: bool,
    ) -> Result<Self, String> {
        Err("native plugin frame windows are not supported in browser WASM".into())
    }
}

impl Frame for FrameWindow {
    fn detached(&self) -> bool { false }
    fn set_detached(&self, _owner: isize, _on: bool) {}
    fn clip_to(&self, _work: [i32; 4], _covers: &[[i32; 4]]) {}
    fn hwnd(&self) -> isize { 0 }
    fn area(&self) -> *mut std::ffi::c_void { std::ptr::null_mut() }
    fn raise(&self) {}
    fn set_info(&self, _info: ChannelInfo) {}
    fn set_pages(&self, _pages: Vec<PageIcon>, _active: usize) {}
    fn set_resizable(&self, _min: Option<(f32, f32)>) {}
    fn set_page(&self, _page: usize) {}
    fn set_hint(&self, _hint: String) {}
    fn set_preset(&self, _name: Option<String>) {}
    fn scale(&self) -> f32 { 1.0 }
    fn editor_to_screen(&self, x: f32, y: f32) -> (i32, i32) { (x as i32, y as i32) }
    fn set_editor_size(&self, _editor: (f32, f32)) {}
    fn set_strip(&self, _on: bool) {}
    fn take_events(&self) -> Vec<FrameEvent> { Vec::new() }
    fn set_scale(&self, _scale: f32) {}
}

pub fn default_position(_owner: isize, _scale: f32) -> (i32, i32) { (0, 0) }
pub fn stack(_parent: isize, _hwnds: &[isize]) {}
pub fn take_exposed() -> bool { false }
pub fn take_link() -> Vec<(isize, LinkMsg)> { Vec::new() }
pub fn take_keys() -> Vec<KeyMsg> { Vec::new() }
pub fn lift_show(_main: isize, _frame: isize, _origin: (i32, i32), _size: (i32, i32), _pixels: Vec<u32>) {}
pub fn lift_hide() {}
pub fn take_lift_input() -> Vec<LiftInput> { Vec::new() }
pub fn screen_to_main(_x: i32, _y: i32) -> Option<(i32, i32)> { None }
pub fn pointer() -> Option<(i32, i32)> { None }
