// 32 ms, mono, 16 kHz. No recording outside an explicitly started session.
class NosePCM extends AudioWorkletProcessor {
  constructor() {
    super();
    this.samples = new Int16Array(512);
    this.cursor = 0;
  }
  process(inputs) {
    const data = inputs[0]?.[0];
    if (data)
      for (const n of data) {
        this.samples[this.cursor++] = Math.round(
          32767 * Math.max(-1, Math.min(1, n)),
        );
        if (this.cursor === 512) {
          this.port.postMessage(this.samples);
          this.cursor = 0;
        }
      }
    return true;
  }
}
registerProcessor("nose-pcm", NosePCM);
