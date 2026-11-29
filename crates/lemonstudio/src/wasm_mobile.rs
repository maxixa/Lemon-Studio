//! WASM touch, mobile UI, VFS, WebMIDI, and JS FFI bridge.

#[cfg(target_arch = "wasm32")]
pub fn wasm_tick() {
    os_session::wasm_tick();
    nih_plug::drain_wasm_tasks();
}

#[cfg(target_arch = "wasm32")]
pub fn set_ui_scale_pct(pct: u32) {
    if pct == 0 {
        os_app::settings_file::store().write("main_gui_scaling", "System");
    } else {
        os_app::settings_file::store().write("main_gui_scaling", &format!("{pct}%"));
    }
    crate::wake_ui();
}

#[cfg(target_arch = "wasm32")]
pub fn get_ui_scale_pct() -> u32 {
    let store = os_app::settings_file::store();
    let s = store.text("main_gui_scaling").unwrap_or_else(|| {
        os_app::prefs::choice(&os_session::prefs::MAIN_GUI_SCALING).to_string()
    });
    s.strip_suffix('%').and_then(|n| n.parse::<u32>().ok()).unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_DROPS: std::sync::Mutex<Vec<(std::path::PathBuf, Option<(f64, f64)>)>> = std::sync::Mutex::new(Vec::new());

#[cfg(target_arch = "wasm32")]
pub fn queue_wasm_drop(name: &str, pos: Option<(f64, f64)>) {
    if let Ok(mut q) = WASM_DROPS.lock() {
        q.push((std::path::PathBuf::from(name), pos));
    }
    crate::wake_ui();
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn take_wasm_drops() -> Vec<(std::path::PathBuf, Option<(f64, f64)>)> {
    WASM_DROPS.lock().ok().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_V_CTRL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_V_SHIFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_V_ALT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_V_RCLICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_TOUCH_ACTIVE_RIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
thread_local! {
    pub(crate) static WASM_PAN_TOUCH: std::cell::RefCell<Option<(u64, (f64, f64))>> = const { std::cell::RefCell::new(None) };
}
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_TEXT_BYPASS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_EDIT_EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_EDIT_STATE: std::sync::Mutex<Option<os_app::app::TextEditState>> = std::sync::Mutex::new(None);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_V_RCLICK_ONESHOT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_LP_ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_HAND_MODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_HAPTIC_EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_LP_RING: std::sync::Mutex<Option<(f64, f64, f32)>> = std::sync::Mutex::new(None);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_CTX_EPOCH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_MOBILE_CTX: std::sync::Mutex<Option<(os_app::app::MobileCtx, u8)>> = std::sync::Mutex::new(None);
#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub(crate) enum WasmAction {
    SyncMods,
    TogglePlay,
    Undo,
    Redo,
    SetEditText(String),
    CommitEdit,
    SendKey { key: os_app::keys::Key, ctrl: bool, shift: bool, alt: bool },
    MobileZoom { axis: String, mode: String, val: f32 },
    MobileAct(String),
    MobileNote { tag: u8, row: Option<usize>, key: u16, vel: u8, on: bool },
    MobileAllNotesOff,
    SetMobileFocus(bool),
    VfsOpen(String),
    VfsLoadSample(String),
    AutosaveNow,
    ExportZipNow,
    WebMidi { dev: String, bytes: Vec<u8> },
}
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_ACTIONS: std::sync::Mutex<Vec<WasmAction>> = std::sync::Mutex::new(Vec::new());
#[cfg(target_arch = "wasm32")]
pub(crate) fn take_wasm_actions() -> Vec<WasmAction> {
    WASM_ACTIONS.lock().ok().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}
#[cfg(target_arch = "wasm32")]
pub fn set_touch_mods(ctrl: bool, shift: bool, alt: bool, rclick: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    WASM_V_CTRL.store(ctrl, Relaxed);
    WASM_V_SHIFT.store(shift, Relaxed);
    WASM_V_ALT.store(alt, Relaxed);
    WASM_V_RCLICK.store(rclick, Relaxed);
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::SyncMods); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_toggle_play() {
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::TogglePlay); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_trigger_undo() {
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::Undo); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_trigger_redo() {
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::Redo); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn set_hand_mode(on: bool) {
    WASM_HAND_MODE.store(on, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(target_arch = "wasm32")]
pub fn set_text_bypass(on: bool) {
    WASM_TEXT_BYPASS.store(on, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_edit_epoch() -> u32 {
    WASM_EDIT_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_edit_state() -> Option<os_app::app::TextEditState> {
    WASM_EDIT_STATE.lock().ok().and_then(|g| g.clone())
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_set_edit_text(text: String) {
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::SetEditText(text)); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_commit_edit() {
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::CommitEdit); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_send_key(kind: &str, text: &str, ctrl: bool, shift: bool, alt: bool) {
    use os_app::keys::{Key, NamedKey};
    let key = match kind {
        "enter" => Key::Named(NamedKey::Enter),
        "escape" => Key::Named(NamedKey::Escape),
        "backspace" => Key::Named(NamedKey::Backspace),
        "delete" => Key::Named(NamedKey::Delete),
        "tab" => Key::Named(NamedKey::Tab),
        "space" => Key::Named(NamedKey::Space),
        "left" => Key::Named(NamedKey::ArrowLeft),
        "right" => Key::Named(NamedKey::ArrowRight),
        "up" => Key::Named(NamedKey::ArrowUp),
        "down" => Key::Named(NamedKey::ArrowDown),
        "char" if !text.is_empty() => Key::Character(text.to_string()),
        _ => return,
    };
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::SendKey { key, ctrl, shift, alt });
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn set_touch_rclick_mode(mode: u8) {
    use std::sync::atomic::Ordering::Relaxed;
    WASM_V_RCLICK.store(mode != 0, Relaxed);
    WASM_V_RCLICK_ONESHOT.store(mode == 1, Relaxed);
    if let Ok(mut q) = WASM_ACTIONS.lock() { q.push(WasmAction::SyncMods); }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn set_long_press_rclick(on: bool) {
    WASM_LP_ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_zoom(axis: &str, mode: &str, val: f32) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::MobileZoom { axis: axis.to_string(), mode: mode.to_string(), val });
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_act(cmd: &str) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::MobileAct(cmd.to_string()));
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_ctx_epoch() -> u32 {
    WASM_CTX_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_ctx() -> Option<(os_app::app::MobileCtx, u8)> {
    WASM_MOBILE_CTX.lock().ok().and_then(|g| g.clone())
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_haptic_epoch() -> u32 {
    WASM_HAPTIC_EPOCH.load(std::sync::atomic::Ordering::Relaxed)
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_lp_ring() -> Option<(f64, f64, f32)> {
    WASM_LP_RING.lock().ok().and_then(|g| *g)
}
#[cfg(target_arch = "wasm32")]
pub(crate) static WASM_MOBILE_PADS_CACHE: std::sync::Mutex<(u64, Vec<os_app::app::MobilePad>, Vec<os_app::app::MobilePad>)> =
    std::sync::Mutex::new((u64::MAX, Vec::new(), Vec::new()));
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_note(tag: u8, row: i32, key: u16, vel: u8, on: bool) {
    let row_opt = (row >= 0).then_some(row as usize);
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::MobileNote { tag, row: row_opt, key, vel, on });
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_all_notes_off() {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::MobileAllNotesOff);
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn set_mobile_focus(on: bool) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::SetMobileFocus(on));
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_vfs_open(path: &str) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::VfsOpen(path.to_string()));
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_vfs_load_sample(path: &str) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::VfsLoadSample(path.to_string()));
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_autosave_now() {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::AutosaveNow);
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_export_zip_now() {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::ExportZipNow);
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_web_midi(dev: &str, bytes: &[u8]) {
    if let Ok(mut q) = WASM_ACTIONS.lock() {
        q.push(WasmAction::WebMidi { dev: dev.to_string(), bytes: bytes.to_vec() });
    }
    crate::wake_ui();
}
#[cfg(target_arch = "wasm32")]
pub fn wasm_mobile_pads(mode: &str) -> Vec<os_app::app::MobilePad> {
    WASM_MOBILE_PADS_CACHE
        .lock()
        .ok()
        .map(|g| if mode == "keys" { g.2.clone() } else { g.1.clone() })
        .unwrap_or_default()
}
