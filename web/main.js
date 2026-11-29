const dbgEl = document.getElementById("dbg");
const copyBtn = document.getElementById("copy-btn");
const logDbg = (m) => {
  dbgEl.textContent += (dbgEl.textContent ? "\n" : "") + String(m);
  copyBtn.style.display = "block";
  fetch("/log", { method: "POST", body: String(m) }).catch(() => {});
};
window.addEventListener("error", (e) => logDbg("ERR: " + (e.error?.stack || e.message)));
window.addEventListener("unhandledrejection", (e) => logDbg("REJ: " + (e.reason?.stack || e.reason)));
const origErr = console.error.bind(console);
console.error = (...a) => { origErr(...a); logDbg(a.map(String).join(" ")); };

copyBtn.addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(dbgEl.textContent || "");
    copyBtn.textContent = "Copied!";
  } catch {
    const r = document.createRange();
    r.selectNodeContents(dbgEl);
    const s = getSelection();
    s.removeAllRanges();
    s.addRange(r);
  }
});

const toolbarBox = document.getElementById("toolbar-container");
const toggleBtn = document.getElementById("toggle-bar-btn");
let barOpen = localStorage.getItem("lemon_bar_open") !== null
  ? localStorage.getItem("lemon_bar_open") === "1"
  : window.innerWidth >= 720;

function setBarVisible(open) {
  barOpen = open;
  toolbarBox.classList.toggle("collapsed", !open);
  toggleBtn.textContent = open ? "✕" : "⚙";
  localStorage.setItem("lemon_bar_open", open ? "1" : "0");
}
setBarVisible(barOpen);
toggleBtn.addEventListener("click", () => setBarVisible(!barOpen));
if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("./sw.js").catch(() => {});
}

import init, { start, render_audio, set_audio_rate, set_ui_scale_pct, get_ui_scale_pct, load_file, drop_file_at, get_file, list_vfs_files, hydrate_file, take_dirty_user_files, take_downloads, set_touch_mods, toggle_play, trigger_undo, trigger_redo, set_hand_mode, set_text_bypass, get_text_edit_epoch, get_text_edit_state, set_edit_text, commit_edit_text, send_key, set_touch_rclick_mode, set_long_press_rclick, mobile_zoom, mobile_act, get_mobile_ctx_epoch, get_mobile_ctx, get_haptic_epoch, trigger_mobile_note, mobile_all_notes_off, get_mobile_pads, set_mobile_focus, remove_vfs_file, open_vfs_file, load_sample_to_rack, trigger_autosave, write_vfs_file, export_zipped_project, send_midi_bytes, get_lp_ring } from "./pkg/os_web.js";

const canvas = document.getElementById("lemon-canvas");
const btn = document.getElementById("audio-btn");
const scaleSelect = document.getElementById("scale-select");
const fitBtn = document.getElementById("fit-btn");

function sizeCanvas() {
  const dpr = window.devicePixelRatio || 1;
  canvas.width = Math.max(1, Math.floor(window.innerWidth * dpr));
  canvas.height = Math.max(1, Math.floor(window.innerHeight * dpr));
}
sizeCanvas();
let resizeTimer = null;
function onViewportChange(rotated) {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(() => {
    sizeCanvas();
    if (rotated && fitOnRotate && typeof applyFitScale === "function") {
      applyFitScale();
    }
    if (typeof wasmReady !== "undefined" && wasmReady) mobile_act("clamp_wins");
    if (typeof clampTouchBarPos === "function") clampTouchBarPos();
    if (typeof updateViewportOffsets === "function") updateViewportOffsets();
  }, 110);
}
window.addEventListener("resize", () => onViewportChange(false));
window.addEventListener("orientationchange", () => onViewportChange(true));

function applyScale(pct) {
  set_ui_scale_pct(pct);
  localStorage.setItem("lemon_ui_scale", String(pct));
  const val = String(pct);
  if (![...scaleSelect.options].some((o) => o.value === val)) {
    const opt = document.createElement("option");
    opt.value = val;
    opt.textContent = `${val}%`;
    scaleSelect.appendChild(opt);
  }
  scaleSelect.value = val;
}

scaleSelect.addEventListener("change", (e) => {
  const pct = parseInt(e.target.value, 10) || 0;
  applyScale(pct);
});

function applyFitScale() {
  const dpr = window.devicePixelRatio || 1;
  const targetPx = window.innerWidth * dpr;
  const pct = Math.max(10, Math.min(200, Math.round((targetPx / 1920) * 100)));
  applyScale(pct);
}
fitBtn.addEventListener("click", applyFitScale);

const IDB_NAME = "lemon-studio-fs";
const IDB_STORE = "files";

function openFS() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(IDB_NAME, 1);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(IDB_STORE)) {
        db.createObjectStore(IDB_STORE, { keyPath: "path" });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

let fsDb = null;

async function hydrateFromIDB() {
  try {
    fsDb = await openFS();
    await new Promise((resolve, reject) => {
      const tx = fsDb.transaction(IDB_STORE, "readonly");
      const req = tx.objectStore(IDB_STORE).getAll();
      req.onsuccess = () => {
        for (const rec of req.result || []) {
          if (rec?.path && rec?.data) {
            hydrate_file(rec.path, new Uint8Array(rec.data));
          }
        }
        resolve();
      };
      req.onerror = () => reject(req.error);
    });
  } catch (e) {
    logDbg("IDB hydrate skipped: " + (e?.message || e));
  }
}

function triggerDownload(path, bytes) {
  const low = path.toLowerCase();
  const mime = low.endsWith(".ogg") ? "audio/ogg" : low.endsWith(".wav") ? "audio/wav" : low.endsWith(".zip") ? "application/zip" : "application/octet-stream";
  const url = URL.createObjectURL(new Blob([bytes], { type: mime }));
  const a = document.createElement("a");
  a.href = url;
  a.download = path.split("/").pop() || "export.bin";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 2000);
}

function flushVfsQueues() {
  const dirty = take_dirty_user_files();
  if (dirty.length > 0 && fsDb) {
    try {
      const tx = fsDb.transaction(IDB_STORE, "readwrite");
      const store = tx.objectStore(IDB_STORE);
      for (const path of dirty) {
        const bytes = get_file(path);
        if (bytes) {
          store.put({ path, data: bytes.slice().buffer });
        } else {
          store.delete(path);
        }
      }
    } catch (e) {
      logDbg("IDB sync err: " + (e?.message || e));
    }
  }
  for (const path of take_downloads()) {
    const bytes = get_file(path);
    if (bytes) triggerDownload(path, bytes);
  }
}

try {
  await init();
  await hydrateFromIDB();
  const saved = localStorage.getItem("lemon_ui_scale");
  if (saved !== null) {
    applyScale(parseInt(saved, 10) || 0);
  } else {
    if (window.innerWidth < 800) {
      applyScale(40);
    }
  }
  start();
  wasmReady = true;
  const savedFocus = localStorage.getItem("lemon_mobile_focus");
  const initFocus = savedFocus !== null ? savedFocus === "1" : (isTouchDevice && window.innerWidth < 900);
  set_mobile_focus(initFocus);
  set_long_press_rclick(lpEnabled);
  syncTextBarVisibility(false);
  syncMobileCtx();
  setInterval(flushVfsQueues, 350);
  setInterval(() => {
    if (projectDirtyState) {
      trigger_autosave();
      setTimeout(flushVfsQueues, 80);
    }
  }, 30000);
  window.addEventListener("pagehide", () => {
    if (projectDirtyState) trigger_autosave();
    flushVfsQueues();
  });
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      if (projectDirtyState) trigger_autosave();
      flushVfsQueues();
    }
  });
  if (get_file("/user/__autosave.flp")) {
    document.getElementById("autosave-banner")?.classList.add("show");
  }
  const curr = get_ui_scale_pct();
  scaleSelect.value = String(curr);
  console.log(`Lemon Studio started; scale=${curr}%; canvas=${canvas.width}x${canvas.height}`);
} catch (err) {
  logDbg("INIT/START FAIL: " + (err?.stack || err));
}

const AUDIO_PRESETS = {
  low: { targetFrames: 512, requestFrames: 128 },
  balanced: { targetFrames: 1024, requestFrames: 256 },
  safe: { targetFrames: 2048, requestFrames: 512 },
};
const latencySelect = document.getElementById("latency-select");
let audioLatencyKey = localStorage.getItem("lemon_audio_latency") || "balanced";
if (!AUDIO_PRESETS[audioLatencyKey]) audioLatencyKey = "balanced";
if (latencySelect) latencySelect.value = audioLatencyKey;

let audioStarted = false;
let audioCtx = null;
let activeWorkletNode = null;
let audioLoadPct = 0;
let audioPeakPct = 0;
let lastAudioStats = { underruns: 0, underrunDelta: 0, buffered: 0, target: 1024 };

function applyLatencyPreset(key) {
  if (!AUDIO_PRESETS[key]) return;
  audioLatencyKey = key;
  localStorage.setItem("lemon_audio_latency", key);
  if (latencySelect) latencySelect.value = key;
  if (activeWorkletNode) {
    activeWorkletNode.port.postMessage(AUDIO_PRESETS[key]);
  }
}
latencySelect?.addEventListener("change", (e) => applyLatencyPreset(e.target.value));

