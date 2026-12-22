// 12 live audio-reactive canvas timeline / scrubber styles for Glassnote:
// Spectrum, Aurora, Prism, Constellation, Fuse, Skyline, Liquid, Chapters, Vinyl, Pulse, Ribbon, Ruler.

export class TimelineVisualizer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.style = "Spectrum";
    this.accent = "#ff4a1c";
    this.accentB = "#ffb21e";
    this.ink = "#f6ede4";
    this.resize();
    window.addEventListener("resize", () => this.resize());
  }

  setStyle(name) {
    this.style = name || "Spectrum";
  }

  setColors(a, b, ink) {
    if (a) this.accent = a;
    if (b) this.accentB = b;
    if (ink) this.ink = ink;
  }

  resize() {
    const rect = this.canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(200, Math.floor((rect.width || 900) * dpr));
    const h = Math.max(36, Math.floor((rect.height || 44) * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  draw({ progress = 0, freqData = null, playing = false, beat = 0, timeSec = 0 }) {
    const ctx = this.ctx;
    const w = this.canvas.width;
    const h = this.canvas.height;
    ctx.clearRect(0, 0, w, h);

    const px = Math.max(0, Math.min(1, progress)) * w;
    const sample = (i, total) => {
      if (freqData && playing) {
        const idx = Math.floor((i / total) * (freqData.length * 0.72));
        return Math.max(0.06, freqData[idx] / 255);
      }
      const wave = 0.25 + 0.22 * Math.sin(i * 0.45 + timeSec * (playing ? 3 : 0.8));
      return Math.max(0.08, wave * (playing ? 0.85 : 0.35));
    };

    const st = this.style;
    if (st === "Spectrum" || st === "Skyline") {
      const bars = st === "Skyline" ? 56 : 84;
      const gap = w / bars * 0.34;
      const bw = Math.max(2, w / bars - gap);
      for (let i = 0; i < bars; i++) {
        const v = sample(i, bars);
        const bh = Math.max(3, v * (h - 6));
        const x = (i / bars) * w;
        const y = st === "Skyline" ? h - bh : (h - bh) / 2;
        ctx.fillStyle = x <= px ? this.accent : "rgba(255,255,255,0.16)";
        ctx.beginPath();
        ctx.roundRect(x, y, bw, bh, st === "Skyline" ? 1 : 3);
        ctx.fill();
      }
    } else if (st === "Aurora" || st === "Liquid" || st === "Ribbon") {
      const grad = ctx.createLinearGradient(0, 0, w, 0);
      grad.addColorStop(0, this.accent);
      grad.addColorStop(Math.max(0.01, Math.min(0.99, progress)), this.accentB);
      grad.addColorStop(Math.min(1, progress + 0.01), "rgba(255,255,255,0.16)");
      ctx.beginPath();
      const midY = h * 0.52;
      ctx.moveTo(0, h);
      for (let x = 0; x <= w; x += 6) {
        const v = sample(x / w * 40, 40);
        const y = midY - Math.sin(x * 0.02 + timeSec * 2.2) * (6 + v * 14) - (st === "Liquid" ? Math.cos(x * 0.05 - timeSec) * 5 : 0);
        ctx.lineTo(x, y);
      }
      ctx.lineTo(w, h);
      ctx.closePath();
      ctx.fillStyle = grad;
      ctx.globalAlpha = st === "Ribbon" ? 0.5 : 0.72;
      ctx.fill();
      ctx.globalAlpha = 1;
    } else if (st === "Prism") {
      const bars = 64;
      for (let i = 0; i < bars; i++) {
        const v = sample(i, bars);
        const x = (i / bars) * w;
        const bh = Math.max(4, v * h * 0.85);
        ctx.fillStyle = x <= px ? `hsl(${(i / bars) * 300}, 78%, 64%)` : "rgba(255,255,255,0.14)";
        ctx.fillRect(x, (h - bh) / 2, Math.max(2, w / bars - 3), bh);
      }
    } else if (st === "Constellation") {
      ctx.strokeStyle = "rgba(255,255,255,0.16)";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      const pts = 26;
      const coords = [];
      for (let i = 0; i < pts; i++) {
        const x = (i / (pts - 1)) * w;
        const y = h * 0.5 + Math.sin(i * 1.4 + timeSec * 0.9) * (8 + sample(i, pts) * 12);
        coords.push([x, y]);
        if (i === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
      coords.forEach(([x, y]) => {
        ctx.fillStyle = x <= px ? this.accent : "rgba(255,255,255,0.34)";
        ctx.beginPath();
        ctx.arc(x, y, x <= px ? 3.5 + beat * 2 : 2.2, 0, Math.PI * 2);
        ctx.fill();
      });
    } else if (st === "Pulse") {
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      for (let x = 0; x <= w; x += 4) {
        const v = sample((x / w) * 48, 48);
        const y = h / 2 + Math.sin(x * 0.08 + timeSec * 4) * (v * (h * 0.42));
        if (x === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = this.accent;
      ctx.stroke();
    } else if (st === "Ruler" || st === "Chapters") {
      const ticks = st === "Chapters" ? 18 : 96;
      for (let i = 0; i < ticks; i++) {
        const x = (i / ticks) * w;
        const tall = st === "Chapters" ? h * 0.6 : i % 8 === 0 ? h * 0.55 : h * 0.25;
        ctx.fillStyle = x <= px ? this.accent : "rgba(255,255,255,0.22)";
        ctx.fillRect(x, h - tall, st === "Chapters" ? 3 : 1.5, tall);
      }
    } else if (st === "Vinyl") {
      for (let i = 0; i < 6; i++) {
        ctx.strokeStyle = i < 3 ? "rgba(255,255,255,0.14)" : "rgba(255,255,255,0.06)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.moveTo(0, h * 0.35 + i * 4);
        ctx.lineTo(w, h * 0.35 + i * 4);
        ctx.stroke();
      }
      ctx.fillStyle = this.accent;
      ctx.fillRect(0, h * 0.52, px, 4);
    } else { // Fuse
      ctx.fillStyle = "rgba(255,255,255,0.18)";
      ctx.fillRect(0, h / 2 - 2, w, 4);
      const grad = ctx.createLinearGradient(0, 0, Math.max(10, px), 0);
      grad.addColorStop(0, this.accent);
      grad.addColorStop(1, this.accentB);
      ctx.fillStyle = grad;
      ctx.fillRect(0, h / 2 - 2.5, px, 5);
      // Burning spark tip
      ctx.fillStyle = "#fff";
      ctx.beginPath();
      ctx.arc(px, h / 2, 4.5 + beat * 4, 0, Math.PI * 2);
      ctx.fill();
    }

    // Crisp playhead marker
    ctx.fillStyle = this.ink;
    ctx.fillRect(Math.max(0, px - 1), 2, 2, h - 4);
  }
}
