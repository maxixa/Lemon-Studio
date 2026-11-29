class LemonRecorder extends AudioWorkletProcessor {
  constructor() {
    super();
    this.recording = false;
    this.port.onmessage = (e) => {
      if (e.data && typeof e.data.recording === "boolean") {
        this.recording = e.data.recording;
      }
    };
  }
  process(inputs) {
    if (!this.recording) return true;
    const inp = inputs[0];
    if (!inp || inp.length === 0 || !inp[0] || inp[0].length === 0) return true;
    const ch0 = new Float32Array(inp[0]);
    if (inp.length >= 2 && inp[1] && inp[1].length === ch0.length) {
      const ch1 = new Float32Array(inp[1]);
      this.port.postMessage({ channels: [ch0, ch1] }, [ch0.buffer, ch1.buffer]);
    } else {
      this.port.postMessage({ channels: [ch0] }, [ch0.buffer]);
    }
    return true;
  }
}
registerProcessor("lemon-recorder", LemonRecorder);