async function startAudio() {
  if (audioStarted) {
    if (audioCtx && audioCtx.state === "suspended") await audioCtx.resume();
    return;
  }
  audioStarted = true;
  try {
    audioCtx = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
    const resumePromise = audioCtx.resume();
    await audioCtx.audioWorklet.addModule("./worklet_processor.js");
    set_audio_rate(audioCtx.sampleRate);
    const node = new AudioWorkletNode(audioCtx, "lemon-processor", {
      numberOfInputs: 0,
      numberOfOutputs: 1,
      outputChannelCount: [2],
    });
    activeWorkletNode = node;
    const preset = AUDIO_PRESETS[audioLatencyKey] || AUDIO_PRESETS.balanced;
    node.port.postMessage(preset);

    const pendingNeeds = [];
    let pumpScheduled = false;
    const mc = new MessageChannel();
    const pushBlock = (frames) => {
      const t0 = performance.now();
      const pcm = render_audio(frames);
      const dt = performance.now() - t0;
      const budgetMs = (frames / Math.max(8000, audioCtx.sampleRate)) * 1000;
      const instPct = Math.min(200, (dt / Math.max(0.1, budgetMs)) * 100);
      audioLoadPct = audioLoadPct * 0.85 + instPct * 0.15;
      audioPeakPct = Math.max(audioPeakPct, instPct);
      node.port.postMessage({ samples: pcm }, [pcm.buffer]);
    };
    const pump = () => {
      pumpScheduled = false;
      const cur = AUDIO_PRESETS[audioLatencyKey] || AUDIO_PRESETS.balanced;
      const maxBatch = Math.max(512, cur.targetFrames);
      let take = 0;
      while (pendingNeeds.length > 0 && take + pendingNeeds[0] <= maxBatch) {
        take += pendingNeeds.shift();
      }
      if (take > 0) pushBlock(take);
      if (pendingNeeds.length > 0 && !pumpScheduled) {
        pumpScheduled = true;
        mc.port2.postMessage(null);
      }
    };
    mc.port1.onmessage = pump;
    const audioResumePill = document.getElementById("audio-resume-pill");
    const updateAudioLabel = (stats = lastAudioStats) => {
      if (!audioCtx) return;
      lastAudioStats = stats;
      const suspended = audioCtx.state === "suspended";
      audioResumePill?.classList.toggle("show", suspended);
      btn.classList.remove("on", "warn", "drop");
      if (suspended) {
        btn.classList.add("warn");
        btn.textContent = "Audio: Suspended (Tap)";
        btn.title = "Tap to resume Web Audio";
        return;
      }
      const khz = (audioCtx.sampleRate / 1000).toFixed(audioCtx.sampleRate % 1000 ? 1 : 0);
      const load = Math.round(audioLoadPct);
      const peak = Math.round(audioPeakPct);
      audioPeakPct *= 0.5;
      const drops = stats.underruns || 0;
      const recentDrop = (stats.underrunDelta || 0) > 0;
      const lowBuf = (stats.target || 0) > 0 && (stats.buffered || 0) < stats.target * 0.35;
      if (recentDrop || load >= 85) btn.classList.add("drop");
      else if (load >= 60 || lowBuf || drops > 0) btn.classList.add("warn");
      else btn.classList.add("on");
      btn.textContent = drops > 0
        ? `Audio: ${khz}k • ${load}% • ${drops} drop`
        : `Audio: ${khz}k • ${load}%`;
      btn.title = `Rate: ${audioCtx.sampleRate} Hz | Preset: ${audioLatencyKey} (${stats.target}f) | Ring: ${stats.buffered}/${stats.target}f | Load: ${load}% (peak ${peak}%) | Dropouts: ${drops}`;
    };
    node.port.onmessage = (e) => {
      if (!e.data) return;
      if (e.data.need) {
        pendingNeeds.push(e.data.need);
        if (pendingNeeds.length > 16) pendingNeeds.splice(0, pendingNeeds.length - 16);
        if (!pumpScheduled) {
          pumpScheduled = true;
          mc.port2.postMessage(null);
        }
      }
      if (e.data.stats) {
        updateAudioLabel(e.data.stats);
      } else if (typeof e.data.underruns === "number") {
        updateAudioLabel({ ...lastAudioStats, underruns: e.data.underruns });
      }
    };
    const preBlocks = Math.max(2, Math.ceil(preset.targetFrames / preset.requestFrames));
    for (let i = 0; i < preBlocks; i++) pushBlock(preset.requestFrames);
    node.connect(audioCtx.destination);
    await resumePromise;
    if (audioCtx.state === "suspended") await audioCtx.resume();
    audioCtx.addEventListener("statechange", () => updateAudioLabel());
    updateAudioLabel();
  } catch (err) {
    audioStarted = false;
    activeWorkletNode = null;
    btn.classList.remove("on", "warn", "drop");
    btn.textContent = "Audio Error";
    logDbg("AudioWorklet fail: " + (err?.stack || err));
  }
}

btn.addEventListener("click", startAudio);
window.addEventListener("pointerdown", () => { if (!audioStarted) startAudio(); }, { once: true });
window.addEventListener("keydown", () => { if (!audioStarted) startAudio(); }, { once: true });

const openBtn = document.getElementById("open-btn");
const exportBtn = document.getElementById("export-btn");
const fileInput = document.getElementById("file-input");

openBtn?.addEventListener("click", () => fileInput?.click());
fileInput?.addEventListener("change", async (e) => {
  for (const f of Array.from(e.target.files || [])) {
    load_file(f.name, new Uint8Array(await f.arrayBuffer()));
  }
  fileInput.value = "";
  if (vfsDrawer?.classList.contains("show")) setTimeout(renderVfsList, 60);
});

exportBtn?.addEventListener("click", () => {
  const files = list_vfs_files().filter((n) => n.toLowerCase().endsWith(".flp"));
  const name = files[files.length - 1];
  if (!name) { logDbg("No saved .flp in VFS yet (save in app first)."); return; }
  const bytes = get_file(name);
  if (!bytes) return;
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name.split("/").pop() || "project.flp";
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
});

window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", async (e) => {
  e.preventDefault();
  const dpr = window.devicePixelRatio || 1;
  for (const f of Array.from(e.dataTransfer?.files || [])) {
    drop_file_at(f.name, new Uint8Array(await f.arrayBuffer()), e.clientX * dpr, e.clientY * dpr);
  }
});

canvas.addEventListener("contextmenu", (e) => e.preventDefault());

const touchBar = document.getElementById("touch-bar");
const touchToggleBtn = document.getElementById("touch-toggle-btn");
const isTouchDevice = ("ontouchstart" in window) || (navigator.maxTouchPoints > 0);
let touchBarOpen = localStorage.getItem("lemon_touch_bar") !== null
  ? localStorage.getItem("lemon_touch_bar") === "1"
  : isTouchDevice;

const syncTouchBarVis = () => {
  touchBar?.classList.toggle("show", touchBarOpen);
  touchToggleBtn?.classList.toggle("on", touchBarOpen);
  localStorage.setItem("lemon_touch_bar", touchBarOpen ? "1" : "0");
  if (typeof syncPanels === "function") syncPanels();
};
syncTouchBarVis();
touchToggleBtn?.addEventListener("click", () => { touchBarOpen = !touchBarOpen; syncTouchBarVis(); });

let hapticsEnabled = localStorage.getItem("lemon_haptics") !== "0";
let fitOnRotate = localStorage.getItem("lemon_fit_rotate") === "1";
const buzz = (ms = 10) => {
  if (!hapticsEnabled) return;
  try { navigator.vibrate?.(ms); } catch {}
};

const mods = { ctrl: false, shift: false, alt: false };
const bindMod = (id, key) => {
  const el = document.getElementById(id);
  el?.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    mods[key] = !mods[key];
    el.classList.toggle("active", mods[key]);
    set_touch_mods(mods.ctrl, mods.shift, mods.alt, rclickMode !== 0);
    buzz(10);
  });
};
bindMod("tb-ctrl", "ctrl");
bindMod("tb-shift", "shift");
bindMod("tb-alt", "alt");

const tbRclick = document.getElementById("tb-rclick");
let rclickMode = 0;
let lastRclickTap = 0;
let rclickHoldTimer = null;
let rclickHeldLatched = false;

function renderRclickBtn() {
  if (!tbRclick) return;
  tbRclick.classList.toggle("oneshot", rclickMode === 1);
  tbRclick.classList.toggle("latched", rclickMode === 2);
  tbRclick.textContent = rclickMode === 1 ? "R·1" : "R-Clk";
}

function setRclickMode(mode) {
  rclickMode = mode;
  renderRclickBtn();
  set_touch_rclick_mode(mode);
}

tbRclick?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  rclickHeldLatched = false;
  clearTimeout(rclickHoldTimer);
  rclickHoldTimer = setTimeout(() => {
    rclickHeldLatched = true;
    setRclickMode(2);
    buzz(18);
  }, 420);
});
const endRclickPress = (e) => {
  e.preventDefault(); e.stopPropagation();
  clearTimeout(rclickHoldTimer);
  if (rclickHeldLatched) return;
  const now = performance.now();
  if (rclickMode === 2) {
    setRclickMode(0);
    buzz(10);
  } else if (rclickMode === 1) {
    if (now - lastRclickTap < 360) {
      setRclickMode(2);
      buzz(18);
    } else {
      setRclickMode(0);
      buzz(10);
    }
  } else {
    setRclickMode(1);
    buzz(14);
  }
  lastRclickTap = now;
};
tbRclick?.addEventListener("pointerup", endRclickPress);
tbRclick?.addEventListener("pointercancel", () => clearTimeout(rclickHoldTimer));

document.getElementById("tb-play")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (!audioStarted) startAudio();
  toggle_play();
});
const tbUndo = document.getElementById("tb-undo");
let undoHoldTimer = null;
let undoHeldRedo = false;
tbUndo?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  undoHeldRedo = false;
  clearTimeout(undoHoldTimer);
  undoHoldTimer = setTimeout(() => {
    undoHeldRedo = true;
    trigger_redo();
    buzz(16);
  }, 420);
});
tbUndo?.addEventListener("pointerup", (e) => {
  e.preventDefault(); e.stopPropagation();
  clearTimeout(undoHoldTimer);
  if (!undoHeldRedo) {
    trigger_undo();
    buzz(10);
  }
});
tbUndo?.addEventListener("pointercancel", () => clearTimeout(undoHoldTimer));

const tbPan = document.getElementById("tb-pan");
let handMode = false;
tbPan?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  handMode = !handMode;
  tbPan.classList.toggle("active", handMode);
  set_hand_mode(handMode);
  buzz(10);
});

const mobileTextBar = document.getElementById("mobile-text-bar");
const mobileTextInput = document.getElementById("mobile-text-input");
const mobileTextArea = document.getElementById("mobile-text-area");
const mtbDone = document.getElementById("mtb-done");
const mtbCancel = document.getElementById("mtb-cancel");
const tbKbd = document.getElementById("tb-kbd");

let wasmReady = false;
let lastEditEpoch = -1;
let activeEdit = null;
let manualKbdOpen = false;
let manualPrevVal = "";
let isComposing = false;

const activeFieldEl = () => (activeEdit?.multiline ? mobileTextArea : mobileTextInput);
const isTextBarOpen = () => mobileTextBar?.classList.contains("show");

