use wasm_bindgen::prelude::*;

fn show_dbg(msg: &str) {
    web_sys::console::error_1(&JsValue::from_str(msg));
    if let Some(el) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("dbg"))
    {
        let prev = el.text_content().unwrap_or_default();
        let next = if prev.is_empty() { msg.to_string() } else { format!("{prev}\n{msg}") };
        el.set_text_content(Some(&next));
    }
}

fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        std::panic::set_hook(Box::new(|info| {
            show_dbg(&format!("PANIC: {info}"));
        }));
    });
}

#[wasm_bindgen]
pub fn start() {
    install_panic_hook();
    lemonstudio::run();
}

#[wasm_bindgen]
pub fn tick() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_tick();
}

#[wasm_bindgen]
pub fn set_ui_scale_pct(pct: u32) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_ui_scale_pct(pct);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = pct;
}

#[wasm_bindgen]
pub fn get_ui_scale_pct() -> u32 {
    #[cfg(target_arch = "wasm32")]
    { lemonstudio::get_ui_scale_pct() }
    #[cfg(not(target_arch = "wasm32"))]
    { 0 }
}

#[wasm_bindgen]
pub fn set_audio_rate(rate: u32) {
    #[cfg(target_arch = "wasm32")]
    os_session::wasm_set_audio_rate(rate);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = rate;
}

#[wasm_bindgen]
pub fn render_audio(frames: usize) -> js_sys::Float32Array {
    #[cfg(target_arch = "wasm32")]
    {
        thread_local! {
            static BUF: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        BUF.with(|b| {
            let Ok(mut buf) = b.try_borrow_mut() else {
                return js_sys::Float32Array::new_with_length((frames * 2) as u32);
            };
            buf.resize(frames * 2, 0.0);
            lemonstudio::wasm_tick();
            if !os_session::wasm_render(&mut buf) {
                buf.fill(0.0);
            }
            js_sys::Float32Array::from(buf.as_slice())
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = frames;
        js_sys::Float32Array::new_with_length(0)
    }
}

#[wasm_bindgen]
pub fn load_file(name: &str, data: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    {
        os_paths::vfs::write(name, data.to_vec());
        lemonstudio::queue_wasm_drop(name, None);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, data);
}

#[wasm_bindgen]
pub fn drop_file_at(name: &str, data: &[u8], client_x: f64, client_y: f64) {
    #[cfg(target_arch = "wasm32")]
    {
        os_paths::vfs::write(name, data.to_vec());
        lemonstudio::queue_wasm_drop(name, Some((client_x, client_y)));
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (name, data, client_x, client_y);
}

#[wasm_bindgen]
pub fn get_file(name: &str) -> Option<js_sys::Uint8Array> {
    #[cfg(target_arch = "wasm32")]
    {
        os_paths::vfs::read(name).map(|b| js_sys::Uint8Array::from(b.as_slice()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = name;
        None
    }
}

#[wasm_bindgen]
pub fn list_vfs_files() -> js_sys::Array {
    let arr = js_sys::Array::new();
    #[cfg(target_arch = "wasm32")]
    for p in os_paths::vfs::list() {
        arr.push(&wasm_bindgen::JsValue::from_str(&p.to_string_lossy()));
    }
    arr
}

#[wasm_bindgen]
pub fn set_touch_mods(ctrl: bool, shift: bool, alt: bool, rclick: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_touch_mods(ctrl, shift, alt, rclick);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (ctrl, shift, alt, rclick);
}

#[wasm_bindgen]
pub fn toggle_play() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_toggle_play();
}

#[wasm_bindgen]
pub fn trigger_undo() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_trigger_undo();
}

#[wasm_bindgen]
pub fn trigger_redo() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_trigger_redo();
}

#[wasm_bindgen]
pub fn set_hand_mode(on: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_hand_mode(on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

#[wasm_bindgen]
pub fn hydrate_file(path: &str, data: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    os_paths::vfs::write_silent(path, data.to_vec());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (path, data);
}

#[wasm_bindgen]
pub fn take_dirty_user_files() -> js_sys::Array {
    let arr = js_sys::Array::new();
    #[cfg(target_arch = "wasm32")]
    for p in os_paths::vfs::take_dirty_user() {
        arr.push(&JsValue::from_str(&p));
    }
    arr
}

#[wasm_bindgen]
pub fn take_downloads() -> js_sys::Array {
    let arr = js_sys::Array::new();
    #[cfg(target_arch = "wasm32")]
    for p in os_paths::vfs::take_downloads() {
        arr.push(&JsValue::from_str(&p));
    }
    arr
}

#[wasm_bindgen]
pub fn set_text_bypass(on: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_text_bypass(on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

#[wasm_bindgen]
pub fn get_text_edit_epoch() -> u32 {
    #[cfg(target_arch = "wasm32")]
    { lemonstudio::wasm_edit_epoch() }
    #[cfg(not(target_arch = "wasm32"))]
    { 0 }
}

#[wasm_bindgen]
pub fn get_text_edit_state() -> JsValue {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(st) = lemonstudio::wasm_edit_state() else { return JsValue::NULL };
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("id"), &JsValue::from_str(st.id));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("text"), &JsValue::from_str(&st.text));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("selectAll"), &JsValue::from_bool(st.select_all));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("multiline"), &JsValue::from_bool(st.multiline));
        obj.into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    { JsValue::NULL }
}

#[wasm_bindgen]
pub fn set_edit_text(text: &str) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_set_edit_text(text.to_string());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = text;
}

#[wasm_bindgen]
pub fn commit_edit_text() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_commit_edit();
}

#[wasm_bindgen]
pub fn send_key(kind: &str, text: &str, ctrl: bool, shift: bool, alt: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_send_key(kind, text, ctrl, shift, alt);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (kind, text, ctrl, shift, alt);
}

#[wasm_bindgen]
pub fn set_touch_rclick_mode(mode: u8) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_touch_rclick_mode(mode);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = mode;
}

