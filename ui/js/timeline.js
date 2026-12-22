// 12 live audio-reactive canvas timeline / scrubber styles for Glassnote v2.0:
// Spectrum, Aurora, Prism, Constellation, Fuse, Skyline, Liquid, Chapters, Vinyl, Pulse, Ribbon, Ruler.
// Refined to match NetherFlow's drawSpec meniscus, bubbles, glow, and crisp 2x DPR rendering.

function hexToRgba(hex, alpha) {
  const clean = (hex || "#ff4a1c").replace("#", "");
  const full = clean.length === 3 ? clean.split("").map((c) => c + c).join("") : clean;
  const num = parseInt(full, 16) || 0;
  return `rgba(${(num >> 16) & 255},${(num >> 8) & 255},${num & 255},${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
}

export class TimelineVisualizer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.style = "Spectrum";
    this.accent = "#ff4a1c";
    this.accentB = "#ffb21e";
    this.ink = "#f6ede4";
    this.chapters = [];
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

  setChapters(list) {
    this.chapters = Array.isArray(list) ? list : [];
  }

  resize() {
    const rect = this.canvas.getBoundingClientRect();
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const W = Math.max(200, Math.floor(rect.width || 900));
    const H = Math.max(36, Math.floor(rect.height || 44));
    if (this.canvas.width !== Math.round(W * dpr) || this.canvas.height !== Math.round(H * dpr)) {
      this.canvas.width = Math.round(W * dpr);
      this.canvas.height = Math.round(H * dpr);
    }
    this.W = W;
    this.H = H;
    this.dpr = dpr;
  }

  draw({ progress = 0, freqData = null, playing = false, beat = 0, timeSec = 0, duration = 0 }) {
    const ctx = this.ctx;
    if (!ctx) return;
    if (!this.W) this.resize();
    const W = this.W;
    const H = this.H;
    const dpr = this.dpr || 1;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, W, H);

    const mid = H / 2;
    const p = Math.max(0, Math.min(1, progress));
    const px = p * W;
    const A = this.accent;
    const B = this.accentB;
    const I = this.ink;
    const now = timeSec * 1000;
    const amp = playing ? 0.1 : 0.04;
    const speed = playing ? 260 : 900;

    const level = (x) => {
      if (freqData && playing) {
        const idx = Math.floor(Math.pow(Math.min(1, Math.max(0, x / W)), 1.5) * (freqData.length * 0.72));
        return Math.max(0.06, Math.pow(freqData[idx] / 255, 1.35));
      }
      return Math.max(amp * (1.2 + Math.sin((x / 4) * 0.35 + now / speed)), 0.04);
    };

    const glow = (c, blur) => {
      ctx.shadowColor = c;
      ctx.shadowBlur = blur;
    };
    const flat = () => {
      ctx.shadowBlur = 0;
    };

    ctx.lineCap = ctx.lineJoin = "round";
    const st = this.style;

    if (st === "Liquid") {
      // Glass tube filling with glowing liquid + live meniscus + drifting bubbles
      const h = 12;
      const y0 = mid - h / 2;
      const tube = new Path2D();
      tube.roundRect(0.5, y0, W - 1, h, h / 2);
      ctx.fillStyle = hexToRgba(I, 0.06);
      ctx.fill(tube);
      if (px > 1) {
        ctx.save();
        ctx.clip(tube);
        const wAmp = 1.5 + level(px) * 4.5;
        const ph = now / 140;
        const grad = ctx.createLinearGradient(0, 0, Math.max(px, 1), 0);
        grad.addColorStop(0, hexToRgba(B, 0.88));
        grad.addColorStop(1, hexToRgba(A, 0.96));
        ctx.beginPath();
        ctx.moveTo(0, y0);
        for (let y = y0; y <= y0 + h + 0.5; y += 1) {
          ctx.lineTo(px + Math.sin(y * 0.9 + ph) * wAmp * Math.sin(((y - y0) / h) * Math.PI), y);
        }
        ctx.lineTo(0, y0 + h);
        ctx.closePath();
        glow(A, 10);
        ctx.fillStyle = grad;
        ctx.fill();
        flat();
        ctx.fillStyle = "rgba(255,255,255,.32)";
        ctx.fillRect(0, y0 + 2.5, Math.max(0, px - 2), 1.2);
        ctx.fillStyle = "rgba(255,255,255,.45)";
        for (let k = 0; k < 14; k++) {
          const bx = px - ((k * 97.3 + (playing ? now / (18 + (k % 5) * 6) : 0)) % Math.max(px, 1));
          const by = y0 + 3 + ((k * 37) % 7);
          if (bx > 2) {
            ctx.beginPath();
            ctx.arc(bx, by, 0.6 + (k % 3) * 0.35, 0, Math.PI * 2);
            ctx.fill();
          }
        }
        ctx.restore();
      }
      ctx.strokeStyle = hexToRgba(I, 0.22);
      ctx.lineWidth = 1;
      ctx.stroke(tube);
      ctx.strokeStyle = "rgba(255,255,255,.12)";
      ctx.beginPath();
      ctx.moveTo(h / 2, y0 + 1.5);
      ctx.lineTo(W - h / 2, y0 + 1.5);
      ctx.stroke();
    } else if (st === "Chapters") {
      const gap = 3;
      const parts = this.chapters.length && duration > 0
        ? this.chapters.map((c) => ({
            name: c.label || "",
            x0: Math.max(0, (c.startSec / duration) * W),
            x1: Math.min(W, (c.endSec / duration) * W),
          }))
        : [
            { name: "Intro", x0: 0, x1: W * 0.14 },
            { name: "Verse 1", x0: W * 0.14, x1: W * 0.36 },
            { name: "Chorus", x0: W * 0.36, x1: W * 0.58 },
            { name: "Verse 2", x0: W * 0.58, x1: W * 0.78 },
            { name: "Outro", x0: W * 0.78, x1: W },
          ];
      const cur = parts.find((c) => px >= c.x0 && px < c.x1) || parts[parts.length - 1];
      const ty = mid + 6;
      for (const c of parts) {
        const x0 = c.x0 + (c === parts[0] ? 0 : gap / 2);
        const x1 = c.x1 - (c === parts[parts.length - 1] ? 0 : gap / 2);
        const w = Math.max(3, x1 - x0);
        const isCur = c === cur;
        const hh = isCur ? 6 : 4;
        ctx.fillStyle = hexToRgba(I, 0.16);
        ctx.beginPath();
        ctx.roundRect(x0, ty - hh / 2, w, hh, hh / 2);
        ctx.fill();
        const fill = Math.min(w, Math.max(0, px - x0));
        if (fill > 0) {
          ctx.fillStyle = A;
          if (isCur) glow(A, 9);
          ctx.beginPath();
          ctx.roundRect(x0, ty - hh / 2, Math.max(hh, fill), hh, hh / 2);
          ctx.fill();
          flat();
        }
      }
      if (cur?.name) {
        ctx.font = "500 9px 'Martian Mono', ui-monospace, monospace";
        ctx.fillStyle = hexToRgba(I, 0.65);
        ctx.fillText(cur.name.toUpperCase(), Math.max(2, Math.min(W - 60, cur.x0 + 2)), mid - 6);
      }
    } else if (st === "Spectrum" || st === "Skyline") {
      const bars = Math.max(48, Math.min(120, Math.floor(W / (st === "Skyline" ? 10 : 7.5))));
      const step = W / bars;
      const bw = Math.max(2, step * (st === "Skyline" ? 0.72 : 0.56));
      for (let i = 0; i < bars; i++) {
        const x = i * step;
        const v = level(x);
        const bh = Math.max(3, v * (H - 8));
        const y = st === "Skyline" ? H - bh - 2 : mid - bh / 2;
        if (x <= px) {
          ctx.fillStyle = i % 3 === 0 ? B : A;
        } else {
          ctx.fillStyle = hexToRgba(I, 0.16);
        }
        ctx.beginPath();
        ctx.roundRect(x, y, bw, bh, st === "Skyline" ? 1 : 2.5);
        ctx.fill();
      }
    } else if (st === "Aurora" || st === "Ribbon") {
      const grad = ctx.createLinearGradient(0, 0, W, 0);
      grad.addColorStop(0, A);
      grad.addColorStop(Math.max(0.01, Math.min(0.99, p)), B);
      grad.addColorStop(Math.min(1, p + 0.008), hexToRgba(I, 0.12));
      ctx.beginPath();
      ctx.moveTo(0, H);
      for (let x = 0; x <= W; x += 6) {
        const v = level(x);
        const y = mid - Math.sin(x * 0.02 + timeSec * 2.2) * (5 + v * 12) - Math.cos(x * 0.045 - timeSec * 1.4) * (st === "Ribbon" ? 3 : 0);
        ctx.lineTo(x, y);
      }
      ctx.lineTo(W, H);
      ctx.closePath();
      ctx.fillStyle = grad;
      ctx.globalAlpha = st === "Ribbon" ? 0.45 : 0.68;
      ctx.fill();
      ctx.globalAlpha = 1;
      ctx.beginPath();
      for (let x = 0; x <= W; x += 6) {
        const v = level(x);
        const y = mid - Math.sin(x * 0.02 + timeSec * 2.2) * (5 + v * 12);
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.strokeStyle = hexToRgba(I, 0.35);
      ctx.lineWidth = 1;
      ctx.stroke();
    } else if (st === "Prism") {
      const bars = Math.max(40, Math.min(96, Math.floor(W / 10)));
      const step = W / bars;
      for (let i = 0; i < bars; i++) {
        const x = i * step;
        const v = level(x);
        const bh = Math.max(4, v * (H - 8));
        ctx.fillStyle = x <= px ? `hsl(${(i / bars) * 300}, 82%, 65%)` : hexToRgba(I, 0.14);
        ctx.beginPath();
        ctx.roundRect(x, mid - bh / 2, Math.max(2, step - 2.5), bh, 2);
        ctx.fill();
      }
    } else if (st === "Constellation") {
      const pts = 28;
      const coords = [];
      ctx.strokeStyle = hexToRgba(I, 0.16);
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      for (let i = 0; i < pts; i++) {
        const x = (i / (pts - 1)) * W;
        const y = mid + Math.sin(i * 1.45 + timeSec * 0.9) * (6 + level(x) * 12);
        coords.push([x, y]);
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
      coords.forEach(([x, y]) => {
        ctx.fillStyle = x <= px ? A : hexToRgba(I, 0.32);
        if (x <= px) glow(A, 6);
        ctx.beginPath();
        ctx.arc(x, y, x <= px ? 2.8 + beat * 1.8 : 1.9, 0, Math.PI * 2);
        ctx.fill();
        flat();
      });
    } else if (st === "Pulse") {
      ctx.beginPath();
      for (let x = 0; x <= W; x += 3) {
        const v = level(x);
        const y = mid + Math.sin(x * 0.08 + timeSec * 4.2) * (v * (H * 0.4));
        if (x === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      glow(A, 7);
      ctx.strokeStyle = A;
      ctx.lineWidth = 2;
      ctx.stroke();
      flat();
    } else if (st === "Ruler") {
      const ticks = Math.max(64, Math.floor(W / 10));
      for (let i = 0; i < ticks; i++) {
        const x = (i / ticks) * W;
        const tall = i % 10 === 0 ? H * 0.56 : i % 5 === 0 ? H * 0.38 : H * 0.22;
        ctx.fillStyle = x <= px ? A : hexToRgba(I, 0.22);
        ctx.fillRect(x, H - tall - 3, i % 10 === 0 ? 1.8 : 1, tall);
      }
    } else if (st === "Vinyl") {
      for (let i = 0; i < 7; i++) {
        ctx.strokeStyle = hexToRgba(I, i === 3 ? 0.2 : 0.08);
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(0, mid - 9 + i * 3);
        ctx.lineTo(W, mid - 9 + i * 3);
        ctx.stroke();
      }
      glow(A, 6);
      ctx.fillStyle = A;
      ctx.fillRect(0, mid - 1.5, px, 3);
      flat();
      ctx.fillStyle = I;
      ctx.beginPath();
      ctx.arc(px, mid, 4 + beat * 2, 0, Math.PI * 2);
      ctx.fill();
    } else {
      // Fuse (glowing burning spark)
      ctx.fillStyle = hexToRgba(I, 0.16);
      ctx.beginPath();
      ctx.roundRect(0, mid - 1.5, W, 3, 2);
      ctx.fill();
      if (px > 1) {
        const grad = ctx.createLinearGradient(0, 0, Math.max(10, px), 0);
        grad.addColorStop(0, A);
        grad.addColorStop(1, B);
        glow(A, 8);
        ctx.fillStyle = grad;
        ctx.beginPath();
        ctx.roundRect(0, mid - 2, px, 4, 2);
        ctx.fill();
        flat();
      }
      glow(B, 14);
      ctx.fillStyle = "#fff";
      ctx.beginPath();
      ctx.arc(px, mid, 3.8 + beat * 3.2, 0, Math.PI * 2);
      ctx.fill();
      flat();
    }

    // Crisp playhead marker
    ctx.fillStyle = I;
    ctx.fillRect(Math.max(0, px - 0.75), 3, 1.5, H - 6);
  }
}
