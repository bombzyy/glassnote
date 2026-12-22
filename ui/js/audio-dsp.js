// Real-time Web Audio Studio DSP Rack for Glassnote:
// - 10-band Graphic Equalizer + instant presets
// - Volume Booster up to 300% with soft limiter (prevents clipping)
// - Sing / Karaoke Vocal Suppressor (center-channel mid cancellation)
// - Clarity air shelf, Night Mode leveling, 360° Stereo Width, Headphone Crossfeed
// - Real-time Bass Kick / Mid / High energy detector for shaders & beat ring

export const EQ_BANDS = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "Bass Boost": [6, 5.5, 4, 2, 0, 0, 0.5, 1, 1.5, 1.5],
  "Vocal Air": [-2, -1.5, -1, 0, 2.5, 3.5, 3, 2.5, 2, 1.5],
  Electronic: [4.5, 4, 2, 0, -1, 1, 2.5, 3.5, 4, 3],
  "Late Night": [3, 2, 1, -0.5, 0, 0.5, 1, -1, -2, -2.5],
  Acoustic: [2, 1.5, 1, 0, 1, 1.5, 2.5, 3, 2, 1.5],
  Club: [7, 5, 3, 0.5, -1, 0.5, 2, 3, 3.5, 2],
  Studio: [1, 0.5, 0, 0, 0, 0, 0.5, 1, 1.5, 1.5],
};

export class AudioDspRack {
  constructor(audioEl) {
    this.audioEl = audioEl;
    this.ctx = null;
    this.filters = [];
    this.analyser = null;
    this.freqData = null;
    this.energy = { low: 0, mid: 0, high: 0, beat: 0 };
    this.prevLow = 0;

    this.state = {
      eqGains: [...EQ_PRESETS.Flat],
      boostPct: 100,
      vocalReducePct: 0,
      clarity: false,
      nightMode: false,
      crossfeed: false,
      spatial360: false,
    };
  }

  ensureReady() {
    if (this.ctx) {
      if (this.ctx.state === "suspended") this.ctx.resume().catch(() => {});
      return true;
    }
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return false;
    try {
      const ctx = new Ctx();
      this.ctx = ctx;

      const source = ctx.createMediaElementSource(this.audioEl);

      // Vocal suppressor (Sing / Karaoke) via Mid/Side phase cancellation matrix
      const split = ctx.createChannelSplitter(2);
      const merge = ctx.createChannelMerger(2);
      const directL = ctx.createGain();
      const directR = ctx.createGain();
      const cancelRtoL = ctx.createGain();
      const cancelLtoR = ctx.createGain();

      // Low bass preserve keeps punch even when vocal reduction is turned up.
      const bassKeep = ctx.createBiquadFilter();
      bassKeep.type = "lowpass";
      bassKeep.frequency.value = 190;
      const bassMix = ctx.createGain();
      bassMix.gain.value = 0;

      source.connect(split);
      source.connect(bassKeep);
      bassKeep.connect(bassMix);

      split.connect(directL, 0);
      split.connect(directR, 1);
      split.connect(cancelRtoL, 1);
      split.connect(cancelLtoR, 0);
      directL.connect(merge, 0, 0);
      cancelRtoL.connect(merge, 0, 0);
      directR.connect(merge, 0, 1);
      cancelLtoR.connect(merge, 0, 1);

      this.vocalNodes = { directL, directR, cancelRtoL, cancelLtoR, bassMix };

      // Headphone crossfeed gentle bleed (low-passed L->R and R->L)
      const cfSplit = ctx.createChannelSplitter(2);
      const cfMerge = ctx.createChannelMerger(2);
      const cfMainL = ctx.createGain();
      const cfMainR = ctx.createGain();
      const cfBleedL = ctx.createGain();
      const cfBleedR = ctx.createGain();
      const cfLpL = ctx.createBiquadFilter();
      const cfLpR = ctx.createBiquadFilter();
      cfLpL.type = "lowpass";
      cfLpR.type = "lowpass";
      cfLpL.frequency.value = 680;
      cfLpR.frequency.value = 680;

      merge.connect(cfSplit);
      bassMix.connect(cfMerge, 0, 0);
      bassMix.connect(cfMerge, 0, 1);

      cfSplit.connect(cfMainL, 0);
      cfSplit.connect(cfMainR, 1);
      cfSplit.connect(cfLpL, 0);
      cfSplit.connect(cfLpR, 1);
      cfLpL.connect(cfBleedL);
      cfLpR.connect(cfBleedR);
      cfMainL.connect(cfMerge, 0, 0);
      cfBleedR.connect(cfMerge, 0, 0);
      cfMainR.connect(cfMerge, 0, 1);
      cfBleedL.connect(cfMerge, 0, 1);

      this.crossfeedNodes = { cfMainL, cfMainR, cfBleedL, cfBleedR };

      // 10-band graphic EQ chain
      let head = cfMerge;
      this.filters = EQ_BANDS.map((freq, idx) => {
        const f = ctx.createBiquadFilter();
        f.type = idx === 0 ? "lowshelf" : idx === EQ_BANDS.length - 1 ? "highshelf" : "peaking";
        f.frequency.value = freq;
        f.Q.value = idx === 0 || idx === EQ_BANDS.length - 1 ? 0.7 : 1.15;
        f.gain.value = 0;
        head.connect(f);
        head = f;
        return f;
      });

      // Clarity air shelf
      const clarityNode = ctx.createBiquadFilter();
      clarityNode.type = "highshelf";
      clarityNode.frequency.value = 6500;
      clarityNode.gain.value = 0;
      head.connect(clarityNode);
      this.clarityNode = clarityNode;

      // Volume boost gain + protective limiter compressor (300% without harsh clipping)
      const boostGain = ctx.createGain();
      boostGain.gain.value = 1;
      const limiter = ctx.createDynamicsCompressor();
      limiter.threshold.value = -10;
      limiter.knee.value = 12;
      limiter.ratio.value = 8;
      limiter.attack.value = 0.004;
      limiter.release.value = 0.14;
      clarityNode.connect(boostGain);
      boostGain.connect(limiter);

      this.boostGain = boostGain;
      this.limiter = limiter;

      const analyser = ctx.createAnalyser();
      analyser.fftSize = 256;
      analyser.smoothingTimeConstant = 0.78;
      limiter.connect(analyser);
      analyser.connect(ctx.destination);

      this.analyser = analyser;
      this.freqData = new Uint8Array(analyser.frequencyBinCount);

      this.applyAll();
      return true;
    } catch {
      return false;
    }
  }

