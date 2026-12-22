// Real-time Web Audio Studio DSP Rack for Glassnote v2.0:
// - Dual-deck A/B input matrix for smooth DJ crossfade
// - Auto-level loudness normalization trim from YouTube loudnessDb metadata
// - 10-band Graphic Equalizer + instant presets
// - Volume Booster up to 300% with protective soft limiter
// - Sing / Karaoke Vocal Suppressor (center-channel mid cancellation)
// - Clarity air shelf, Night Mode leveling, 360° Stereo Width, Headphone Crossfeed
// - Real-time Bass Kick / Mid / High energy detector + 256-bin FFT + time-domain oscilloscope waveform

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
  constructor(audioElA, audioElB = null) {
    this.audioElA = audioElA;
    this.audioElB = audioElB;
    this.activeEl = audioElA;
    this.ctx = null;
    this.filters = [];
    this.analyser = null;
    this.freqData = null;
    this.timeData = null;
    this.deckGains = { a: null, b: null };
    this.normGain = null;
    this.energy = { low: 0, mid: 0, high: 0, beat: 0, kick: 0 };
    this.prevLow = 0;

    this.state = {
      eqGains: [...EQ_PRESETS.Flat],
      boostPct: 100,
      vocalReducePct: 0,
      clarity: false,
      nightMode: false,
      crossfeed: false,
      spatial360: false,
      loudnessDb: null,
      normalize: true,
    };
  }

  setActiveElement(el) {
    if (el) this.activeEl = el;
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

      const sumBus = ctx.createGain();
      sumBus.gain.value = 1;

      const srcA = ctx.createMediaElementSource(this.audioElA);
      const gainA = ctx.createGain();
      gainA.gain.value = 1;
      srcA.connect(gainA);
      gainA.connect(sumBus);
      this.deckGains.a = gainA;

      if (this.audioElB) {
        const srcB = ctx.createMediaElementSource(this.audioElB);
        const gainB = ctx.createGain();
        gainB.gain.value = 0;
        srcB.connect(gainB);
        gainB.connect(sumBus);
        this.deckGains.b = gainB;
      }

      // Auto loudness normalization trim
      const normGain = ctx.createGain();
      normGain.gain.value = 1;
      sumBus.connect(normGain);
      this.normGain = normGain;

      // Vocal suppressor (Sing / Karaoke) via Mid/Side phase cancellation matrix
      const split = ctx.createChannelSplitter(2);
      const merge = ctx.createChannelMerger(2);
      const directL = ctx.createGain();
      const directR = ctx.createGain();
      const cancelRtoL = ctx.createGain();
      const cancelLtoR = ctx.createGain();

      const bassKeep = ctx.createBiquadFilter();
      bassKeep.type = "lowpass";
      bassKeep.frequency.value = 190;
      const bassMix = ctx.createGain();
      bassMix.gain.value = 0;

      normGain.connect(split);
      normGain.connect(bassKeep);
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

      // Headphone crossfeed / 360° width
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

      const clarityNode = ctx.createBiquadFilter();
      clarityNode.type = "highshelf";
      clarityNode.frequency.value = 6500;
      clarityNode.gain.value = 0;
      head.connect(clarityNode);
      this.clarityNode = clarityNode;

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
      analyser.fftSize = 512;
      analyser.smoothingTimeConstant = 0.76;
      limiter.connect(analyser);
      analyser.connect(ctx.destination);

      this.analyser = analyser;
      this.freqData = new Uint8Array(analyser.frequencyBinCount);
      this.timeData = new Uint8Array(analyser.fftSize);

      this.applyAll();
      return true;
    } catch {
      return false;
    }
  }

  crossfadeTo(targetKey, durationSecs = 0) {
    if (!this.ctx || !this.deckGains.a || !this.deckGains.b) return;
    const now = this.ctx.currentTime;
    const fade = Math.max(0.05, Number(durationSecs) || 0.05);
    const inGain = targetKey === "b" ? this.deckGains.b : this.deckGains.a;
    const outGain = targetKey === "b" ? this.deckGains.a : this.deckGains.b;
    outGain.gain.cancelScheduledValues(now);
    inGain.gain.cancelScheduledValues(now);
    outGain.gain.setValueAtTime(outGain.gain.value, now);
    inGain.gain.setValueAtTime(inGain.gain.value, now);
    outGain.gain.linearRampToValueAtTime(0, now + fade);
    inGain.gain.linearRampToValueAtTime(1, now + fade);
  }

  applyAll() {
    if (!this.ctx) return;
    const now = this.ctx.currentTime;

    // Loudness normalization (target ~-14 LUFS relative to YouTube loudnessDb)
    if (this.normGain) {
      let linear = 1.0;
      if (this.state.normalize && typeof this.state.loudnessDb === "number" && Number.isFinite(this.state.loudnessDb)) {
        const trimDb = Math.max(-9, Math.min(4, -this.state.loudnessDb));
        linear = Math.pow(10, trimDb / 20);
      }
      this.normGain.gain.setTargetAtTime(linear, now, 0.08);
    }

    this.filters.forEach((f, i) => {
      const g = Number(this.state.eqGains[i] || 0);
      f.gain.setTargetAtTime(Math.max(-12, Math.min(12, g)), now, 0.03);
    });

    this.clarityNode.gain.setTargetAtTime(this.state.clarity ? 4.5 : 0, now, 0.04);

    const boostVal = Math.max(1, Math.min(3, (this.state.boostPct || 100) / 100));
    this.boostGain.gain.setTargetAtTime(boostVal, now, 0.03);

    if (this.state.nightMode) {
      this.limiter.threshold.setTargetAtTime(-24, now, 0.05);
      this.limiter.ratio.setTargetAtTime(10, now, 0.05);
    } else {
      this.limiter.threshold.setTargetAtTime(boostVal > 1.2 ? -12 : -4, now, 0.05);
      this.limiter.ratio.setTargetAtTime(boostVal > 1.2 ? 12 : 4, now, 0.05);
    }

    const vr = Math.max(0, Math.min(1, (this.state.vocalReducePct || 0) / 100));
    const vn = this.vocalNodes;
    if (vn) {
      vn.directL.gain.setTargetAtTime(1.0, now, 0.04);
      vn.directR.gain.setTargetAtTime(1.0, now, 0.04);
      vn.cancelRtoL.gain.setTargetAtTime(-vr * 0.92, now, 0.04);
      vn.cancelLtoR.gain.setTargetAtTime(-vr * 0.92, now, 0.04);
      vn.bassMix.gain.setTargetAtTime(vr * 0.72, now, 0.04);
    }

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
    if (!this.analyser || !this.freqData || this.activeEl?.paused) {
      this.energy.low *= 0.92;
      this.energy.mid *= 0.92;
      this.energy.high *= 0.92;
      this.energy.beat *= 0.88;
      this.energy.kick *= 0.86;
      return this.energy;
    }

    this.analyser.getByteFrequencyData(this.freqData);
    if (this.timeData) this.analyser.getByteTimeDomainData(this.timeData);

    const n = this.freqData.length;
    let low = 0, mid = 0, high = 0;
    const lowEnd = Math.max(4, Math.floor(n * 0.08));
    const midEnd = Math.floor(n * 0.36);

    for (let i = 0; i < lowEnd; i++) low += this.freqData[i];
    for (let i = lowEnd; i < midEnd; i++) mid += this.freqData[i];
    for (let i = midEnd; i < n; i++) high += this.freqData[i];

    low /= lowEnd * 255;
    mid /= (midEnd - lowEnd) * 255;
    high /= (n - midEnd) * 255;

    const delta = Math.max(0, low - this.prevLow);
    this.prevLow = low * 0.72 + this.prevLow * 0.28;
    const beatPulse = delta > 0.04 ? Math.min(1, delta * 7.0) : 0;

    this.energy.low += (low - this.energy.low) * 0.34;
    this.energy.mid += (mid - this.energy.mid) * 0.28;
    this.energy.high += (high - this.energy.high) * 0.26;
    this.energy.beat = Math.max(beatPulse, this.energy.beat * 0.84);
    this.energy.kick = this.energy.beat;
    return this.energy;
  }
}
