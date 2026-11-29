//! Pure-Rust WSOLA time-stretcher & pitch-shifter for `wasm32` when `signalsmith-stretch` (C++) is disabled.

#![cfg_attr(all(test, not(target_arch = "wasm32")), allow(dead_code))]

use std::f32::consts::PI;

fn hann_window(n: usize) -> Vec<f32> {
    if n <= 1 {
        return vec![1.0; n];
    }
    let denom = n as f32;
    (0..n)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / denom).cos()))
        .collect()
}

#[inline]
fn catmull_rom(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

fn resample_cubic_stereo(left: &[f32], right: &[f32], frames: usize) -> (Vec<f32>, Vec<f32>) {
    let n = left.len().min(right.len());
    if frames == 0 {
        return (Vec::new(), Vec::new());
    }
    if n == 0 {
        return (vec![0.0; frames], vec![0.0; frames]);
    }
    if n == frames {
        return (left[..n].to_vec(), right[..n].to_vec());
    }
    if n == 1 || frames == 1 {
        return (vec![left[0]; frames], vec![right[0]; frames]);
    }
    let mut ol = Vec::with_capacity(frames);
    let mut or = Vec::with_capacity(frames);
    let step = (n - 1) as f64 / (frames - 1) as f64;
    let get = |buf: &[f32], idx: isize| buf[idx.clamp(0, (n - 1) as isize) as usize];
    for i in 0..frames {
        let pos = i as f64 * step;
        let idx = pos.floor() as isize;
        let t = (pos - idx as f64) as f32;
        ol.push(catmull_rom(get(left, idx - 1), get(left, idx), get(left, idx + 1), get(left, idx + 2), t));
        or.push(catmull_rom(get(right, idx - 1), get(right, idx), get(right, idx + 1), get(right, idx + 2), t));
    }
    (ol, or)
}

fn best_overlap_offset(
    left: &[f32],
    right: &[f32],
    nat: usize,
    nom: isize,
    delta: usize,
    cmp_len: usize,
) -> usize {
    let n = left.len().min(right.len());
    if n <= cmp_len || nat + cmp_len > n {
        return nom.clamp(0, n.saturating_sub(1) as isize) as usize;
    }
    let lo = (nom - delta as isize).max(0) as usize;
    let hi = (nom + delta as isize).min((n - cmp_len) as isize).max(0) as usize;
    if lo >= hi {
        return lo;
    }
    let inv_d = 1e-4f32 / (delta.max(1) as f32);
    let score = |cand: usize, stride: usize| -> f32 {
        let mut dot = 0.0f32;
        let mut e_nat = 1e-12f32;
        let mut e_cand = 1e-12f32;
        let mut i = 0;
        while i < cmp_len {
            let (la, ra) = (left[nat + i], right[nat + i]);
            let (lb, rb) = (left[cand + i], right[cand + i]);
            dot += la * lb + ra * rb;
            e_nat += la * la + ra * ra;
            e_cand += lb * lb + rb * rb;
            i += stride;
        }
        dot / (e_nat * e_cand).sqrt() - (cand as isize - nom).abs() as f32 * inv_d
    };
    let mut best = lo;
    let mut best_score = f32::NEG_INFINITY;
    let mut cand = lo;
    while cand <= hi {
        let s = score(cand, 4);
        if s > best_score {
            best_score = s;
            best = cand;
        }
        cand += 4;
    }
    let fine_lo = best.saturating_sub(4).max(lo);
    let fine_hi = (best + 4).min(hi);
    for c in fine_lo..=fine_hi {
        let s = score(c, 1);
        if s > best_score {
            best_score = s;
            best = c;
        }
    }
    best
}

fn wsola_stretch(left: &[f32], right: &[f32], rate: u32, out_frames: usize) -> (Vec<f32>, Vec<f32>) {
    let n = left.len().min(right.len());
    if out_frames == 0 || n == 0 {
        return (vec![0.0; out_frames], vec![0.0; out_frames]);
    }
    if out_frames == n {
        return (left[..n].to_vec(), right[..n].to_vec());
    }
    if n < 32 {
        return resample_cubic_stereo(left, right, out_frames);
    }
    let target_win = ((f64::from(rate.max(8000)) * 0.04).round() as usize).clamp(128, 2048);
    let win_len = (target_win.min(n / 2) & !1).max(32);
    let hop_s = win_len / 2;
    let delta = hop_s / 2;
    let win = hann_window(win_len);

    let mut ol = vec![0.0f32; out_frames + win_len];
    let mut or = vec![0.0f32; out_frames + win_len];
    let ratio = n as f64 / out_frames as f64;

    let mut out_pos = 0usize;
    let mut prev_nat = 0usize;
    let mut first = true;
    while out_pos < out_frames {
        let nom = (out_pos as f64 * ratio).round() as isize;
        let best = if first {
            0
        } else {
            best_overlap_offset(left, right, prev_nat, nom, delta, hop_s)
        };
        for i in 0..win_len {
            let src_i = best + i;
            if src_i >= n {
                break;
            }
            let w = if first && i < hop_s { 1.0 } else { win[i] };
            ol[out_pos + i] += left[src_i] * w;
            or[out_pos + i] += right[src_i] * w;
        }
        first = false;
        prev_nat = (best + hop_s).min(n.saturating_sub(1));
        out_pos += hop_s;
    }
    ol.truncate(out_frames);
    or.truncate(out_frames);
    (ol, or)
}

pub fn whole(
    left: &[f32],
    right: &[f32],
    rate: u32,
    frames: usize,
    transpose: f64,
) -> (Vec<f32>, Vec<f32>) {
    let n = left.len().min(right.len());
    if frames == 0 || n == 0 {
        return (vec![0.0; frames], vec![0.0; frames]);
    }
    let t = transpose.clamp(0.125, 8.0);
    if (t - 1.0).abs() < 1e-6 {
        return wsola_stretch(left, right, rate, frames);
    }
    let mid_frames = ((frames as f64 * t).round() as usize).max(1);
    let (ml, mr) = wsola_stretch(left, right, rate, mid_frames);
    resample_cubic_stereo(&ml, &mr, frames)
}

pub fn whole_formant(
    left: &[f32],
    right: &[f32],
    rate: u32,
    frames: usize,
    transpose: f64,
    _formant: Option<f64>,
) -> (Vec<f32>, Vec<f32>) {
    whole(left, right, rate, frames, transpose)
}

pub struct Stream {
    rate: u32,
    win_len: usize,
    hop_s: usize,
    delta: usize,
    win: Vec<f32>,
    in_l: Vec<f32>,
    in_r: Vec<f32>,
    in_pos: f64,
    prev_nat: Option<usize>,
    first_grain: bool,
    ola_l: Vec<f32>,
    ola_r: Vec<f32>,
    ola_ready: usize,
    res_pos: f64,
    speed: f64,
    transpose: f64,
}

impl Stream {
    pub fn new(rate: u32) -> Stream {
        let rate = rate.max(8000);
        let win_len = (((f64::from(rate) * 0.04).round() as usize).clamp(256, 2048)) & !1;
        let hop_s = win_len / 2;
        let delta = hop_s / 2;
        Stream {
            rate,
            win_len,
            hop_s,
            delta,
            win: hann_window(win_len),
            in_l: Vec::with_capacity(win_len * 4),
            in_r: Vec::with_capacity(win_len * 4),
            in_pos: 0.0,
            prev_nat: None,
            first_grain: true,
            ola_l: Vec::with_capacity(win_len * 4),
            ola_r: Vec::with_capacity(win_len * 4),
            ola_ready: 0,
            res_pos: 0.0,
            speed: 1.0,
            transpose: 1.0,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn lead(&self) -> usize {
        self.win_len
    }

    pub fn delay(&self) -> usize {
        0
    }

    pub fn history(&self) -> usize {
        ((f64::from(self.rate) * 0.15).ceil() as usize).saturating_sub(self.lead())
    }

    pub fn interval(&self) -> usize {
        (f64::from(self.rate) * 0.03).round() as usize
    }

    pub fn start(&mut self, ahead: &[f32], speed: f64) {
        self.in_l.clear();
        self.in_r.clear();
        let frames = ahead.len() / 2;
        self.in_l.reserve(frames);
        self.in_r.reserve(frames);
        for f in ahead.chunks_exact(2) {
            self.in_l.push(f[0]);
            self.in_r.push(f[1]);
        }
        self.in_pos = frames.saturating_sub(self.lead()) as f64;
        self.prev_nat = None;
        self.first_grain = true;
        self.ola_l.clear();
        self.ola_r.clear();
        self.ola_ready = 0;
        self.res_pos = 0.0;
        self.speed = speed.clamp(0.05, 8.0);
    }

    pub fn set_transpose(&mut self, factor: f64) {
        self.transpose = factor.clamp(0.125, 8.0);
    }

    fn produce_grain(&mut self, wsola_ratio: f64) {
        let in_len = self.in_l.len();
        let nom = self.in_pos.round() as isize;
        let best = if self.first_grain {
            nom.clamp(0, in_len.saturating_sub(1) as isize) as usize
        } else if let Some(nat) = self.prev_nat {
            best_overlap_offset(&self.in_l, &self.in_r, nat, nom, self.delta, self.hop_s)
        } else {
            nom.clamp(0, in_len.saturating_sub(1) as isize) as usize
        };

        let need_len = self.ola_ready + self.win_len;
        if self.ola_l.len() < need_len {
            self.ola_l.resize(need_len, 0.0);
            self.ola_r.resize(need_len, 0.0);
        }
        for i in 0..self.win_len {
            let s = best + i;
            let (sl, sr) = if s < in_len { (self.in_l[s], self.in_r[s]) } else { (0.0, 0.0) };
            let w = if self.first_grain && i < self.hop_s { 1.0 } else { self.win[i] };
            self.ola_l[self.ola_ready + i] += sl * w;
            self.ola_r[self.ola_ready + i] += sr * w;
        }
        self.first_grain = false;
        self.prev_nat = Some((best + self.hop_s).min(in_len.saturating_sub(1)));
        self.ola_ready += self.hop_s;
        self.in_pos += (self.hop_s as f64 * wsola_ratio).max(0.0);

        let keep_margin = self.win_len * 2;
        if self.in_pos > keep_margin as f64 {
            let drop_n = (self.in_pos as usize).saturating_sub(self.win_len);
            let max_drop = self.prev_nat.unwrap_or(drop_n).min(drop_n);
            if max_drop > 0 && max_drop < self.in_l.len() {
                self.in_l.drain(..max_drop);
                self.in_r.drain(..max_drop);
                self.in_pos -= max_drop as f64;
                if let Some(p) = &mut self.prev_nat {
                    *p = p.saturating_sub(max_drop);
                }
            }
        }
    }

    pub fn process(&mut self, input: &[f32], left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        if n == 0 {
            return;
        }
        let in_frames = input.len() / 2;
        for f in input.chunks_exact(2) {
            self.in_l.push(f[0]);
            self.in_r.push(f[1]);
        }
        if in_frames > 0 {
            let inst = in_frames as f64 / n as f64;
            self.speed = self.speed * 0.8 + inst * 0.2;
        }
        let transpose = self.transpose.clamp(0.125, 8.0);
        let err = (self.in_l.len() as f64 - self.in_pos) - self.hop_s as f64;
        let effective_speed = (self.speed + err * 0.0005).clamp(0.05, 8.0);
        let wsola_ratio = (effective_speed / transpose).clamp(0.05, 8.0);

        for i in 0..n {
            while self.res_pos + 3.0 >= self.ola_ready as f64 {
                self.produce_grain(wsola_ratio);
            }
            let idx = self.res_pos.floor() as isize;
            let t = (self.res_pos - idx as f64) as f32;
            let max_i = (self.ola_ready.saturating_sub(1)) as isize;
            let at = |buf: &[f32], k: isize| buf[k.clamp(0, max_i) as usize];
            left[i] = catmull_rom(at(&self.ola_l, idx - 1), at(&self.ola_l, idx), at(&self.ola_l, idx + 1), at(&self.ola_l, idx + 2), t);
            right[i] = catmull_rom(at(&self.ola_r, idx - 1), at(&self.ola_r, idx), at(&self.ola_r, idx + 1), at(&self.ola_r, idx + 2), t);
            self.res_pos += transpose;
        }

        let used = (self.res_pos.floor() as usize).saturating_sub(1);
        if used > 0 && used <= self.ola_ready {
            self.ola_l.drain(..used);
            self.ola_r.drain(..used);
            self.ola_ready -= used;
            self.res_pos -= used as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn sine(hz: f64, secs: f64, rate: u32) -> Vec<f32> {
        (0..(secs * f64::from(rate)) as usize)
            .map(|i| ((2.0 * PI * hz * i as f64 / f64::from(rate)).sin() * 0.5) as f32)
            .collect()
    }

    fn freq(x: &[f32], rate: u32) -> f64 {
        let ups: Vec<usize> = x.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, _)| i).collect();
        let (a, b) = (ups[0], ups[ups.len() - 1]);
        (ups.len() - 1) as f64 * f64::from(rate) / (b - a) as f64
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn whole_stretches_and_preserves_pitch_and_antiphase_stereo() {
        let rate = 44100;
        let l = sine(440.0, 0.5, rate);
        let r: Vec<f32> = l.iter().map(|v| -v).collect();
        let (ol, or) = whole(&l, &r, rate, l.len() * 2, 1.0);
        assert_eq!(ol.len(), l.len() * 2);
        assert!((freq(&ol[1000..ol.len() - 1000], rate) - 440.0).abs() < 6.0);
        assert!((freq(&or[1000..or.len() - 1000], rate) - 440.0).abs() < 6.0);
        assert!(rms(&ol) > 0.25);

        let (pl, _) = whole(&l, &l, rate, l.len(), 1.5);
        assert_eq!(pl.len(), l.len());
        assert!((freq(&pl[1000..pl.len() - 1000], rate) - 660.0).abs() < 12.0);
    }

    #[test]
    fn stream_stretches_incrementally() {
        let rate = 44100;
        let mut st = Stream::new(rate);
        let s = sine(330.0, 1.2, rate);
        let mut interleaved = Vec::with_capacity(s.len() * 2);
        for &v in &s {
            interleaved.push(v);
            interleaved.push(v);
        }
        let lead = st.lead();
        st.start(&interleaved[..lead * 2], 1.5);
        st.set_transpose(1.25);
        let mut pos = lead;
        let mut out_l = Vec::new();
        let mut blk_l = vec![0.0f32; 128];
        let mut blk_r = vec![0.0f32; 128];
        for _ in 0..100 {
            let take = 192.min(s.len().saturating_sub(pos));
            st.process(&interleaved[pos * 2..(pos + take) * 2], &mut blk_l, &mut blk_r);
            pos += take;
            out_l.extend_from_slice(&blk_l);
        }
        assert!(out_l.iter().all(|x| x.is_finite()));
        assert!(rms(&out_l[512..]) > 0.2);
    }
}