  applyAll() {
    if (!this.ctx) return;
    const now = this.ctx.currentTime;

    // 10-band EQ
    this.filters.forEach((f, i) => {
      const g = Number(this.state.eqGains[i] || 0);
      f.gain.setTargetAtTime(Math.max(-12, Math.min(12, g)), now, 0.03);
    });

    // Clarity
    this.clarityNode.gain.setTargetAtTime(this.state.clarity ? 4.5 : 0, now, 0.04);

    // Boost (100% -> 1.0, 300% -> 3.0)
    const boostVal = Math.max(1, Math.min(3, (this.state.boostPct || 100) / 100));
    this.boostGain.gain.setTargetAtTime(boostVal, now, 0.03);

    // Night mode leveling vs protective peak limiter
    if (this.state.nightMode) {
      this.limiter.threshold.setTargetAtTime(-24, now, 0.05);
      this.limiter.ratio.setTargetAtTime(10, now, 0.05);
    } else {
      this.limiter.threshold.setTargetAtTime(boostVal > 1.2 ? -12 : -4, now, 0.05);
      this.limiter.ratio.setTargetAtTime(boostVal > 1.2 ? 12 : 4, now, 0.05);
    }

    // Sing / Karaoke vocal reduce (smoothly shifts toward L-R while keeping low bass mono)
    const vr = Math.max(0, Math.min(1, (this.state.vocalReducePct || 0) / 100));
    const vn = this.vocalNodes;
    if (vn) {
      vn.directL.gain.setTargetAtTime(1.0, now, 0.04);
      vn.directR.gain.setTargetAtTime(1.0, now, 0.04);
      vn.cancelRtoL.gain.setTargetAtTime(-vr * 0.92, now, 0.04);
      vn.cancelLtoR.gain.setTargetAtTime(-vr * 0.92, now, 0.04);
      vn.bassMix.gain.setTargetAtTime(vr * 0.72, now, 0.04);
    }

    // Crossfeed vs 360° stereo width
    const cf = this.crossfeedNodes;
    if (cf) {
      if (this.state.spatial360) {
        cf.cfMainL.gain.setTargetAtTime(1.18, now, 0.05);
        cf.cfMainR.gain.setTargetAtTime(1.18, now, 0.05);
        cf.cfBleedL.gain.setTargetAtTime(-0.22, now, 0.05);
        cf.cfBleedR.gain.setTargetAtTime(-0.22, now, 0.05);
      } else if (this.state.crossfeed) {
        cf.cfMainL.gain.setTargetAtTime(0.86, now, 0.05);
        cf.cfMainR.gain.setTargetAtTime(0.86, now, 0.05);
        cf.cfBleedL.gain.setTargetAtTime(0.24, now, 0.05);
        cf.cfBleedR.gain.setTargetAtTime(0.24, now, 0.05);
      } else {
        cf.cfMainL.gain.setTargetAtTime(1.0, now, 0.05);
        cf.cfMainR.gain.setTargetAtTime(1.0, now, 0.05);
        cf.cfBleedL.gain.setTargetAtTime(0.0, now, 0.05);
        cf.cfBleedR.gain.setTargetAtTime(0.0, now, 0.05);
      }
    }
  }

  updateState(partial) {
    Object.assign(this.state, partial);
    this.applyAll();
  }

  sampleEnergy() {
    if (!this.analyser || !this.freqData || this.audioEl.paused) {
      this.energy.low *= 0.92;
      this.energy.mid *= 0.92;
      this.energy.high *= 0.92;
      this.energy.beat *= 0.88;
      return this.energy;
    }

    this.analyser.getByteFrequencyData(this.freqData);
    const n = this.freqData.length;
    let low = 0, mid = 0, high = 0;
    const lowEnd = Math.max(4, Math.floor(n * 0.09));
    const midEnd = Math.floor(n * 0.38);

    for (let i = 0; i < lowEnd; i++) low += this.freqData[i];
    for (let i = lowEnd; i < midEnd; i++) mid += this.freqData[i];
    for (let i = midEnd; i < n; i++) high += this.freqData[i];

    low = low / (lowEnd * 255);
    mid = mid / ((midEnd - lowEnd) * 255);
    high = high / ((n - midEnd) * 255);

    const delta = Math.max(0, low - this.prevLow);
    this.prevLow = low * 0.72 + this.prevLow * 0.28;
    const beatPulse = delta > 0.045 ? Math.min(1, delta * 6.5) : 0;

    this.energy.low += (low - this.energy.low) * 0.32;
    this.energy.mid += (mid - this.energy.mid) * 0.28;
    this.energy.high += (high - this.energy.high) * 0.26;
    this.energy.beat = Math.max(beatPulse, this.energy.beat * 0.84);
    return this.energy;
  }
}
