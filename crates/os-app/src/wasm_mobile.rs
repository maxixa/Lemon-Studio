//! WASM/mobile UI context, touch editing, VFS, and WebMIDI bridge for `App`.

use super::*;

static WASM_TOUCH_INPUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_touch_input(on: bool) {
    WASM_TOUCH_INPUT.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn touch_input() -> bool {
    WASM_TOUCH_INPUT.load(std::sync::atomic::Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct MobileCtx {
    pub target: &'static str,
    pub tool: &'static str,
    pub snap: String,
    pub h_norm: f32,
    pub v_norm: f32,
    pub playing: bool,
    pub song_mode: bool,
    pub shown_wins: u8,
    pub hud: String,
    pub fine: bool,
    pub msg: String,
    pub rec: bool,
    pub metro: bool,
    pub bpm: f32,
    pub tap_flash: f32,
    pub pads_sig: u64,
    pub focus_mode: bool,
    pub multi_sel: bool,
    pub dirty: bool,
    pub resize_lock: bool,
    pub vel_line: bool,
    pub sel_count: u16,
    pub chan_row: u16,
    pub chan_name: String,
    pub chan_vol: f32,
    pub chan_vol_text: String,
    pub chan_pan: f32,
    pub chan_pan_text: String,
    pub chan_track: u16,
    pub chan_preset: String,
    pub chan_has_plugin: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MobilePad {
    pub label: String,
    pub row: i32,
    pub key: u16,
    pub color: u32,
}

const PL_DEFAULT_ROW_H: f32 = 48.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextEditState {
    pub id: &'static str,
    pub text: String,
    pub select_all: bool,
    pub multiline: bool,
}

impl TextEditState {
    pub(super) fn field(id: &'static str, f: &crate::dialog::Field, multiline: bool) -> Self {
        Self { id, text: f.text.clone(), select_all: f.all, multiline }
    }

    pub(super) fn plain(id: &'static str, s: &str, select_all: bool) -> Self {
        Self { id, text: s.to_string(), select_all, multiline: false }
    }
}

impl App {
    #[cfg(target_arch = "wasm32")]
    pub fn active_text_edit(&self) -> Option<TextEditState> {
        use crate::dialog::Body;
        use crate::filedlg::Focus;
        use crate::project_forms::Form;
        let s = &self.state;
        if let Some(m) = s.dialogs.last() {
            return match &m.body {
                Body::File(f) => match f.focus {
                    Focus::Path => Some(TextEditState::field("file:path", &f.path, false)),
                    Focus::Name if !f.list_focus => Some(TextEditState::field("file:name", &f.name, false)),
                    _ => None,
                },
                Body::Project(form) => match form {
                    Form::Rename(r) => {
                        if r.focus == 1 && r.folder_editable() {
                            Some(TextEditState::field("rename:folder", &r.folder, false))
                        } else {
                            Some(TextEditState::field("rename:name", &r.name, false))
                        }
                    }
                    Form::Save(sf) => match sf.focus {
                        0 => Some(TextEditState::field("save:0", &sf.name, false)),
                        1 => Some(TextEditState::field("save:1", &sf.info[0], false)),
                        2 => Some(TextEditState::field("save:2", &sf.info[1], false)),
                        3 => Some(TextEditState::field("save:3", &sf.info[2], false)),
                        4 => Some(TextEditState::field("save:4", &sf.info[3], false)),
                        _ => None,
                    },
                    Form::Export(ef) => Some(TextEditState::field("export:name", &ef.name, false)),
                    Form::Midi(_) => None,
                },
                _ => None,
            };
        }
        if s.settings.open && s.settings.tab == views::settings::INFO {
            if let Some(e) = &s.settings.info_edit {
                return Some(TextEditState::field("info", &e.text, e.field.multiline()));
            }
        }
        if s.settings.open && s.settings.tab == views::settings::FILE {
            if let Some(e) = &s.settings.folder_edit {
                return Some(TextEditState::field("folder", &e.text, false));
            }
        }
        if s.settings.open && s.settings.tab == views::settings::THEME && self.name_editing() {
            if let Some(e) = &s.settings.name_edit {
                return Some(TextEditState::field("theme", &e.text, false));
            }
        }
        if s.settings.open && s.settings.tab == views::settings::PLUGINS && s.plugdb.finding {
            return Some(TextEditState::plain("plugdb", &s.plugdb.find, false));
        }
        if crate::plugin_palette::has_keys(s) {
            return Some(TextEditState::plain("palette", &s.palette.query, false));
        }
        if let Some(e) = &s.playlist.edit {
            return Some(TextEditState::plain("edit", &e.text, e.sel));
        }
        if let Some(b) = &s.pat_ui.name_box {
            return Some(TextEditState::plain("name_box", &b.text, b.fresh));
        }
        if s.perf.finding {
            return Some(TextEditState::plain("perf", &s.perf.find, false));
        }
        if s.show_browser && s.browser_search_focus {
            return Some(TextEditState::plain("browser", &s.browser_search, false));
        }
        None
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_edit_text(&mut self, text: &str) -> bool {
        use crate::dialog::Body;
        use crate::filedlg::Focus;
        use crate::project_forms::Form;
        let name_editing = self.name_editing();
        let s = &mut self.state;
        let mut changed = false;
        if let Some(m) = s.dialogs.last_mut() {
            match &mut m.body {
                Body::File(f) => match f.focus {
                    Focus::Path => {
                        f.path.set(text);
                        f.status = None;
                        changed = true;
                    }
                    Focus::Name if !f.list_focus => {
                        f.name.set(text);
                        f.status = None;
                        changed = true;
                    }
                    _ => {}
                },
                Body::Project(form) => match form {
                    Form::Rename(r) => {
                        if r.focus == 1 && r.folder_editable() {
                            r.folder.set(text);
                        } else {
                            r.name.set(text);
                        }
                        changed = true;
                    }
                    Form::Save(sf) => {
                        if sf.focus == 0 {
                            sf.name.set(text);
                            changed = true;
                        } else if (1..=4).contains(&sf.focus) {
                            sf.info[(sf.focus - 1) as usize].set(text);
                            changed = true;
                        }
                    }
                    Form::Export(ef) => {
                        ef.name.set(text);
                        changed = true;
                    }
                    Form::Midi(_) => {}
                },
                _ => {}
            }
        } else if s.settings.open && s.settings.tab == views::settings::INFO && s.settings.info_edit.is_some() {
            if let Some(e) = &mut s.settings.info_edit {
                e.text.set(text);
                changed = true;
            }
        } else if s.settings.open && s.settings.tab == views::settings::FILE && s.settings.folder_edit.is_some() {
            if let Some(e) = &mut s.settings.folder_edit {
                e.text.set(text);
                changed = true;
            }
        } else if s.settings.open && s.settings.tab == views::settings::THEME && name_editing {
            if let Some(e) = &mut s.settings.name_edit {
                e.text.set(text);
                changed = true;
            }
        } else if s.settings.open && s.settings.tab == views::settings::PLUGINS && s.plugdb.finding {
            s.plugdb.find = text.to_string();
            s.plugdb.top = 0;
            s.plugdb.refilter();
            changed = true;
        } else if crate::plugin_palette::has_keys(s) {
            s.palette.query = text.to_string();
            s.palette.sel = 0;
            s.palette.scroll = 0.0;
            changed = true;
        } else if let Some(e) = &mut s.playlist.edit {
            e.text = text.to_string();
            e.sel = false;
            changed = true;
        } else if let Some(b) = &mut s.pat_ui.name_box {
            b.text = text.to_string();
            b.fresh = false;
            changed = true;
        } else if s.perf.finding {
            s.perf.find = text.to_string();
            s.perf.scroll = 0;
            changed = true;
        } else if s.show_browser && s.browser_search_focus {
            s.browser_search = text.to_string();
            s.browser_scroll = 0.0;
            changed = true;
        }
        if changed {
            self.invalidate();
        }
        changed
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_target(&self) -> &'static str {
        let s = &self.state;
        let pr = s.z.iter().rposition(|w| *w == Win::PianoRoll);
        let pl = s.z.iter().rposition(|w| *w == Win::Playlist);
        if pr.is_some() && (pl.is_none() || pr > pl) {
            "piano"
        } else {
            "playlist"
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_ctx(&self) -> MobileCtx {
        let s = &self.state;
        let target = self.mobile_target();
        let (tool, snap, h_norm, v_norm) = if target == "piano" {
            let tool = match s.piano.tool {
                piano::Tool::Draw | piano::Tool::Paint => "draw",
                piano::Tool::Select => "select",
                piano::Tool::Slice => "slice",
                piano::Tool::Delete => "erase",
                _ => "other",
            };
            let lo = 6.0f32.ln();
            let hi = 1600.0f32.ln();
            let h = ((s.piano.px_per_beat.clamp(6.0, 1600.0).ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
            let v = ((s.piano.row_h - piano::MIN_ROW) / (piano::MAX_ROW - piano::MIN_ROW)).clamp(0.0, 1.0);
            (tool, s.piano.snap.label().to_string(), h, v)
        } else {
            use crate::playlist::{PlTool, ROW_MAX, ROW_MIN};
            let tool = match s.playlist.tool {
                PlTool::Draw | PlTool::Paint => "draw",
                PlTool::Select => "select",
                PlTool::Slice => "slice",
                PlTool::Delete => "erase",
                _ => "other",
            };
            let lo = 4.0f32.ln();
            let hi = 600.0f32.ln();
            let h = ((s.playlist_bar_w.clamp(4.0, 600.0).ln() - lo) / (hi - lo)).clamp(0.0, 1.0);
            let v = ((s.playlist.row_h - ROW_MIN) / (ROW_MAX - ROW_MIN)).clamp(0.0, 1.0);
            (tool, s.playlist.snap.label().to_string(), h, v)
        };
        let shown_wins = u8::from(s.shown(Win::Playlist))
            | (u8::from(s.shown(Win::ChannelRack)) << 1)
            | (u8::from(s.shown(Win::PianoRoll)) << 2)
            | (u8::from(s.shown(Win::Mixer)) << 3);
        let (hud, fine) = match &self.drag {
            Some(Drag::Knob { .. } | Drag::Fader { .. } | Drag::Tempo { .. }) => {
                #[cfg(target_arch = "wasm32")]
                let f = self.drag_fine.is_some_and(|(x0, _, _)| (self.mouse.0 - x0).abs() >= 40.0) || self.shift;
                #[cfg(not(target_arch = "wasm32"))]
                let f = self.shift;
                (self.hint.to_string(), f)
            }
            Some(
                Drag::RackMixer { .. }
                | Drag::RackLen { .. }
                | Drag::RackLoopLen { .. }
                | Drag::RackDots { .. }
                | Drag::EqGraph { .. }
                | Drag::SongPos { .. }
                | Drag::PrefSlider { .. }
                | Drag::ThemeKnob { .. }
                | Drag::Ppi { .. },
            ) => (self.hint.to_string(), false),
            Some(Drag::RackPaint { .. }) if self.step_swipe.is_some_and(|sw| sw.5) => (self.hint.to_string(), false),
            Some(Drag::Velocity { .. }) => ("Velocity / Event Edit".to_string(), false),
            Some(Drag::VelocityLine { .. }) => (self.hint.to_string(), false),
            _ => (String::new(), false),
        };
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        s.selected_channel.hash(&mut hasher);
        s.session.project.channels.len().hash(&mut hasher);
        for ch in &s.session.project.channels {
            ch.index.hash(&mut hasher);
            ch.name.hash(&mut hasher);
            ch.plugin.hash(&mut hasher);
            ch.color.map(|c| (c.r, c.g, c.b)).hash(&mut hasher);
        }
        MobileCtx {
            target,
            tool,
            snap,
            h_norm,
            v_norm,
            playing: s.session.transport.playing(),
            song_mode: s.song_mode(),
            shown_wins,
            hud,
            fine,
            msg: s.message.clone().unwrap_or_default(),
            rec: s.session.rec.armed,
            metro: crate::metronome::on(),
            bpm: s.tempo() as f32,
            tap_flash: s.tapper.flash,
            pads_sig: hasher.finish(),
            focus_mode: self.mobile_focus,
            multi_sel: self.mobile_multi_sel,
            dirty: self.state.session.dirty || self.unsaved(),
            resize_lock: s.mobile_resize_lock,
            vel_line: s.mobile_vel_line,
            sel_count: if target == "piano" {
                s.piano.selection(s.pattern(), piano::channel(s)).len().min(u16::MAX as usize) as u16
            } else {
                s.playlist.sel.len().min(u16::MAX as usize) as u16
            },
            chan_row: s.selected_channel.min(u16::MAX as usize) as u16,
            chan_name: if s.selected_channel < s.session.project.channels.len() {
                crate::edit::rack::channel_name(&s.session, s.selected_channel)
            } else {
                String::new()
            },
            chan_vol: s.knob(crate::knobs::KnobId::ChanVol(s.selected_channel)),
            chan_vol_text: s.knob_text(crate::knobs::KnobId::ChanVol(s.selected_channel)),
            chan_pan: s.knob(crate::knobs::KnobId::ChanPan(s.selected_channel)),
            chan_pan_text: s.knob_text(crate::knobs::KnobId::ChanPan(s.selected_channel)),
            chan_track: s.session.project.channels.get(s.selected_channel).map_or(0, |c| c.mixer_track),
            chan_preset: s.session.plugins.preset_name(s.selected_channel).unwrap_or_default(),
            chan_has_plugin: s.session.plugins.descriptor(s.selected_channel).is_some(),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn fine_dy(&mut self, x: f32, y: f32, y0: f32) -> (f32, bool) {
        let (x0, last_y, mut eff) = self.drag_fine.unwrap_or((x, y0, 0.0));
        let dy = y - last_y;
        let dx = (x - x0).abs();
        let fine = dx >= 40.0 || self.shift;
        let scale = if dx >= 85.0 { 0.1 } else if fine { 0.25 } else { 1.0 };
        eff += dy * scale;
        self.drag_fine = Some((x0, y, eff));
        (eff, fine)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn touch_scroll_kind(&self) -> u8 {
        if self.drag.is_some() || crate::typein_ui::is_open(&self.state) || crate::remote_ui::is_open(&self.state) {
            return 0;
        }
        let act = self.top_hit(self.mouse.0, self.mouse.1).map(|h| &h.action);
        if self.modal_open() {
            return if matches!(act, Some(Action::Dlg(crate::dialog::DHit::Row(_) | crate::dialog::DHit::List))) { 1 } else { 0 };
        }
        if self.state.playlist.popup.is_some() || self.state.menu_open.is_some() {
            let wide = self.bar(Scroll::Popup).is_some_and(|b| b.max > 0.0) || self.bar(Scroll::PopupSub).is_some_and(|b| b.max > 0.0);
            if wide && matches!(act, Some(Action::PlPopup(_) | Action::PlPopupSub(_))) {
                return 3;
            }
            return 0;
        }
        match act {
            Some(Action::BrowserList | Action::BrowserRow(_)) => 2,
            Some(Action::Settings(sa))
                if !matches!(
                    sa,
                    views::settings::SAct::Slider(..)
                        | views::settings::SAct::ThemeKnob(_)
                        | views::settings::SAct::Ppi
                        | views::settings::SAct::Midi(_)
                        | views::settings::SAct::Number(_)
                ) =>
            {
                1
            }
            Some(Action::Palette(crate::plugin_palette::PalAct::List | crate::plugin_palette::PalAct::Row(_))) => 1,
            Some(Action::Perf(crate::perf::PerfAct::List | crate::perf::PerfAct::Row(_))) => 1,
            Some(Action::PlPick(_) | Action::PlPickList) => 1,
            _ => 0,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_note(&mut self, tag: u8, row_opt: Option<usize>, key: u16, vel: u8, on: bool) {
        let row = match row_opt {
            Some(r) => r,
            None => self.state.rack.note_row(crate::rack::NoteSrc::Touch, self.state.selected_channel),
        };
        if let Some(i) = self.mobile_held.iter().position(|h| h.0 == tag) {
            let (_, old_row, old_key) = self.mobile_held.remove(i);
            self.state.session.live(crate::session::Live::NoteOff { row: old_row, key: old_key });
            self.step_edit_up(crate::step_edit::Src::Touch(tag));
        }
        if on && vel > 0 && row < self.state.session.project.channels.len() {
            let k = key.min(crate::piano::TOP_KEY as u16);
            let v = vel.clamp(1, 127);
            self.sync_live();
            self.state.session.live(crate::session::Live::NoteOn { row, key: k, velocity: v, midi: 0 });
            self.mobile_held.push((tag, row, k));
            let ch_override = row_opt.and_then(|r| self.state.session.project.channels.get(r).map(|c| c.index));
            self.step_edit_down_with(
                crate::step_edit::Src::Touch(tag),
                k,
                v,
                crate::record::Extra { channel: ch_override, ..Default::default() },
            );
            self.key_tap();
        }
        self.typing_lit_changed();
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_all_notes_off(&mut self) {
        for (tag, row, key) in std::mem::take(&mut self.mobile_held) {
            self.state.session.live(crate::session::Live::NoteOff { row, key });
            self.step_edit_up(crate::step_edit::Src::Touch(tag));
        }
        self.typing_lit_changed();
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_pads(&self, mode: &str) -> Vec<MobilePad> {
        let chs = &self.state.session.project.channels;
        let sel = chs.get(self.state.selected_channel);
        let sel_slice = sel.is_some_and(|c| {
            c.plugin
                .as_deref()
                .is_some_and(|p| {
                    let l = p.to_ascii_lowercase();
                    l.contains("slicer") || l.contains("drum")
                })
        });
        let focused_mode = mode == "keys" || (mode == "auto" && sel_slice);
        let names = ["C5", "C#5", "D5", "D#5", "E5", "F5", "F#5", "G5", "G#5", "A5", "A#5", "B5", "C6", "C#6", "D6", "D#6"];
        let mut out = Vec::with_capacity(16);
        if focused_mode {
            let col = sel.and_then(|c| c.color).map_or(0x4f6b9a, |c| (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b));
            for (i, n) in names.iter().enumerate() {
                let lbl = if sel_slice { format!("S{} ({})", i + 1, n) } else { format!("Pad {} ({})", i + 1, n) };
                out.push(MobilePad { label: lbl, row: -1, key: 60 + i as u16, color: col });
            }
        } else {
            for i in 0..16usize {
                if let Some(ch) = chs.get(i) {
                    let lbl = ch.name.clone().unwrap_or_else(|| format!("Ch {}", ch.index + 1));
                    let col = ch.color.map_or(0x4a5568, |c| (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b));
                    out.push(MobilePad { label: lbl, row: i as i32, key: 60, color: col });
                } else {
                    let k = i - chs.len();
                    let n = names.get(k).copied().unwrap_or("Note");
                    out.push(MobilePad { label: n.to_string(), row: -1, key: 60 + k as u16, color: 0x333947 });
                }
            }
        }
        out
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_mobile_focus(&mut self, on: bool) {
        self.mobile_focus = on;
        if on {
            if let Some(w) = [Win::Playlist, Win::PianoRoll, Win::Mixer]
                .into_iter()
                .max_by_key(|w| self.state.z.iter().position(|z| z == w))
                .filter(|w| self.state.shown(*w))
            {
                if let Some(i) = w.slot() {
                    self.state.wins[i].mini = false;
                    self.state.wins[i].maxed = true;
                }
            }
            self.move_into_workspace();
        }
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn clamp_floating_inside(&mut self) -> bool {
        let work = self.state.work_rect();
        if work.w <= 0.0 || work.h <= 0.0 {
            return false;
        }
        let mut moved = false;
        let r = views::rack::rect(&self.state);
        if r.w > work.w || r.h > work.h {
            let fit = views::rack::snap_size(&self.state, work.w - views::rack::STEP_W / 2.0, work.h - views::rack::ROW_H / 2.0);
            if r.w > work.w && (self.state.rack_size.0 - fit.0).abs() > 0.5 {
                self.state.rack_size.0 = fit.0;
                moved = true;
            }
            if r.h > work.h && (self.state.rack_size.1 - fit.1).abs() > 0.5 {
                self.state.rack_size.1 = fit.1;
                moved = true;
            }
        }
        for p in crate::floating::PLACED.iter() {
            if !self.state.shown(p.win) {
                continue;
            }
            let r = (p.rect)(&self.state);
            let to = crate::win_clamp::inside(r, work, (r.w, r.h));
            let nx = to.x.round();
            let ny = to.y.round();
            let cur = (p.pos)(&self.state);
            if (cur.0 - nx).abs() > 0.5 || (cur.1 - ny).abs() > 0.5 {
                (p.set_pos)(&mut self.state, (nx, ny));
                moved = true;
            }
        }
        moved
    }

    #[cfg(target_arch = "wasm32")]
    pub fn vfs_open(&mut self, path: &str) {
        self.open(PathBuf::from(path));
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn vfs_load_sample(&mut self, path: &str) {
        self.sample_to_channel(path.to_string(), None);
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn autosave_now(&mut self) -> bool {
        matches!(self.save_copy(PathBuf::from("/user/__autosave.flp")), Some(Ok(())))
    }

    #[cfg(target_arch = "wasm32")]
    pub fn export_zip_now(&mut self) {
        let stem = self.state.session.path.as_deref()
            .and_then(|p| p.file_stem())
            .map_or_else(|| "Untitled".to_string(), |s| s.to_string_lossy().into_owned());
        let safe = crate::presets::folder_name(&stem);
        let name = if safe.is_empty() { "Untitled".to_string() } else { safe };
        crate::zipped_ui::export(self, PathBuf::from(format!("/exports/{name}.zip")));
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn web_midi_bytes(&mut self, dev: &str, bytes: &[u8]) {
        if let Some(msg) = crate::midi_in::parse(bytes) {
            let ev = crate::midi_in::Ev {
                dev: std::sync::Arc::from(dev),
                msg,
                at: web_time::Instant::now(),
            };
            self.midi_events(vec![ev]);
            self.invalidate();
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn redo_key(&mut self) {
        let m = crate::history_ui::ctrl_shift_z(&mut self.state);
        self.say(m);
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn set_mobile_zoom(&mut self, axis: &str, mode: &str, val: f32) {
        self.smooth.stop();
        let target = self.mobile_target();
        if target == "piano" {
            let grid = self.piano_grid.unwrap_or_else(|| views::piano::grid_rect(&self.state));
            let g = piano::Geom::new(&self.state, grid);
            let cx = g.grid.cx();
            if axis == "h" {
                match mode {
                    "set" => {
                        let lo = 6.0f32.ln();
                        let hi = 1600.0f32.ln();
                        let new_ppb = (lo + val.clamp(0.0, 1.0) * (hi - lo)).exp().clamp(6.0, 1600.0);
                        let tick = g.tick_at(cx);
                        self.state.piano.px_per_beat = new_ppb;
                        let ppt = new_ppb / f32::from(self.state.session.project.ppq.max(4));
                        self.state.piano.scroll_x = (tick - (cx - g.grid.x) / ppt).max(0.0);
                    }
                    "step" => {
                        let from = self.state.piano.px_per_beat;
                        piano::zoom_time(&mut self.state, &g, cx, from, val);
                    }
                    _ => {
                        let tick = g.tick_at(cx);
                        self.state.piano.px_per_beat = 96.0;
                        let ppt = 96.0 / f32::from(self.state.session.project.ppq.max(4));
                        self.state.piano.scroll_x = (tick - (cx - g.grid.x) / ppt).max(0.0);
                    }
                }
                piano::clamp_scroll(&mut self.state, g.grid.h);
            } else {
                let row = match mode {
                    "set" => piano::MIN_ROW + val.clamp(0.0, 1.0) * (piano::MAX_ROW - piano::MIN_ROW),
                    "step" => self.state.piano.row_h + val * 3.0,
                    _ => piano::ROW,
                };
                piano::set_rows(&mut self.state, g.grid, g.grid.cy(), row);
            }
            self.damage_win(Win::PianoRoll);
        } else {
            use crate::playlist::{ROW_MAX, ROW_MIN};
            let grid = self.pl_grid.unwrap_or(Rect::new(481.0, 150.0, 1400.0, 800.0));
            let cx = grid.cx();
            if axis == "h" {
                let bar = (self.state.playlist_scroll.0 + cx - grid.x) / self.state.playlist_bar_w.max(1.0);
                self.state.playlist_bar_w = match mode {
                    "set" => {
                        let lo = 4.0f32.ln();
                        let hi = 600.0f32.ln();
                        (lo + val.clamp(0.0, 1.0) * (hi - lo)).exp().clamp(4.0, 600.0)
                    }
                    "step" => (self.state.playlist_bar_w * 1.25f32.powf(val)).clamp(4.0, 600.0),
                    _ => views::playlist::BAR_W,
                };
                self.state.playlist_scroll.0 = (bar * self.state.playlist_bar_w - (cx - grid.x)).max(0.0);
            } else {
                match mode {
                    "set" => {
                        let row = ROW_MIN + val.clamp(0.0, 1.0) * (ROW_MAX - ROW_MIN);
                        crate::playlist::set_row_h(&mut self.state, grid, grid.cy(), row);
                    }
                    "step" => crate::playlist::zoom_rows(&mut self.state, grid, grid.cy(), val),
                    _ => crate::playlist::set_row_h(&mut self.state, grid, grid.cy(), PL_DEFAULT_ROW_H),
                }
            }
            self.damage_win(Win::Playlist);
        }
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn mobile_action(&mut self, cmd: &str) {
        use crate::keys::{Key, NamedKey};
        use crate::playlist::{Cmd as PlCmd, PlTool};
        let target = self.mobile_target();
        match cmd {
            "tool:draw" | "tool:select" | "tool:slice" | "tool:erase" => {
                if target == "piano" {
                    let t = match cmd {
                        "tool:draw" => Tool::Draw,
                        "tool:select" => Tool::Select,
                        "tool:slice" => Tool::Slice,
                        _ => Tool::Delete,
                    };
                    self.act(Action::PianoTool(t));
                } else {
                    let t = match cmd {
                        "tool:draw" => PlTool::Draw,
                        "tool:select" => PlTool::Select,
                        "tool:slice" => PlTool::Slice,
                        _ => PlTool::Delete,
                    };
                    self.act(Action::PlTool(t));
                }
            }
            "duplicate" => {
                if target == "piano" {
                    crate::piano_tools::duplicate(&mut self.state);
                } else {
                    self.state.message = crate::playlist::run(self, PlCmd::Duplicate);
                }
            }
            "quantize" => {
                if target == "piano" {
                    self.state.message = crate::piano_tools::run(self, crate::piano_tools::NCmd::Quantize { strength: 100, starts_only: false });
                } else {
                    self.state.message = crate::playlist::run(self, PlCmd::QuantizeStarts);
                }
            }
            "oct_up" | "oct_down" => {
                if target == "piano" {
                    let k = if cmd == "oct_up" { NamedKey::ArrowUp } else { NamedKey::ArrowDown };
                    self.piano_arrow(k, true, false);
                } else {
                    let d = if cmd == "oct_up" { -1 } else { 1 };
                    self.state.message = crate::playlist::run(self, PlCmd::ShiftTracks(d));
                }
            }
            "nudge_left" | "nudge_right" => {
                if target == "piano" {
                    let old_shift = self.shift;
                    self.shift = true;
                    let k = if cmd == "nudge_left" { NamedKey::ArrowLeft } else { NamedKey::ArrowRight };
                    self.piano_arrow(k, false, false);
                    self.shift = old_shift;
                } else {
                    let d = if cmd == "nudge_left" { -1 } else { 1 };
                    self.state.message = crate::playlist::run(self, PlCmd::ShiftTime(d));
                }
            }
            "cycle_snap" => {
                if target == "piano" {
                    use crate::playlist::Snap;
                    use crate::snap::EditorSnap;
                    const SNAPS: [EditorSnap; 8] = [
                        EditorSnap::Main,
                        EditorSnap::Grid(Snap::Line),
                        EditorSnap::Grid(Snap::Cell),
                        EditorSnap::Grid(Snap::Beat),
                        EditorSnap::Grid(Snap::HalfBeat),
                        EditorSnap::Grid(Snap::QuarterBeat),
                        EditorSnap::Grid(Snap::Step),
                        EditorSnap::Grid(Snap::None),
                    ];
                    let cur = self.state.piano.snap;
                    let ix = SNAPS.iter().position(|&p| p == cur).map_or(0, |i| (i + 1) % SNAPS.len());
                    self.state.message = Some(crate::piano_snap::set(&mut self.state, SNAPS[ix]));
                } else {
                    self.state.message = crate::playlist::run(self, PlCmd::CycleSnap);
                }
            }
            "win:pl" | "win:pr" | "win:mx" => {
                let w = match cmd {
                    "win:pl" => Win::Playlist,
                    "win:pr" => Win::PianoRoll,
                    _ => Win::Mixer,
                };
                if self.mobile_focus {
                    self.state.hide(Win::ChannelRack);
                    self.state.hide(Win::Plugin);
                    self.act(Action::ShowMax(w));
                } else {
                    self.act(Action::ToggleWin(w));
                }
            }
            "win:cr" => {
                self.act(Action::ToggleWin(Win::ChannelRack));
                if self.mobile_focus && self.state.shown(Win::ChannelRack) {
                    self.move_into_workspace();
                }
            }
            "toggle_focus" => {
                self.set_mobile_focus(!self.mobile_focus);
            }
            "clamp_wins" => {
                if self.mobile_focus || touch_input() {
                    self.move_into_workspace();
                }
            }
            "pat_song" => self.act(Action::PatSong(!self.state.song_mode())),
            "edit:del" => {
                let old = self.shift;
                self.shift = false;
                self.key(&Key::Named(NamedKey::Delete), false, false);
                self.shift = old;
            }
            "edit:esc" => {
                let old = self.shift;
                self.shift = false;
                self.key(&Key::Named(NamedKey::Escape), false, false);
                self.shift = old;
            }
            "edit:copy" => {
                let old = self.shift;
                self.shift = false;
                self.key(&Key::Character("c".into()), true, false);
                self.shift = old;
            }
            "edit:paste" => {
                let old = self.shift;
                self.shift = false;
                self.key(&Key::Character("v".into()), true, false);
                self.shift = old;
            }
            "redo" => self.redo_key(),
            "toggle_multi_sel" => {
                self.mobile_multi_sel = !self.mobile_multi_sel;
            }
            "toggle_resize_lock" => {
                self.state.mobile_resize_lock = !self.state.mobile_resize_lock;
            }
            "toggle_vel_line" => {
                self.state.mobile_vel_line = !self.state.mobile_vel_line;
            }
            "sel:len:-1" | "sel:len:1" => {
                if target == "piano" {
                    let pat = self.state.pattern();
                    let sel = self.state.piano.selection(pat, piano::channel(&self.state));
                    if !sel.is_empty() {
                        let step = crate::piano_snap::unit(&self.state)
                            .unwrap_or(u32::from(self.state.session.project.ppq.max(4)) / 4)
                            .max(1);
                        let d: i64 = if cmd == "sel:len:1" { i64::from(step) } else { -i64::from(step) };
                        piano::snapshot(&mut self.state.session);
                        let p = piano::pattern_mut(&mut self.state.session);
                        for &i in &sel {
                            if let Some(n) = p.notes.get_mut(i) {
                                let cur = if n.length == 0 { step } else { n.length };
                                n.length = (i64::from(cur) + d).max(1) as u32;
                                self.state.piano.last_len = n.length;
                            }
                        }
                        self.state.session.dirty = true;
                        self.damage_piano();
                    }
                } else {
                    crate::playlist::mobile_sel_op(self, if cmd == "sel:len:1" { "len_inc" } else { "len_dec" });
                }
            }
            "sel:semi:-1" | "sel:semi:1" => {
                if target == "piano" {
                    let pat = self.state.pattern();
                    let sel = self.state.piano.selection(pat, piano::channel(&self.state));
                    if !sel.is_empty() {
                        let d: i32 = if cmd == "sel:semi:1" { 1 } else { -1 };
                        piano::snapshot(&mut self.state.session);
                        let p = piano::pattern_mut(&mut self.state.session);
                        for &i in &sel {
                            if let Some(n) = p.notes.get_mut(i) {
                                n.key = (i32::from(n.key) + d).clamp(0, crate::piano::TOP_KEY) as u16;
                            }
                        }
                        self.state.session.dirty = true;
                        self.damage_piano();
                    }
                } else {
                    let d = if cmd == "sel:semi:1" { -1 } else { 1 };
                    self.state.message = crate::playlist::run(self, PlCmd::ShiftTracks(d));
                }
            }
            "sel:vel:-10" | "sel:vel:10" => {
                if target == "piano" {
                    let pat = self.state.pattern();
                    let sel = self.state.piano.selection(pat, piano::channel(&self.state));
                    if !sel.is_empty() {
                        let d: i32 = if cmd == "sel:vel:10" { 10 } else { -10 };
                        piano::snapshot(&mut self.state.session);
                        let p = piano::pattern_mut(&mut self.state.session);
                        for &i in &sel {
                            if let Some(n) = p.notes.get_mut(i) {
                                n.velocity = (i32::from(n.velocity) + d).clamp(1, 127) as u8;
                            }
                        }
                        self.state.session.dirty = true;
                        self.damage_piano();
                    }
                }
            }
            "sel:slide" | "sel:porta" => {
                if target == "piano" {
                    let pat = self.state.pattern();
                    let sel = self.state.piano.selection(pat, piano::channel(&self.state));
                    if !sel.is_empty() {
                        piano::snapshot(&mut self.state.session);
                        let p = piano::pattern_mut(&mut self.state.session);
                        if cmd == "sel:slide" {
                            let turn_on = sel.iter().any(|&i| p.notes.get(i).is_some_and(|n| (n.flags & Note::SLIDE) == 0));
                            for &i in &sel {
                                if let Some(n) = p.notes.get_mut(i) {
                                    if turn_on { n.flags |= Note::SLIDE; } else { n.flags &= !Note::SLIDE; }
                                }
                            }
                        } else {
                            let turn_on = sel.iter().any(|&i| p.notes.get(i).is_some_and(|n| (n.group & Note::PORTA) == 0));
                            for &i in &sel {
                                if let Some(n) = p.notes.get_mut(i) {
                                    if turn_on { n.group |= Note::PORTA; } else { n.group &= !Note::PORTA; }
                                }
                            }
                        }
                        self.state.session.dirty = true;
                        self.damage_piano();
                    }
                }
            }
            "sel:unique" => {
                if target == "playlist" {
                    crate::playlist::mobile_sel_op(self, "unique");
                }
            }
            "chan:prev" | "chan:next" => {
                let n = self.state.session.project.channels.len();
                if n > 0 {
                    let cur = self.state.selected_channel.min(n - 1);
                    let next = if cmd == "chan:next" { (cur + 1) % n } else { (cur + n - 1) % n };
                    self.focus_channel(next);
                }
            }
            "chan:vol_reset" | "chan:pan_reset" => {
                let row = self.state.selected_channel;
                let id = if cmd == "chan:vol_reset" { crate::knobs::KnobId::ChanVol(row) } else { crate::knobs::KnobId::ChanPan(row) };
                self.reset_control(crate::knobs::Control::Knob(id));
            }
            "chan:track:-1" | "chan:track:1" => {
                let row = self.state.selected_channel;
                if let Some(ch) = self.state.session.project.channels.get(row) {
                    let max_t = crate::mixer::inserts(&self.state.session) as i32;
                    let d: i32 = if cmd == "chan:track:1" { 1 } else { -1 };
                    let next_t = (i32::from(ch.mixer_track) + d).clamp(0, max_t) as u16;
                    if let Some(e) = crate::rack::set_mixer_track(&mut self.state, row, next_t, None) {
                        self.state.message = Some(e);
                    }
                }
            }
            "chan:preset:-1" | "chan:preset:1" => {
                let row = self.state.selected_channel;
                let dir = if cmd == "chan:preset:1" { 1 } else { -1 };
                if let Some(m) = crate::presets_ui::run(self, crate::presets::PCmd::Step(row, dir)) {
                    self.state.message = Some(m);
                }
            }
            "chan:open" => {
                let row = self.state.selected_channel;
                self.focus_channel(row);
                self.state.plugin_channel = row;
                self.state.raise(Win::Plugin);
            }
            _ if cmd.starts_with("chan:vol:") || cmd.starts_with("chan:pan:") => {
                let is_vol = cmd.starts_with("chan:vol:");
                if let Ok(v) = cmd[9..].parse::<f32>() {
                    let row = self.state.selected_channel;
                    let id = if is_vol { crate::knobs::KnobId::ChanVol(row) } else { crate::knobs::KnobId::ChanPan(row) };
                    crate::history::knob(&mut self.state.session, id, false);
                    self.state.set_knob(id, v.clamp(0.0, 1.0));
                    self.record_knob(id);
                    self.multilink_knob(id.target());
                    self.state.message = Some(self.state.knob_text(id));
                }
            }
            "piano:mute" => {
                if target == "piano" {
                    let any_unmuted = piano::targets(&self.state)
                        .iter()
                        .any(|&i| piano::notes(&self.state.session).get(i).is_some_and(|n| !n.muted()));
                    self.state.message = crate::piano_tools::run(self, crate::piano_tools::NCmd::Mute(any_unmuted));
                } else {
                    let any_unmuted = crate::playlist::targets(&self.state)
                        .iter()
                        .any(|&i| crate::edit::playlist::clips(&self.state.session).get(i).is_some_and(|c| !c.muted));
                    self.state.message = crate::playlist::run(self, PlCmd::Mute(any_unmuted));
                }
            }
            "piano:glue" => {
                if target == "piano" {
                    self.state.message = crate::piano_tools::run(self, crate::piano_tools::NCmd::Glue);
                }
            }
            "piano:legato" => {
                if target == "piano" {
                    self.state.message = crate::piano_tools::run(self, crate::piano_tools::NCmd::Legato);
                }
            }
            "piano:chop" => {
                if target == "piano" {
                    self.state.message = crate::piano_tools::run(self, crate::piano_tools::NCmd::QuickChop);
                }
            }
            "rec" => self.toggle_record(),
            "metro" => self.toggle_metronome(),
            "tap_bpm" => {
                let t = self.state.tapper.clock();
                self.tap(t);
            }
            "edit:all" => {
                let old = self.shift;
                self.shift = false;
                self.key(&Key::Character("a".into()), true, false);
                self.shift = old;
            }
            _ => {}
        }
        self.invalidate();
    }

    #[cfg(target_arch = "wasm32")]
    pub fn commit_text_edit(&mut self) {
        if self.state.dialogs.is_empty()
            && self.state.settings.open
            && self.state.settings.tab == views::settings::INFO
            && self.state.settings.info_edit.as_ref().is_some_and(|e| e.field.multiline())
        {
            self.commit_info_edit();
            return;
        }
        self.key(&crate::keys::Key::Named(crate::keys::NamedKey::Enter), false, false);
    }

}