#[wasm_bindgen]
pub fn set_long_press_rclick(on: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_long_press_rclick(on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

#[wasm_bindgen]
pub fn mobile_zoom(axis: &str, mode: &str, val: f32) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_mobile_zoom(axis, mode, val);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (axis, mode, val);
}

#[wasm_bindgen]
pub fn mobile_act(cmd: &str) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_mobile_act(cmd);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = cmd;
}

#[wasm_bindgen]
pub fn get_mobile_ctx_epoch() -> u32 {
    #[cfg(target_arch = "wasm32")]
    { lemonstudio::wasm_ctx_epoch() }
    #[cfg(not(target_arch = "wasm32"))]
    { 0 }
}

#[wasm_bindgen]
pub fn get_mobile_ctx() -> JsValue {
    #[cfg(target_arch = "wasm32")]
    {
        let Some((c, rmode)) = lemonstudio::wasm_mobile_ctx() else { return JsValue::NULL };
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("target"), &JsValue::from_str(c.target));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("tool"), &JsValue::from_str(c.tool));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("snap"), &JsValue::from_str(&c.snap));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("hNorm"), &JsValue::from_f64(f64::from(c.h_norm)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("vNorm"), &JsValue::from_f64(f64::from(c.v_norm)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("playing"), &JsValue::from_bool(c.playing));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("songMode"), &JsValue::from_bool(c.song_mode));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("rclickMode"), &JsValue::from_f64(f64::from(rmode)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("shownWins"), &JsValue::from_f64(f64::from(c.shown_wins)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("hud"), &JsValue::from_str(&c.hud));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("fine"), &JsValue::from_bool(c.fine));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("msg"), &JsValue::from_str(&c.msg));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("rec"), &JsValue::from_bool(c.rec));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("metro"), &JsValue::from_bool(c.metro));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("bpm"), &JsValue::from_f64(f64::from(c.bpm)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("tapFlash"), &JsValue::from_f64(f64::from(c.tap_flash)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("padsSig"), &JsValue::from_str(&c.pads_sig.to_string()));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("focusMode"), &JsValue::from_bool(c.focus_mode));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("multiSel"), &JsValue::from_bool(c.multi_sel));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("dirty"), &JsValue::from_bool(c.dirty));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("resizeLock"), &JsValue::from_bool(c.resize_lock));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("velLine"), &JsValue::from_bool(c.vel_line));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("selCount"), &JsValue::from_f64(f64::from(c.sel_count)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanRow"), &JsValue::from_f64(f64::from(c.chan_row)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanName"), &JsValue::from_str(&c.chan_name));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanVol"), &JsValue::from_f64(f64::from(c.chan_vol)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanVolText"), &JsValue::from_str(&c.chan_vol_text));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanPan"), &JsValue::from_f64(f64::from(c.chan_pan)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanPanText"), &JsValue::from_str(&c.chan_pan_text));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanTrack"), &JsValue::from_f64(f64::from(c.chan_track)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanPreset"), &JsValue::from_str(&c.chan_preset));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("chanHasPlugin"), &JsValue::from_bool(c.chan_has_plugin));
        obj.into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    { JsValue::NULL }
}