const authorBar = document.getElementById("author-bar");
const tbAuthor = document.getElementById("tb-author");
const zoomPopover = document.getElementById("zoom-popover");
const tbZoom = document.getElementById("tb-zoom");
const quickDrawer = document.getElementById("quick-drawer");
const tbMore = document.getElementById("tb-more");
const tbDrag = document.getElementById("tb-drag");
const tbPlay = document.getElementById("tb-play");
const qdPatSong = document.getElementById("qd-patsong");
const qdRec = document.getElementById("qd-rec");
const qdMetro = document.getElementById("qd-metro");
const qdTap = document.getElementById("qd-tap");
const keysPanel = document.getElementById("keys-panel");
const keysGrid = document.getElementById("keys-grid");
const tbKeys = document.getElementById("tb-keys");
const kpScale = document.getElementById("kp-scale");
const kpRoot = document.getElementById("kp-root");
const kpOctLbl = document.getElementById("kp-oct-lbl");
const kpHold = document.getElementById("kp-hold");
const padsPanel = document.getElementById("pads-panel");
const padsGrid = document.getElementById("pads-grid");
const tbPads = document.getElementById("tb-pads");
const ppMode = document.getElementById("pp-mode");
const ppVel = document.getElementById("pp-vel");

let keysOpen = false;
let padsOpen = false;
let lastPadsSig = "";
let padMapMode = localStorage.getItem("lemon_pad_mode") || "auto";
let padYVel = localStorage.getItem("lemon_pad_yvel") !== "0";
const qdVib = document.getElementById("qd-vib");
const qdFitRot = document.getElementById("qd-fitrot");
const qdFocus = document.getElementById("qd-focus");
const authMoreBtn = document.getElementById("auth-more-btn");
const authExtra = document.getElementById("auth-extra");
const authMultiSel = document.getElementById("auth-multisel");
const authResize = document.getElementById("auth-resize");
const authRamp = document.getElementById("auth-ramp");
const selQuickBar = document.getElementById("sel-quick-bar");
const selCntLbl = document.getElementById("sel-cnt-lbl");
const selSemiDn = document.getElementById("sel-semi-dn");
const selSemiUp = document.getElementById("sel-semi-up");
const tbMix = document.getElementById("tb-mix");
const chanInspector = document.getElementById("chan-inspector");
const ciName = document.getElementById("ci-name");
const ciVol = document.getElementById("ci-vol");
const ciVolVal = document.getElementById("ci-vol-val");
const ciPan = document.getElementById("ci-pan");
const ciPanVal = document.getElementById("ci-pan-val");
const ciTrk = document.getElementById("ci-trk");
const ciPreset = document.getElementById("ci-preset");
const ciOpen = document.getElementById("ci-open");
const ciPreDn = document.getElementById("ci-pre-dn");
const ciPreUp = document.getElementById("ci-pre-up");
let chanInspOpen = localStorage.getItem("lemon_chan_insp") === "1";
let ciDragging = { vol: false, pan: false };
const vfsDrawer = document.getElementById("vfs-drawer");
const vfsList = document.getElementById("vfs-list");
const tbFiles = document.getElementById("tb-files");
const autosaveBanner = document.getElementById("autosave-banner");

let authMoreOpen = localStorage.getItem("lemon_auth_more") === "1";
let vfsTab = "projects";
let projectDirtyState = false;
let previewSource = null;

function syncAuthMore() {
  authExtra?.classList.toggle("show", authMoreOpen);
  authMoreBtn?.classList.toggle("active", authMoreOpen);
  if (authMoreBtn) authMoreBtn.textContent = authMoreOpen ? "Less ▴" : "More ▾";
  updateViewportOffsets();
}
syncAuthMore();

authMoreBtn?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  authMoreOpen = !authMoreOpen;
  localStorage.setItem("lemon_auth_more", authMoreOpen ? "1" : "0");
  syncAuthMore();
  buzz(8);
});

document.getElementById("audio-resume-pill")?.addEventListener("pointerdown", async (e) => {
  e.preventDefault(); e.stopPropagation();
  if (audioCtx && audioCtx.state === "suspended") {
    try { await audioCtx.resume(); } catch {}
    document.getElementById("audio-resume-pill")?.classList.remove("show");
  }
  buzz(10);
});

document.getElementById("as-recover")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  open_vfs_file("/user/__autosave.flp");
  autosaveBanner?.classList.remove("show");
  buzz(12);
});
document.getElementById("as-dismiss")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  autosaveBanner?.classList.remove("show");
});

function stopSamplePreview() {
  if (previewSource) {
    try { previewSource.stop(); } catch {}
    previewSource = null;
  }
}

async function previewSample(path) {
  stopSamplePreview();
  if (!audioStarted) await startAudio();
  if (!audioCtx) return;
  if (audioCtx.state === "suspended") await audioCtx.resume();
  const bytes = get_file(path);
  if (!bytes) return;
  try {
    const ab = bytes.slice().buffer;
    const decoded = await audioCtx.decodeAudioData(ab);
    const src = audioCtx.createBufferSource();
    src.buffer = decoded;
    src.connect(audioCtx.destination);
    src.onended = () => { if (previewSource === src) previewSource = null; };
    src.start();
    previewSource = src;
  } catch (err) {
    showToast("Preview unsupported for this format");
  }
}

function classifyVfsFile(p) {
  const low = p.toLowerCase();
  if (low.endsWith(".flp") || low.endsWith(".zip") || low.endsWith(".mid") || low.endsWith(".midi")) {
    return "projects";
  }
  if (/\.(wav|ogg|mp3|flac|wv|aiff|aif)$/.test(low)) {
    return low.includes("/exports/") || low.includes("export") ? "exports" : "samples";
  }
  return "exports";
}

function renderVfsList() {
  if (!vfsList || !wasmReady) return;
  const files = list_vfs_files().filter((p) => classifyVfsFile(p) === vfsTab);
  vfsList.innerHTML = "";
  if (files.length === 0) {
    const empty = document.createElement("div");
    empty.className = "vfs-empty";
    empty.textContent = `No ${vfsTab} in VFS yet. Tap + Import to add files.`;
    vfsList.appendChild(empty);
    return;
  }
  for (const path of files) {
    const row = document.createElement("div");
    row.className = "vfs-row";
    const meta = document.createElement("div");
    meta.className = "vfs-meta";
    const nameEl = document.createElement("div");
    nameEl.className = "vfs-name";
    const base = path.split("/").pop() || path;
    nameEl.textContent = base === "__autosave.flp" ? "Autosave Recovery (.flp)" : base;
    const subEl = document.createElement("div");
    subEl.className = "vfs-sub";
    const bytes = get_file(path);
    const kb = bytes ? (bytes.length / 1024).toFixed(1) : "0";
    subEl.textContent = `${path} • ${kb} KB`;
    meta.append(nameEl, subEl);

    const acts = document.createElement("div");
    acts.className = "vfs-acts";

    if (vfsTab === "projects") {
      const openB = document.createElement("button");
      openB.className = "vfs-btn prim";
      openB.textContent = "Open";
      openB.onclick = () => {
        open_vfs_file(path);
        vfsDrawer?.classList.remove("show");
        tbFiles?.classList.remove("active");
        buzz(10);
      };
      acts.appendChild(openB);
    } else if (vfsTab === "samples") {
      const playB = document.createElement("button");
      playB.className = "vfs-btn";
      playB.textContent = "▶";
      playB.onclick = () => previewSample(path);
      const rackB = document.createElement("button");
      rackB.className = "vfs-btn prim";
      rackB.textContent = "+Rack";
      rackB.onclick = () => {
        load_sample_to_rack(path);
        vfsDrawer?.classList.remove("show");
        tbFiles?.classList.remove("active");
        buzz(10);
      };
      acts.append(playB, rackB);
    } else if (/\.(wav|ogg|mp3|flac|aiff|aif)$/i.test(path)) {
      const playB = document.createElement("button");
      playB.className = "vfs-btn";
      playB.textContent = "▶";
      playB.onclick = () => previewSample(path);
      acts.appendChild(playB);
    }

    const dlB = document.createElement("button");
    dlB.className = "vfs-btn";
    dlB.textContent = "DL";
    dlB.onclick = () => {
      const b = get_file(path);
      if (b) triggerDownload(path, b);
    };
    const delB = document.createElement("button");
    delB.className = "vfs-btn del";
    delB.textContent = "✕";
    delB.onclick = () => {
      remove_vfs_file(path);
      if (fsDb && !path.startsWith("/user/")) {
        try { fsDb.transaction(IDB_STORE, "readwrite").objectStore(IDB_STORE).delete(path); } catch {}
      }
      flushVfsQueues();
      renderVfsList();
      buzz(10);
    };
    acts.append(dlB, delB);
    row.append(meta, acts);
    vfsList.appendChild(row);
  }
}

vfsDrawer?.addEventListener("pointerdown", (e) => e.stopPropagation());
for (const tabEl of document.querySelectorAll("[data-vtab]")) {
  tabEl.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    vfsTab = tabEl.getAttribute("data-vtab") || "projects";
    for (const t of document.querySelectorAll("[data-vtab]")) {
      t.classList.toggle("active", t === tabEl);
    }
    renderVfsList();
  });
}
document.getElementById("vfs-import")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  fileInput?.click();
});
document.getElementById("vfs-close")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  stopSamplePreview();
  vfsDrawer?.classList.remove("show");
  tbFiles?.classList.remove("active");
});
tbFiles?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  const open = !vfsDrawer?.classList.contains("show");
  vfsDrawer?.classList.toggle("show", open);
  tbFiles.classList.toggle("active", open);
  if (open) renderVfsList();
  else stopSamplePreview();
  buzz(10);
});
const hudPill = document.getElementById("hud-pill");
const hudText = document.getElementById("hud-text");
const hudBadge = document.getElementById("hud-badge");
let lastToastMsg = "";
let toastTimer = null;
let hudDraggingActive = false;

function showHud(text, isFine) {
  if (!hudPill || !hudText || !hudBadge) return;
  hudText.textContent = text;
  hudPill.classList.toggle("fine", Boolean(isFine));
  hudBadge.style.display = isFine ? "inline-block" : "none";
  hudPill.classList.add("show");
}

function hideHud() {
  if (!hudPill) return;
  hudPill.classList.remove("show");
  hudPill.classList.remove("fine");
  if (hudBadge) hudBadge.style.display = "none";
}

function showToast(msg) {
  if (!msg || hudDraggingActive) return;
  showHud(msg, false);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    if (!hudDraggingActive) hideHud();
    lastToastMsg = "";
  }, 2400);
}

const zpTarget = document.getElementById("zp-target");
const zpLp = document.getElementById("zp-lp");
const hzSlider = document.getElementById("hz-slider");
const vzSlider = document.getElementById("vz-slider");
const authSnapBtn = document.getElementById("auth-snap");

