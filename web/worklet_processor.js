const RING_FRAMES = 16384;
const RING_MASK = RING_FRAMES - 1;

class LemonProcessor extends AudioWorkletProcessor {
  constructor() {
    super();
    this.left = new Float32Array(RING_FRAMES);
    this.right = new Float32Array(RING_FRAMES);
    this.r = 0;
    this.w = 0;
    this.count = 0;
    this.inflight = 0;
    this.targetFrames = 1024;
    this.requestFrames = 256;
    this.primed = false;
    this.underruns = 0;
    this.lastReportedUnderruns = 0;
    this.framesSinceReport = 0;

    this.port.onmessage = (e) => {
      const data = e.data;
      if (!data) return;
      if (typeof data.targetFrames === "number") {
        this.targetFrames = Math.max(256, Math.min(RING_FRAMES - 512, data.targetFrames | 0));
        this.requestFrames = typeof data.requestFrames === "number"
          ? Math.max(128, Math.min(1024, data.requestFrames | 0))
          : Math.max(128, Math.min(512, (this.targetFrames >> 2) || 128));
      }
      if (data.resetStats) {
        this.underruns = 0;
        this.lastReportedUnderruns = 0;
      }
      const pcm = data.samples;
      if (!pcm) return;
      const frames = pcm.length >> 1;
      this.inflight = Math.max(0, this.inflight - frames);
      if (frames > 0) this.primed = true;
      for (let i = 0; i < frames; i++) {
        if (this.count >= RING_FRAMES) break;
        this.left[this.w] = pcm[i * 2];
        this.right[this.w] = pcm[i * 2 + 1];
        this.w = (this.w + 1) & RING_MASK;
        this.count++;
      }
    };
  }

  process(_inputs, outputs) {
    const out = outputs[0];
    const ch0 = out[0];
    const ch1 = out[1] || out[0];
    const n = ch0.length;
    let dropped = false;
    for (let i = 0; i < n; i++) {
      if (this.count > 0) {
        ch0[i] = this.left[this.r];
        ch1[i] = this.right[this.r];
        this.r = (this.r + 1) & RING_MASK;
        this.count--;
      } else {
        ch0[i] = 0;
        ch1[i] = 0;
        dropped = true;
      }
    }
    if (dropped && this.primed) {
      this.underruns++;
    }
    this.framesSinceReport += n;
    if (this.framesSinceReport >= (sampleRate >> 1)) {
      this.framesSinceReport = 0;
      const underrunDelta = this.underruns - this.lastReportedUnderruns;
      this.lastReportedUnderruns = this.underruns;
      this.port.postMessage({
        stats: {
          underruns: this.underruns,
          underrunDelta,
          buffered: this.count,
          target: this.targetFrames,
        },
      });
    }
    while (this.count + this.inflight < this.targetFrames) {
      this.inflight += this.requestFrames;
      this.port.postMessage({ need: this.requestFrames });
    }
    return true;
  }
}

registerProcessor("lemon-processor", LemonProcessor);