#[wasm_bindgen]
pub fn get_haptic_epoch() -> u32 {
    #[cfg(target_arch = "wasm32")]
    { lemonstudio::wasm_haptic_epoch() }
    #[cfg(not(target_arch = "wasm32"))]
    { 0 }
}

#[wasm_bindgen]
pub fn trigger_mobile_note(tag: u8, row: i32, key: u16, vel: u8, on: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_mobile_note(tag, row, key, vel, on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (tag, row, key, vel, on);
}

#[wasm_bindgen]
pub fn mobile_all_notes_off() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_mobile_all_notes_off();
}

#[wasm_bindgen]
pub fn set_mobile_focus(on: bool) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::set_mobile_focus(on);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on;
}

#[wasm_bindgen]
pub fn remove_vfs_file(path: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    { os_paths::vfs::remove(path).is_some() }
    #[cfg(not(target_arch = "wasm32"))]
    { let _ = path; false }
}

#[wasm_bindgen]
pub fn open_vfs_file(path: &str) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_vfs_open(path);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = path;
}

#[wasm_bindgen]
pub fn load_sample_to_rack(path: &str) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_vfs_load_sample(path);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = path;
}

#[wasm_bindgen]
pub fn trigger_autosave() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_autosave_now();
}

#[wasm_bindgen]
pub fn get_mobile_pads(mode: &str) -> js_sys::Array {
    let arr = js_sys::Array::new();
    #[cfg(target_arch = "wasm32")]
    for p in lemonstudio::wasm_mobile_pads(mode) {
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("label"), &JsValue::from_str(&p.label));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("row"), &JsValue::from_f64(f64::from(p.row)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("key"), &JsValue::from_f64(f64::from(p.key)));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("color"), &JsValue::from_f64(f64::from(p.color)));
        arr.push(&obj);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = mode;
    arr
}

#[wasm_bindgen]
pub fn write_vfs_file(path: &str, data: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    os_paths::vfs::write(path, data.to_vec());
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (path, data);
}

#[wasm_bindgen]
pub fn export_zipped_project() {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_export_zip_now();
}

#[wasm_bindgen]
pub fn send_midi_bytes(dev: &str, bytes: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    lemonstudio::wasm_web_midi(dev, bytes);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (dev, bytes);
}

#[wasm_bindgen]
pub fn get_lp_ring() -> JsValue {
    #[cfg(target_arch = "wasm32")]
    {
        let Some((x, y, p)) = lemonstudio::wasm_lp_ring() else { return JsValue::NULL };
        let obj = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("x"), &JsValue::from_f64(x));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("y"), &JsValue::from_f64(y));
        let _ = js_sys::Reflect::set(&obj, &JsValue::from_str("p"), &JsValue::from_f64(f64::from(p)));
        obj.into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    { JsValue::NULL }
}