let authorOpen = localStorage.getItem("lemon_author_bar") === "1";
let zoomOpen = false;
let moreOpen = localStorage.getItem("lemon_quick_drawer") === "1";
let lpEnabled = localStorage.getItem("lemon_lp_rclick") === "1";
let lastCtxEpoch = -1;
let lastHapticEpoch = -1;
let zoomDragging = { h: false, v: false };
let wakeLock = null;
let isPlayingState = false;

let touchBarPos = null;
try {
  const raw = localStorage.getItem("lemon_touch_bar_pos");
  if (raw) {
    const p = JSON.parse(raw);
    if (typeof p?.x === "number" && typeof p?.y === "number") touchBarPos = p;
  }
} catch {}

function clampTouchBarPos() {
  if (!touchBar || !touchBarPos) return;
  const vv = window.visualViewport;
  const vvTop = vv ? vv.offsetTop : 0;
  const vvBottom = vv ? (vv.offsetTop + vv.height) : window.innerHeight;
  const w = touchBar.offsetWidth || 320;
  const h = touchBar.offsetHeight || 38;
  const x = Math.max(6, Math.min(window.innerWidth - w - 6, touchBarPos.x));
  const y = Math.max(vvTop + 6, Math.min(vvBottom - h - 6, touchBarPos.y));
  touchBar.classList.add("custom-pos");
  touchBar.style.left = `${Math.round(x)}px`;
  touchBar.style.top = `${Math.round(y)}px`;
  touchBar.style.bottom = "auto";
}

function resetTouchBarPos() {
  touchBarPos = null;
  localStorage.removeItem("lemon_touch_bar_pos");
  if (touchBar) {
    touchBar.classList.remove("custom-pos");
    touchBar.style.left = "50%";
    touchBar.style.top = "auto";
  }
  updateViewportOffsets();
}

function placeFloatingPanel(el, stackOffsetPx) {
  if (!el || !el.classList.contains("show")) return;
  const vv = window.visualViewport;
  const vvTop = vv ? vv.offsetTop : 0;
  const vvBottom = vv ? (vv.offsetTop + vv.height) : window.innerHeight;
  const kbBottom = Math.max(0, window.innerHeight - vvBottom);
  const tbVisible = touchBarOpen && touchBar && touchBar.offsetHeight > 0;
  if (!tbVisible || !touchBarPos) {
    el.style.left = "50%";
    el.style.transform = "translateX(-50%)";
    el.style.top = "auto";
    const base = tbVisible ? (touchBar.offsetHeight + 16) : 10;
    el.style.bottom = `${Math.round(kbBottom + base + stackOffsetPx)}px`;
    return;
  }
  const tbRect = touchBar.getBoundingClientRect();
  const pw = el.offsetWidth || 300;
  const ph = el.offsetHeight || 40;
  const cx = tbRect.left + tbRect.width / 2 - pw / 2;
  const left = Math.max(6, Math.min(window.innerWidth - pw - 6, cx));
  const openBelow = tbRect.top < (vvTop + (vvBottom - vvTop) * 0.45);
  el.style.transform = "none";
  el.style.left = `${Math.round(left)}px`;
  if (openBelow) {
    const top = Math.min(vvBottom - ph - 6, tbRect.bottom + 6 + stackOffsetPx);
    el.style.top = `${Math.round(top)}px`;
    el.style.bottom = "auto";
  } else {
    const bottom = Math.max(kbBottom + 6, (window.innerHeight - tbRect.top) + 6 + stackOffsetPx);
    el.style.top = "auto";
    el.style.bottom = `${Math.round(bottom)}px`;
  }
}

function updateViewportOffsets() {
  const vv = window.visualViewport;
  const vvTop = vv ? vv.offsetTop : 0;
  const vvBottom = vv ? (vv.offsetTop + vv.height) : window.innerHeight;
  const kbBottom = Math.max(0, window.innerHeight - vvBottom);
  if (touchBar) {
    if (touchBarPos) {
      clampTouchBarPos();
    } else {
      touchBar.classList.remove("custom-pos");
      touchBar.style.left = "50%";
      touchBar.style.top = "auto";
      touchBar.style.bottom = `${Math.round(kbBottom + 10)}px`;
    }
  }
  let stack = 0;
  if (quickDrawer?.classList.contains("show")) {
    placeFloatingPanel(quickDrawer, stack);
    stack += (quickDrawer.offsetHeight || 60) + 6;
  }
  if (authorBar?.classList.contains("show")) {
    placeFloatingPanel(authorBar, stack);
    stack += (authorBar.offsetHeight || 36) + 6;
  }
  if (keysPanel?.classList.contains("show")) {
    placeFloatingPanel(keysPanel, stack);
    stack += (keysPanel.offsetHeight || 130) + 6;
  }
  if (padsPanel?.classList.contains("show")) {
    placeFloatingPanel(padsPanel, stack);
    stack += (padsPanel.offsetHeight || 200) + 6;
  }
  if (chanInspector?.classList.contains("show")) {
    placeFloatingPanel(chanInspector, stack);
    stack += (chanInspector.offsetHeight || 135) + 6;
  }
  if (zoomPopover?.classList.contains("show")) {
    placeFloatingPanel(zoomPopover, stack);
    stack += (zoomPopover.offsetHeight || 96) + 6;
  }
  if (mobileTextBar) {
    const tbBottomClearance = (!touchBarPos && touchBarOpen && touchBar && touchBar.offsetHeight > 0)
      ? (touchBar.offsetHeight + 16)
      : 10;
    const maxBottom = Math.max(10, window.innerHeight - vvTop - 60);
    const desiredBottom = Math.min(maxBottom, Math.round(kbBottom + tbBottomClearance));
    mobileTextBar.style.bottom = `${desiredBottom}px`;
  }
}

function syncPanels() {
  quickDrawer?.classList.toggle("show", touchBarOpen && moreOpen);
  tbMore?.classList.toggle("active", moreOpen);
  authorBar?.classList.toggle("show", touchBarOpen && authorOpen);
  tbAuthor?.classList.toggle("active", authorOpen);
  keysPanel?.classList.toggle("show", touchBarOpen && keysOpen);
  tbKeys?.classList.toggle("active", keysOpen);
  padsPanel?.classList.toggle("show", touchBarOpen && padsOpen);
  tbPads?.classList.toggle("active", padsOpen);
  chanInspector?.classList.toggle("show", touchBarOpen && chanInspOpen);
  tbMix?.classList.toggle("active", chanInspOpen);
  zoomPopover?.classList.toggle("show", touchBarOpen && zoomOpen);
  tbZoom?.classList.toggle("active", zoomOpen);
  if (zpLp) {
    zpLp.classList.toggle("on", lpEnabled);
    zpLp.textContent = lpEnabled ? "LP On" : "LP Off";
  }
  if (qdVib) {
    qdVib.classList.toggle("active", hapticsEnabled);
    qdVib.textContent = hapticsEnabled ? "Vib On" : "Vib Off";
  }
  if (qdFitRot) {
    qdFitRot.classList.toggle("active", fitOnRotate);
  }
  updateViewportOffsets();
}

let dragInfo = null;
let lastDragTap = 0;
tbDrag?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  const now = performance.now();
  if (now - lastDragTap < 320) {
    dragInfo = null;
    resetTouchBarPos();
    buzz(14);
    lastDragTap = 0;
    return;
  }
  lastDragTap = now;
  const r = touchBar.getBoundingClientRect();
  dragInfo = { id: e.pointerId, dx: e.clientX - r.left, dy: e.clientY - r.top, moved: false };
  tbDrag.setPointerCapture?.(e.pointerId);
});
tbDrag?.addEventListener("pointermove", (e) => {
  if (!dragInfo || dragInfo.id !== e.pointerId) return;
  dragInfo.moved = true;
  touchBarPos = { x: e.clientX - dragInfo.dx, y: e.clientY - dragInfo.dy };
  clampTouchBarPos();
  updateViewportOffsets();
});
const endBarDrag = (e) => {
  if (!dragInfo || dragInfo.id !== e.pointerId) return;
  if (dragInfo.moved && touchBarPos) {
    const r = touchBar.getBoundingClientRect();
    touchBarPos = { x: r.left, y: r.top };
    localStorage.setItem("lemon_touch_bar_pos", JSON.stringify(touchBarPos));
  }
  dragInfo = null;
};
tbDrag?.addEventListener("pointerup", endBarDrag);
tbDrag?.addEventListener("pointercancel", endBarDrag);

tbAuthor?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  authorOpen = !authorOpen;
  if (authorOpen) zoomOpen = false;
  localStorage.setItem("lemon_author_bar", authorOpen ? "1" : "0");
  syncPanels();
  buzz(10);
});

tbMore?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  moreOpen = !moreOpen;
  localStorage.setItem("lemon_quick_drawer", moreOpen ? "1" : "0");
  syncPanels();
  buzz(10);
});

tbZoom?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  zoomOpen = !zoomOpen;
  syncPanels();
  buzz(10);
});

qdVib?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  hapticsEnabled = !hapticsEnabled;
  localStorage.setItem("lemon_haptics", hapticsEnabled ? "1" : "0");
  syncPanels();
  buzz(12);
});

qdFitRot?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  fitOnRotate = !fitOnRotate;
  localStorage.setItem("lemon_fit_rotate", fitOnRotate ? "1" : "0");
  syncPanels();
  buzz(12);
});

quickDrawer?.addEventListener("pointerdown", (e) => e.stopPropagation());
keysPanel?.addEventListener("pointerdown", (e) => e.stopPropagation());
padsPanel?.addEventListener("pointerdown", (e) => e.stopPropagation());

const NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const SCALES = {
  major: [0, 2, 4, 5, 7, 9, 11],
  minor: [0, 2, 3, 5, 7, 8, 10],
  pent: [0, 2, 4, 7, 9],
  dorian: [0, 2, 3, 5, 7, 9, 10],
  phrygian: [0, 1, 3, 5, 7, 8, 10],
  harm: [0, 2, 3, 5, 7, 8, 11],
  chrom: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
};
let kScale = localStorage.getItem("lemon_k_scale") || "minor";
let kRoot = Number(localStorage.getItem("lemon_k_root") || "0");
let kOct = Number(localStorage.getItem("lemon_k_oct") || "4");
let kHold = false;
const sustainedNotes = new Set();
const activeKeyPtrs = new Map();

if (kpScale) kpScale.value = kScale;
if (kpRoot) kpRoot.value = String(kRoot);

function renderKeyboard() {
  if (!keysGrid) return;
  const intervals = SCALES[kScale] || SCALES.minor;
  const baseMidi = (kOct + 1) * 12 + kRoot;
  const count = kScale === "chrom" ? 15 : 14;
  if (kpOctLbl) kpOctLbl.textContent = `${NOTE_NAMES[kRoot]}${kOct}`;
  keysGrid.innerHTML = "";
  for (let i = 0; i < count; i++) {
    const octOff = Math.floor(i / intervals.length);
    const deg = intervals[i % intervals.length];
    const midi = baseMidi + octOff * 12 + deg;
    if (midi < 0 || midi > 127) continue;
    const pc = midi % 12;
    const oct = Math.floor(midi / 12) - 1;
    const isAcc = [1, 3, 6, 8, 10].includes(pc);
    const keyEl = document.createElement("div");
    keyEl.className = `piano-key ${isAcc ? "black" : "white"}${pc === kRoot ? " root" : ""}`;
    keyEl.dataset.midi = String(midi);
    if (sustainedNotes.has(midi)) keyEl.classList.add("sustained");
    keyEl.innerHTML = `<span>${NOTE_NAMES[pc]}${oct}</span><span></span>`;
    keysGrid.appendChild(keyEl);
  }
}

function keyVelAt(el, clientY) {
  const r = el.getBoundingClientRect();
  const rel = Math.max(0, Math.min(1, (clientY - r.top) / Math.max(1, r.height)));
  return Math.round(35 + rel * 92);
}

function setKeyVisual(midi, pressed) {
  const el = keysGrid?.querySelector(`[data-midi="${midi}"]`);
  if (el) {
    el.classList.toggle("pressed", pressed);
    el.classList.toggle("sustained", sustainedNotes.has(midi));
  }
}

keysGrid?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (!audioStarted) startAudio();
  const el = e.target.closest(".piano-key");
  if (!el) return;
  const midi = Number(el.dataset.midi);
  const vel = keyVelAt(el, e.clientY);
  if (kHold && sustainedNotes.has(midi)) {
    sustainedNotes.delete(midi);
    trigger_mobile_note(midi, -1, midi, 0, false);
    setKeyVisual(midi, false);
    buzz(8);
    return;
  }
  if (kHold) sustainedNotes.add(midi);
  activeKeyPtrs.set(e.pointerId, { midi, el });
  trigger_mobile_note(midi, -1, midi, vel, true);
  setKeyVisual(midi, true);
  buzz(8);
});

keysGrid?.addEventListener("pointermove", (e) => {
  const prev = activeKeyPtrs.get(e.pointerId);
  if (!prev) return;
  const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest?.(".piano-key");
  if (!hit || hit === prev.el) return;
  const nextMidi = Number(hit.dataset.midi);
  if (nextMidi === prev.midi) return;
  if (!kHold) {
    trigger_mobile_note(prev.midi, -1, prev.midi, 0, false);
    setKeyVisual(prev.midi, false);
  }
  const vel = keyVelAt(hit, e.clientY);
  if (kHold) sustainedNotes.add(nextMidi);
  activeKeyPtrs.set(e.pointerId, { midi: nextMidi, el: hit });
  trigger_mobile_note(nextMidi, -1, nextMidi, vel, true);
  setKeyVisual(nextMidi, true);
  buzz(6);
});

const releaseKeyPtr = (e) => {
  const prev = activeKeyPtrs.get(e.pointerId);
  if (!prev) return;
  activeKeyPtrs.delete(e.pointerId);
  if (!kHold) {
    const stillHeld = [...activeKeyPtrs.values()].some((p) => p.midi === prev.midi);
    if (!stillHeld) {
      trigger_mobile_note(prev.midi, -1, prev.midi, 0, false);
      setKeyVisual(prev.midi, false);
    }
  }
};
keysGrid?.addEventListener("pointerup", releaseKeyPtr);
keysGrid?.addEventListener("pointercancel", releaseKeyPtr);

kpScale?.addEventListener("change", () => {
  kScale = kpScale.value;
  localStorage.setItem("lemon_k_scale", kScale);
  renderKeyboard();
});
kpRoot?.addEventListener("change", () => {
  kRoot = Number(kpRoot.value);
  localStorage.setItem("lemon_k_root", String(kRoot));
  renderKeyboard();
});
document.getElementById("kp-oct-dn")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  kOct = Math.max(1, kOct - 1);
  localStorage.setItem("lemon_k_oct", String(kOct));
  renderKeyboard();
  buzz(8);
});
document.getElementById("kp-oct-up")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  kOct = Math.min(7, kOct + 1);
  localStorage.setItem("lemon_k_oct", String(kOct));
  renderKeyboard();
  buzz(8);
});
kpHold?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  kHold = !kHold;
  kpHold.classList.toggle("active", kHold);
  if (!kHold) {
    sustainedNotes.clear();
    mobile_all_notes_off();
    renderKeyboard();
  }
  buzz(10);
});
document.getElementById("kp-close")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  keysOpen = false;
  syncPanels();
});

const activePadPtrs = new Map();
function renderPads() {
  if (!padsGrid || !wasmReady) return;
  const pads = get_mobile_pads(padMapMode);
  padsGrid.innerHTML = "";
  pads.forEach((p, idx) => {
    const btn = document.createElement("button");
    btn.className = "drum-pad";
    btn.dataset.pad = String(idx);
    btn.dataset.row = String(p.row);
    btn.dataset.key = String(p.key);
    const hex = `#${(p.color >>> 0).toString(16).padStart(6, "0")}`;
    btn.style.setProperty("--pad-col", hex);
    btn.innerHTML = `<span class="pad-idx">${idx + 1}</span><span class="pad-lbl"></span>`;
    btn.querySelector(".pad-lbl").textContent = p.label;
    padsGrid.appendChild(btn);
  });
  if (ppMode) ppMode.textContent = padMapMode === "keys" ? "Focused (C5+)" : "Auto (Rack)";
  if (ppVel) ppVel.classList.toggle("active", padYVel);
}

padsGrid?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (!audioStarted) startAudio();
  const el = e.target.closest(".drum-pad");
  if (!el) return;
  const idx = Number(el.dataset.pad);
  const row = Number(el.dataset.row);
  const key = Number(el.dataset.key);
  const vel = padYVel ? keyVelAt(el, e.clientY) : 110;
  const tag = 128 + idx;
  activePadPtrs.set(e.pointerId, { tag, row, key, el });
  el.classList.add("hit");
  trigger_mobile_note(tag, row, key, vel, true);
  buzz(12);
});
const releasePadPtr = (e) => {
  const prev = activePadPtrs.get(e.pointerId);
  if (!prev) return;
  activePadPtrs.delete(e.pointerId);
  prev.el.classList.remove("hit");
  trigger_mobile_note(prev.tag, prev.row, prev.key, 0, false);
};
padsGrid?.addEventListener("pointerup", releasePadPtr);
padsGrid?.addEventListener("pointercancel", releasePadPtr);

ppMode?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  padMapMode = padMapMode === "auto" ? "keys" : "auto";
  localStorage.setItem("lemon_pad_mode", padMapMode);
  renderPads();
  buzz(10);
});
ppVel?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  padYVel = !padYVel;
  localStorage.setItem("lemon_pad_yvel", padYVel ? "1" : "0");
  ppVel.classList.toggle("active", padYVel);
  buzz(10);
});
document.getElementById("pp-close")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  padsOpen = false;
  syncPanels();
});

tbKeys?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  keysOpen = !keysOpen;
  if (keysOpen) {
    padsOpen = false;
    zoomOpen = false;
    renderKeyboard();
  }
  syncPanels();
  buzz(10);
});
tbPads?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  padsOpen = !padsOpen;
  if (padsOpen) {
    keysOpen = false;
    zoomOpen = false;
    renderPads();
  }
  syncPanels();
  buzz(10);
});
renderKeyboard();

async function syncWakeLock(shouldKeep) {
  if (!("wakeLock" in navigator)) return;
  if (shouldKeep && document.visibilityState === "visible") {
    if (!wakeLock) {
      try {
        wakeLock = await navigator.wakeLock.request("screen");
        wakeLock.addEventListener("release", () => { wakeLock = null; });
      } catch {}
    }
  } else if (!shouldKeep && wakeLock) {
    try { await wakeLock.release(); } catch {}
    wakeLock = null;
  }
}
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && isPlayingState) syncWakeLock(true);
});

zpLp?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  lpEnabled = !lpEnabled;
  localStorage.setItem("lemon_lp_rclick", lpEnabled ? "1" : "0");
  set_long_press_rclick(lpEnabled);
  syncPanels();
  buzz(12);
});

authorBar?.addEventListener("pointerdown", (e) => e.stopPropagation());
zoomPopover?.addEventListener("pointerdown", (e) => e.stopPropagation());

for (const btnEl of document.querySelectorAll("[data-mact]")) {
  btnEl.addEventListener("pointerdown", (e) => {
    e.preventDefault(); e.stopPropagation();
    const cmd = btnEl.getAttribute("data-mact");
    if (cmd) {
      mobile_act(cmd);
      buzz(10);
      setTimeout(() => syncMobileCtx(), 20);
    }
  });
}

hzSlider?.addEventListener("pointerdown", () => { zoomDragging.h = true; });
hzSlider?.addEventListener("pointerup", () => { zoomDragging.h = false; });
hzSlider?.addEventListener("input", () => mobile_zoom("h", "set", Number(hzSlider.value) / 1000));

vzSlider?.addEventListener("pointerdown", () => { zoomDragging.v = true; });
vzSlider?.addEventListener("pointerup", () => { zoomDragging.v = false; });
vzSlider?.addEventListener("input", () => mobile_zoom("v", "set", Number(vzSlider.value) / 1000));

document.getElementById("hz-minus")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("h", "step", -1); buzz(8); });
document.getElementById("hz-plus")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("h", "step", 1); buzz(8); });
document.getElementById("hz-reset")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("h", "reset", 0); buzz(12); });

document.getElementById("vz-minus")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("v", "step", -1); buzz(8); });
document.getElementById("vz-plus")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("v", "step", 1); buzz(8); });
document.getElementById("vz-reset")?.addEventListener("pointerdown", (e) => { e.preventDefault(); e.stopPropagation(); mobile_zoom("v", "reset", 0); buzz(12); });

function syncMobileCtx() {
  if (!wasmReady) return;
  const hEp = get_haptic_epoch();
  if (hEp !== lastHapticEpoch) {
    if (lastHapticEpoch !== -1) buzz(18);
    lastHapticEpoch = hEp;
  }
  const ep = get_mobile_ctx_epoch();
  if (ep === lastCtxEpoch) return;
  lastCtxEpoch = ep;
  const ctx = get_mobile_ctx();
  if (!ctx) return;
  if (typeof ctx.rclickMode === "number" && ctx.rclickMode !== rclickMode) {
    rclickMode = ctx.rclickMode;
    renderRclickBtn();
  }
  if (zpTarget) {
    zpTarget.textContent = ctx.target === "piano" ? "Zoom: Piano Roll" : "Zoom: Playlist";
  }
  if (hzSlider && !zoomDragging.h) hzSlider.value = String(Math.round(ctx.hNorm * 1000));
  if (vzSlider && !zoomDragging.v) vzSlider.value = String(Math.round(ctx.vNorm * 1000));
  for (const b of document.querySelectorAll("[data-mact^='tool:']")) {
    b.classList.toggle("active", b.getAttribute("data-mact") === `tool:${ctx.tool}`);
  }
  if (typeof ctx.shownWins === "number") {
    for (const b of document.querySelectorAll("[data-winbit]")) {
      const bit = Number(b.getAttribute("data-winbit"));
      b.classList.toggle("active", (ctx.shownWins & bit) !== 0);
    }
  }
  if (qdPatSong) {
    qdPatSong.textContent = ctx.songMode ? "SONG" : "PAT";
    qdPatSong.classList.toggle("song", Boolean(ctx.songMode));
    qdPatSong.classList.toggle("pat", !ctx.songMode);
  }
  if (tbPlay) {
    tbPlay.classList.toggle("playing", Boolean(ctx.playing));
  }
  if (Boolean(ctx.playing) !== isPlayingState) {
    isPlayingState = Boolean(ctx.playing);
    syncWakeLock(isPlayingState);
  }
  if (authSnapBtn) authSnapBtn.textContent = ctx.snap || "Snap";
  if (qdRec) qdRec.classList.toggle("active", Boolean(ctx.rec));
  if (qdMetro) qdMetro.classList.toggle("active", Boolean(ctx.metro));
  if (qdTap) {
    const bpmTxt = typeof ctx.bpm === "number" ? `${Math.round(ctx.bpm)} BPM` : "Tap";
    qdTap.textContent = bpmTxt;
    qdTap.classList.toggle("flash", (ctx.tapFlash || 0) > 0.15);
  }
  if (typeof ctx.focusMode === "boolean") {
    localStorage.setItem("lemon_mobile_focus", ctx.focusMode ? "1" : "0");
    qdFocus?.classList.toggle("active", ctx.focusMode);
  }
  if (typeof ctx.multiSel === "boolean") {
    authMultiSel?.classList.toggle("active", ctx.multiSel);
  }
  if (typeof ctx.resizeLock === "boolean") {
    authResize?.classList.toggle("active", ctx.resizeLock);
  }
  if (typeof ctx.velLine === "boolean") {
    authRamp?.classList.toggle("active", ctx.velLine);
  }
  if (selQuickBar) {
    const sc = ctx.selCount || 0;
    const wasShown = selQuickBar.classList.contains("show");
    const showSel = sc > 0;
    selQuickBar.classList.toggle("show", showSel);
    if (selCntLbl) selCntLbl.textContent = `${sc} sel`;
    const isPr = ctx.target === "piano";
    for (const el of selQuickBar.querySelectorAll(".sel-pr-only")) el.style.display = isPr ? "" : "none";
    for (const el of selQuickBar.querySelectorAll(".sel-pl-only")) el.style.display = isPr ? "none" : "";
    if (selSemiDn) selSemiDn.textContent = isPr ? "−1st" : "Trk↑";
    if (selSemiUp) selSemiUp.textContent = isPr ? "+1st" : "Trk↓";
    if (wasShown !== showSel) updateViewportOffsets();
  }
  if (chanInspector) {
    if (ciName) ciName.textContent = ctx.chanName || `Channel ${(ctx.chanRow || 0) + 1}`;
    if (ciVol && !ciDragging.vol && typeof ctx.chanVol === "number") ciVol.value = String(Math.round(ctx.chanVol * 1000));
    if (ciVolVal && ctx.chanVolText) ciVolVal.textContent = ctx.chanVolText.replace(/^Channel volume:\s*/i, "");
    if (ciPan && !ciDragging.pan && typeof ctx.chanPan === "number") ciPan.value = String(Math.round(ctx.chanPan * 1000));
    if (ciPanVal && ctx.chanPanText) ciPanVal.textContent = ctx.chanPanText.replace(/^Channel panning:\s*/i, "");
    if (ciTrk) ciTrk.textContent = ctx.chanTrack === 0 ? "M" : String(ctx.chanTrack);
    const hasPlug = Boolean(ctx.chanHasPlugin);
    if (ciPreset) ciPreset.textContent = hasPlug ? (ctx.chanPreset || "(default)") : "No Plugin";
    if (ciPreDn) ciPreDn.disabled = !hasPlug;
    if (ciPreUp) ciPreUp.disabled = !hasPlug;
    if (ciOpen) ciOpen.disabled = !hasPlug;
  }
  if (typeof ctx.dirty === "boolean") {
    projectDirtyState = ctx.dirty;
  }
  if (ctx.padsSig && ctx.padsSig !== lastPadsSig) {
    lastPadsSig = ctx.padsSig;
    if (padsOpen) renderPads();
  }
  if (ctx.hud && ctx.hud.length > 0) {
    hudDraggingActive = true;
    clearTimeout(toastTimer);
    showHud(ctx.hud, ctx.fine);
  } else if (hudDraggingActive) {
    hudDraggingActive = false;
    hideHud();
  }
  if (ctx.msg && ctx.msg !== lastToastMsg) {
    lastToastMsg = ctx.msg;
    showToast(ctx.msg);
  }
}
syncPanels();

function showTextBar(text, multiline, selectAll, focusNow) {
  if (!mobileTextBar || !mobileTextInput || !mobileTextArea) return;
  mobileTextInput.style.display = multiline ? "none" : "block";
  mobileTextArea.style.display = multiline ? "block" : "none";
  const el = multiline ? mobileTextArea : mobileTextInput;
  if (el.value !== text) el.value = text;
  mobileTextBar.classList.add("show");
  tbKbd?.classList.add("active");
  set_text_bypass(true);
  updateViewportOffsets();
  if (focusNow) {
    el.focus({ preventScroll: true });
    if (selectAll && el.value.length > 0) {
      try { el.setSelectionRange(0, el.value.length); } catch {}
    }
  }
}

function hideTextBar() {
  if (!mobileTextBar) return;
  mobileTextBar.classList.remove("show");
  tbKbd?.classList.remove("active");
  set_text_bypass(false);
  if (document.activeElement === mobileTextInput || document.activeElement === mobileTextArea) {
    document.activeElement.blur();
  }
  updateViewportOffsets();
}

function syncTextBarVisibility(fromUserGesture) {
  if (!wasmReady) return;
  const epoch = get_text_edit_epoch();
  const epochChanged = epoch !== lastEditEpoch;
  if (epochChanged) {
    lastEditEpoch = epoch;
    const prevId = activeEdit?.id || null;
    const prevMulti = Boolean(activeEdit?.multiline);
    activeEdit = get_text_edit_state();
    if (activeEdit) {
      manualKbdOpen = false;
      const shouldAuto = isTouchDevice || touchBarOpen || isTextBarOpen();
      if (shouldAuto) {
        const switched = activeEdit.id !== prevId || activeEdit.multiline !== prevMulti;
        const el = activeFieldEl();
        if (switched || (document.activeElement !== el && !isComposing)) {
          showTextBar(activeEdit.text, activeEdit.multiline, activeEdit.selectAll, fromUserGesture || switched);
        } else if (el && !isComposing && el.value !== activeEdit.text) {
          el.value = activeEdit.text;
        }
      }
    } else if (!manualKbdOpen) {
      hideTextBar();
    }
  } else if (fromUserGesture && activeEdit && (isTouchDevice || touchBarOpen)) {
    const el = activeFieldEl();
    if (el && document.activeElement !== el) {
      showTextBar(activeEdit.text, activeEdit.multiline, activeEdit.selectAll, true);
    }
  }
}

function handleRawManualInput(val) {
  let i = 0;
  const minLen = Math.min(manualPrevVal.length, val.length);
  while (i < minLen && manualPrevVal[i] === val[i]) i++;
  const delCount = manualPrevVal.length - i;
  for (let d = 0; d < delCount; d++) send_key("backspace", "", false, false, false);
  const added = val.slice(i);
  for (const ch of added) {
    if (ch === "\n") send_key("enter", "", false, false, false);
    else if (ch === " ") send_key("space", "", false, false, false);
    else send_key("char", ch, false, false, false);
  }
  manualPrevVal = val;
}

for (const el of [mobileTextInput, mobileTextArea]) {
  if (!el) continue;
  el.addEventListener("compositionstart", () => { isComposing = true; });
  el.addEventListener("compositionend", () => {
    isComposing = false;
    if (activeEdit) set_edit_text(el.value);
    else if (manualKbdOpen) handleRawManualInput(el.value);
  });
  el.addEventListener("input", () => {
    if (activeEdit) {
      set_edit_text(el.value);
    } else if (manualKbdOpen && !isComposing) {
      handleRawManualInput(el.value);
    }
  });
  el.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && el === mobileTextInput) {
      e.preventDefault();
      if (activeEdit) commit_edit_text();
      else {
        send_key("enter", "", false, false, false);
        el.value = "";
        manualPrevVal = "";
      }
      setTimeout(() => syncTextBarVisibility(false), 16);
    } else if (e.key === "Escape") {
      e.preventDefault();
      send_key("escape", "", false, false, false);
      manualKbdOpen = false;
      hideTextBar();
      setTimeout(() => syncTextBarVisibility(false), 16);
    } else if (e.key === "Tab") {
      e.preventDefault();
      send_key("tab", "", false, e.shiftKey, false);
      setTimeout(() => syncTextBarVisibility(true), 16);
    } else if (e.key === "Backspace" && !activeEdit && manualKbdOpen && el.value === "") {
      e.preventDefault();
      send_key("backspace", "", false, false, false);
    }
  });
}

mobileTextBar?.addEventListener("pointerdown", (e) => e.stopPropagation());
mobileTextBar?.addEventListener("touchstart", (e) => e.stopPropagation(), { passive: true });

mtbDone?.addEventListener("click", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (activeEdit) {
    commit_edit_text();
  } else {
    send_key("enter", "", false, false, false);
    manualKbdOpen = false;
    hideTextBar();
  }
  setTimeout(() => syncTextBarVisibility(false), 20);
});

mtbCancel?.addEventListener("click", (e) => {
  e.preventDefault(); e.stopPropagation();
  send_key("escape", "", false, false, false);
  manualKbdOpen = false;
  hideTextBar();
  setTimeout(() => syncTextBarVisibility(false), 20);
});

tbKbd?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (isTextBarOpen()) {
    manualKbdOpen = false;
    hideTextBar();
  } else if (activeEdit) {
    showTextBar(activeEdit.text, activeEdit.multiline, activeEdit.selectAll, true);
  } else {
    manualKbdOpen = true;
    manualPrevVal = "";
    if (mobileTextInput) mobileTextInput.value = "";
    showTextBar("", false, false, true);
  }
});

canvas.addEventListener("touchend", () => {
  syncTextBarVisibility(true);
  syncMobileCtx();
  setTimeout(() => { syncTextBarVisibility(true); syncMobileCtx(); }, 25);
});
canvas.addEventListener("pointerup", () => {
  syncTextBarVisibility(true);
  syncMobileCtx();
  setTimeout(() => { syncTextBarVisibility(true); syncMobileCtx(); }, 25);
});
canvas.addEventListener("click", () => { syncTextBarVisibility(true); syncMobileCtx(); });

window.visualViewport?.addEventListener("resize", updateViewportOffsets);
window.visualViewport?.addEventListener("scroll", updateViewportOffsets);
window.addEventListener("resize", updateViewportOffsets);
updateViewportOffsets();
setInterval(() => { syncTextBarVisibility(false); syncMobileCtx(); }, 100);


// --- Phase 9: One-Tap Zipped Loop Package (.zip) Export ---
function runZipExport() {
  if (!wasmReady) return;
  export_zipped_project();
  setTimeout(flushVfsQueues, 120);
  setTimeout(() => {
    flushVfsQueues();
    if (vfsDrawer?.classList.contains("show")) renderVfsList();
  }, 420);
  buzz(12);
}
document.getElementById("export-zip-btn")?.addEventListener("click", runZipExport);
document.getElementById("vfs-zip")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  runZipExport();
});

// --- Phase 9: WebMIDI Hardware Input ---
const midiBtn = document.getElementById("midi-btn");
const midiLed = document.getElementById("midi-led");
const midiSelect = document.getElementById("midi-select");
const qdMidi = document.getElementById("qd-midi");
let midiAccess = null;
let midiEnabled = localStorage.getItem("lemon_webmidi_on") !== "0";
let selectedMidiId = localStorage.getItem("lemon_webmidi_id") || "all";
let midiLedTimer = null;

function flashMidiLed() {
  if (!midiLed) return;
  midiLed.classList.add("flash");
  clearTimeout(midiLedTimer);
  midiLedTimer = setTimeout(() => midiLed.classList.remove("flash"), 90);
}

function syncMidiUi() {
  const inputs = midiAccess ? [...midiAccess.inputs.values()].filter((i) => i.state === "connected") : [];
  const active = Boolean(midiAccess) && midiEnabled && inputs.length > 0;
  midiBtn?.classList.toggle("on", active);
  midiLed?.classList.toggle("ready", Boolean(midiAccess) && midiEnabled);
  qdMidi?.classList.toggle("active", active);
  if (qdMidi) qdMidi.textContent = inputs.length > 0 ? `MIDI (${inputs.length})` : "MIDI";
  if (midiSelect) {
    midiSelect.style.display = inputs.length > 0 ? "inline-block" : "none";
    const prev = selectedMidiId;
    midiSelect.innerHTML = "";
    const allOpt = document.createElement("option");
    allOpt.value = "all";
    allOpt.textContent = `MIDI: All (${inputs.length})`;
    midiSelect.appendChild(allOpt);
    for (const inp of inputs) {
      const opt = document.createElement("option");
      opt.value = inp.id;
      opt.textContent = inp.name || inp.manufacturer || "MIDI Device";
      midiSelect.appendChild(opt);
    }
    const offOpt = document.createElement("option");
    offOpt.value = "off";
    offOpt.textContent = "MIDI: Off";
    midiSelect.appendChild(offOpt);
    if (!midiEnabled) selectedMidiId = "off";
    else if (prev !== "all" && !inputs.some((i) => i.id === prev)) selectedMidiId = "all";
    midiSelect.value = selectedMidiId;
  }
}

function bindMidiInputs() {
  if (!midiAccess) return;
  for (const inp of midiAccess.inputs.values()) {
    inp.onmidimessage = (e) => {
      if (!wasmReady || !midiEnabled || !e.data || e.data.length === 0) return;
      if (selectedMidiId !== "all" && inp.id !== selectedMidiId) return;
      const st = e.data[0];
      if (st === 0xf8 || st === 0xfe) return;
      if ((st & 0xf0) === 0x90 && e.data[2] > 0 && !audioStarted) startAudio();
      flashMidiLed();
      send_midi_bytes(inp.name || "WebMIDI", e.data);
    };
  }
  syncMidiUi();
}

async function initWebMidi(fromUser) {
  if (!navigator.requestMIDIAccess) {
    if (fromUser) showToast("WebMIDI unsupported in this browser");
    return;
  }
  try {
    if (!midiAccess) {
      midiAccess = await navigator.requestMIDIAccess({ sysex: false });
      midiAccess.onstatechange = () => bindMidiInputs();
    }
    bindMidiInputs();
    if (fromUser) {
      const n = [...midiAccess.inputs.values()].filter((i) => i.state === "connected").length;
      showToast(n > 0 ? `WebMIDI connected (${n} input${n === 1 ? "" : "s"})` : "WebMIDI ready — plug in MIDI device");
    }
  } catch (err) {
    if (fromUser) showToast("WebMIDI permission denied");
  }
}

midiBtn?.addEventListener("click", async () => {
  if (!midiAccess) {
    midiEnabled = true;
    localStorage.setItem("lemon_webmidi_on", "1");
    await initWebMidi(true);
  } else {
    midiEnabled = !midiEnabled;
    localStorage.setItem("lemon_webmidi_on", midiEnabled ? "1" : "0");
    selectedMidiId = midiEnabled ? "all" : "off";
    localStorage.setItem("lemon_webmidi_id", selectedMidiId);
    syncMidiUi();
  }
});
qdMidi?.addEventListener("pointerdown", async (e) => {
  e.preventDefault(); e.stopPropagation();
  if (!midiAccess) {
    midiEnabled = true;
    localStorage.setItem("lemon_webmidi_on", "1");
    await initWebMidi(true);
  } else {
    midiEnabled = !midiEnabled;
    localStorage.setItem("lemon_webmidi_on", midiEnabled ? "1" : "0");
    syncMidiUi();
  }
  buzz(10);
});
midiSelect?.addEventListener("change", (e) => {
  selectedMidiId = e.target.value;
  midiEnabled = selectedMidiId !== "off";
  localStorage.setItem("lemon_webmidi_on", midiEnabled ? "1" : "0");
  localStorage.setItem("lemon_webmidi_id", selectedMidiId);
  syncMidiUi();
});
navigator.permissions?.query?.({ name: "midi" }).then((st) => {
  if (st.state === "granted") initWebMidi(false);
}).catch(() => {});

// --- Phase 9: Mic / Line-In Audio Recording -> VFS WAV ---
const micRecBar = document.getElementById("mic-rec-bar");
const micStatus = document.getElementById("mic-status");
const micMeterFill = document.getElementById("mic-meter-fill");
const micCountInBtn = document.getElementById("mic-countin");
const micDepthBtn = document.getElementById("mic-depth");
const micGoBtn = document.getElementById("mic-go");
const micCancelBtn = document.getElementById("mic-cancel");
const qdMic = document.getElementById("qd-mic");

let micStream = null;
let micSource = null;
let micAnalyser = null;
let micRecNode = null;
let micSilentGain = null;
let micMeterRaf = 0;
let micState = "idle"; // idle | armed | countin | recording
let micCountIn = localStorage.getItem("lemon_mic_countin") === "1";
let micDepth = localStorage.getItem("lemon_mic_depth") === "24" ? 24 : 16;
let micChunks = [];
let micTotalFrames = 0;
let micStartMs = 0;
let micCountTimer = null;

function syncMicUi() {
  micCountInBtn?.classList.toggle("active", micCountIn);
  if (micDepthBtn) micDepthBtn.textContent = `${micDepth}b`;
  if (micGoBtn) {
    micGoBtn.textContent = micState === "recording" ? "■ Stop" : micState === "countin" ? "Cancel" : "● Record";
  }
  qdMic?.classList.toggle("active", micState === "recording" || micState === "armed" || micState === "countin");
}
syncMicUi();

function encodeWav(chunks, totalFrames, sampleRate, bitDepth) {
  if (chunks.length === 0 || totalFrames === 0) return null;
  const numCh = chunks[0].length;
  const bytesPerSample = bitDepth === 24 ? 3 : 2;
  const dataLen = totalFrames * numCh * bytesPerSample;
  const buf = new ArrayBuffer(44 + dataLen);
  const v = new DataView(buf);
  const str = (off, s) => { for (let i = 0; i < s.length; i++) v.setUint8(off + i, s.charCodeAt(i)); };
  str(0, "RIFF");
  v.setUint32(4, 36 + dataLen, true);
  str(8, "WAVE");
  str(12, "fmt ");
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, numCh, true);
  v.setUint32(24, sampleRate, true);
  v.setUint32(28, sampleRate * numCh * bytesPerSample, true);
  v.setUint16(32, numCh * bytesPerSample, true);
  v.setUint16(34, bitDepth, true);
  str(36, "data");
  v.setUint32(40, dataLen, true);
  let off = 44;
  for (const chs of chunks) {
    const n = chs[0].length;
    for (let i = 0; i < n; i++) {
      for (let c = 0; c < numCh; c++) {
        const s = Math.max(-1, Math.min(1, (chs[c] || chs[0])[i]));
        if (bitDepth === 24) {
          let iv = Math.round(s * 8388607);
          if (iv < 0) iv += 0x1000000;
          v.setUint8(off, iv & 0xff);
          v.setUint8(off + 1, (iv >> 8) & 0xff);
          v.setUint8(off + 2, (iv >> 16) & 0xff);
          off += 3;
        } else {
          v.setInt16(off, Math.round(s * 32767), true);
          off += 2;
        }
      }
    }
  }
  return new Uint8Array(buf);
}

function playCountClick(accent) {
  if (!audioCtx) return;
  const now = audioCtx.currentTime;
  const osc = audioCtx.createOscillator();
  const gain = audioCtx.createGain();
  osc.frequency.value = accent ? 1100 : 780;
  gain.gain.setValueAtTime(0.22, now);
  gain.gain.exponentialRampToValueAtTime(0.001, now + 0.045);
  osc.connect(gain);
  gain.connect(audioCtx.destination);
  osc.start(now);
  osc.stop(now + 0.05);
}

function teardownMic() {
  clearInterval(micCountTimer);
  micCountTimer = null;
  cancelAnimationFrame(micMeterRaf);
  micMeterRaf = 0;
  if (micRecNode) {
    micRecNode.port.postMessage({ recording: false });
    try { micRecNode.disconnect(); } catch {}
    micRecNode = null;
  }
  try { micSource?.disconnect(); } catch {}
  try { micAnalyser?.disconnect(); } catch {}
  try { micSilentGain?.disconnect(); } catch {}
  micSource = null;
  micAnalyser = null;
  micSilentGain = null;
  if (micStream) {
    for (const tr of micStream.getTracks()) tr.stop();
    micStream = null;
  }
  micState = "idle";
  micRecBar?.classList.remove("show");
  if (micMeterFill) micMeterFill.style.width = "0%";
  syncMicUi();
}

function pumpMicMeter() {
  if (!micAnalyser || micState === "idle") return;
  const buf = new Float32Array(micAnalyser.fftSize);
  micAnalyser.getFloatTimeDomainData(buf);
  let peak = 0;
  for (let i = 0; i < buf.length; i++) {
    const a = Math.abs(buf[i]);
    if (a > peak) peak = a;
  }
  const pct = Math.min(100, Math.round(Math.pow(peak, 0.65) * 100));
  if (micMeterFill) micMeterFill.style.width = `${pct}%`;
  if (micState === "recording" && micStatus) {
    const sec = ((performance.now() - micStartMs) / 1000).toFixed(1);
    micStatus.textContent = `REC ${sec}s`;
  }
  micMeterRaf = requestAnimationFrame(pumpMicMeter);
}

async function openMicArm() {
  if (micState !== "idle") return;
  if (!navigator.mediaDevices?.getUserMedia) {
    showToast("Microphone unsupported in this browser");
    return;
  }
  try {
    if (!audioStarted) await startAudio();
    if (!audioCtx) return;
    if (audioCtx.state === "suspended") await audioCtx.resume();
    try {
      micStream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
      });
    } catch {
      micStream = await navigator.mediaDevices.getUserMedia({ audio: true });
    }
    await audioCtx.audioWorklet.addModule("./rec_processor.js");
    micSource = audioCtx.createMediaStreamSource(micStream);
    micAnalyser = audioCtx.createAnalyser();
    micAnalyser.fftSize = 512;
    micRecNode = new AudioWorkletNode(audioCtx, "lemon-recorder");
    micSilentGain = audioCtx.createGain();
    micSilentGain.gain.value = 0;
    micChunks = [];
    micTotalFrames = 0;
    micRecNode.port.onmessage = (e) => {
      const chs = e.data?.channels;
      if (chs && chs[0]?.length) {
        micChunks.push(chs);
        micTotalFrames += chs[0].length;
      }
    };
    micSource.connect(micAnalyser);
    micSource.connect(micRecNode);
    micRecNode.connect(micSilentGain);
    micSilentGain.connect(audioCtx.destination);
    micState = "armed";
    if (micStatus) micStatus.textContent = "Input Armed";
    micRecBar?.classList.add("show");
    syncMicUi();
    pumpMicMeter();
  } catch (err) {
    teardownMic();
    showToast("Mic permission denied or unavailable");
  }
}

function beginMicCapture() {
  if (!micRecNode) return;
  micChunks = [];
  micTotalFrames = 0;
  micState = "recording";
  micStartMs = performance.now();
  micRecNode.port.postMessage({ recording: true });
  syncMicUi();
  buzz(14);
}

function finishMicCapture() {
  if (!audioCtx || !micRecNode) { teardownMic(); return; }
  micRecNode.port.postMessage({ recording: false });
  const sr = audioCtx.sampleRate;
  const wav = encodeWav(micChunks, micTotalFrames, sr, micDepth);
  const dur = (micTotalFrames / Math.max(8000, sr)).toFixed(1);
  teardownMic();
  if (!wav) {
    showToast("Recording empty");
    return;
  }
  const d = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  const stamp = `${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}_${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}`;
  const path = `/user/recordings/Rec_${stamp}.wav`;
  write_vfs_file(path, wav);
  flushVfsQueues();
  load_sample_to_rack(path);
  if (vfsDrawer?.classList.contains("show")) renderVfsList();
  showToast(`Recorded ${dur}s (${micDepth}b) → Rack`);
  buzz(14);
}

micCountInBtn?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  micCountIn = !micCountIn;
  localStorage.setItem("lemon_mic_countin", micCountIn ? "1" : "0");
  syncMicUi();
});
micDepthBtn?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  micDepth = micDepth === 16 ? 24 : 16;
  localStorage.setItem("lemon_mic_depth", String(micDepth));
  syncMicUi();
});
micGoBtn?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (micState === "armed") {
    if (!micCountIn) {
      beginMicCapture();
    } else {
      micState = "countin";
      syncMicUi();
      const ctx = wasmReady ? get_mobile_ctx() : null;
      const bpm = (ctx && typeof ctx.bpm === "number" && ctx.bpm >= 30) ? ctx.bpm : 120;
      const beatMs = Math.round(60000 / bpm);
      let beat = 4;
      const step = () => {
        if (micState !== "countin") return;
        if (beat === 0) {
          clearInterval(micCountTimer);
          micCountTimer = null;
          beginMicCapture();
          return;
        }
        if (micStatus) micStatus.textContent = `Count-in ${beat}...`;
        playCountClick(beat === 4);
        beat--;
      };
      step();
      micCountTimer = setInterval(step, beatMs);
    }
  } else if (micState === "countin") {
    clearInterval(micCountTimer);
    micCountTimer = null;
    micState = "armed";
    if (micStatus) micStatus.textContent = "Input Armed";
    syncMicUi();
  } else if (micState === "recording") {
    finishMicCapture();
  }
});
micCancelBtn?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  teardownMic();
});
micRecBar?.addEventListener("pointerdown", (e) => e.stopPropagation());

document.getElementById("vfs-rec")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  vfsDrawer?.classList.remove("show");
  tbFiles?.classList.remove("active");
  if (micState === "idle") openMicArm();
  else teardownMic();
});
qdMic?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  if (micState === "idle") openMicArm();
  else if (micState === "recording") finishMicCapture();
  else teardownMic();
});


// --- Phase 10: Channel Quick-Inspector & Visual Long-Press Ring ---
chanInspector?.addEventListener("pointerdown", (e) => e.stopPropagation());
tbMix?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  chanInspOpen = !chanInspOpen;
  if (chanInspOpen) {
    keysOpen = false;
    padsOpen = false;
    zoomOpen = false;
  }
  localStorage.setItem("lemon_chan_insp", chanInspOpen ? "1" : "0");
  syncPanels();
  buzz(10);
});
document.getElementById("ci-close")?.addEventListener("pointerdown", (e) => {
  e.preventDefault(); e.stopPropagation();
  chanInspOpen = false;
  localStorage.setItem("lemon_chan_insp", "0");
  syncPanels();
});
let lastCiVolTap = 0;
let lastCiPanTap = 0;
ciVol?.addEventListener("pointerdown", () => {
  ciDragging.vol = true;
  const now = performance.now();
  if (now - lastCiVolTap < 340) {
    mobile_act("chan:vol_reset");
    buzz(12);
    lastCiVolTap = 0;
  } else lastCiVolTap = now;
});
ciVol?.addEventListener("pointerup", () => { ciDragging.vol = false; });
ciVol?.addEventListener("pointercancel", () => { ciDragging.vol = false; });
ciVol?.addEventListener("input", () => mobile_act(`chan:vol:${(Number(ciVol.value) / 1000).toFixed(4)}`));

ciPan?.addEventListener("pointerdown", () => {
  ciDragging.pan = true;
  const now = performance.now();
  if (now - lastCiPanTap < 340) {
    mobile_act("chan:pan_reset");
    buzz(12);
    lastCiPanTap = 0;
  } else lastCiPanTap = now;
});
ciPan?.addEventListener("pointerup", () => { ciDragging.pan = false; });
ciPan?.addEventListener("pointercancel", () => { ciDragging.pan = false; });
ciPan?.addEventListener("input", () => mobile_act(`chan:pan:${(Number(ciPan.value) / 1000).toFixed(4)}`));

const lpRingSvg = document.getElementById("lp-ring");
const lpArcEl = document.getElementById("lp-arc");
const LP_CIRC = 2 * Math.PI * 22;
let lpRingRaf = 0;
let activeCanvasTouches = 0;

function hideLpRing() {
  if (lpRingSvg) lpRingSvg.style.display = "none";
  if (lpRingRaf) {
    cancelAnimationFrame(lpRingRaf);
    lpRingRaf = 0;
  }
}

function pumpLpRing() {
  lpRingRaf = 0;
  if (!wasmReady || !lpEnabled || activeCanvasTouches !== 1) {
    hideLpRing();
    return;
  }
  const info = get_lp_ring();
  if (info && info.p >= 0.12 && lpRingSvg && lpArcEl) {
    const dpr = window.devicePixelRatio || 1;
    lpRingSvg.style.left = `${info.x / dpr}px`;
    lpRingSvg.style.top = `${info.y / dpr}px`;
    lpRingSvg.style.display = "block";
    lpArcEl.style.strokeDashoffset = String(LP_CIRC * (1 - Math.min(1, info.p)));
  } else if (lpRingSvg) {
    lpRingSvg.style.display = "none";
  }
  lpRingRaf = requestAnimationFrame(pumpLpRing);
}

canvas.addEventListener("touchstart", (e) => {
  activeCanvasTouches = e.touches.length;
  if (lpEnabled && activeCanvasTouches === 1 && !lpRingRaf) {
    lpRingRaf = requestAnimationFrame(pumpLpRing);
  } else if (activeCanvasTouches !== 1) {
    hideLpRing();
  }
}, { passive: true });
canvas.addEventListener("touchend", (e) => {
  activeCanvasTouches = e.touches.length;
  if (activeCanvasTouches !== 1) hideLpRing();
}, { passive: true });
canvas.addEventListener("touchcancel", () => {
  activeCanvasTouches = 0;
  hideLpRing();
}, { passive: true });
