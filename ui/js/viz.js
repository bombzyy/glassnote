// Full-viewport reactive Beat Ring + Edge Glow + Oscilloscope canvas visualizer (#viz) for Glassnote v2.0.
// Matches NetherFlow's 8 Beat Ring styles (Wave, Silk, Aura, Petals, Liquid, Nova, Vortex, Flame)
// and 11 Edge Glow styles (Wave, Bars, Neon, Glow, Frame, Dots, Aurora, Spikes, Ripple, Rim, Trace).
// Based on NetherFlow by Volodya.rua (GPL-3.0).

export const BEAT_STYLES = ["Wave", "Silk", "Aura", "Petals", "Liquid", "Nova", "Vortex", "Flame"];
export const EDGE_STYLES = ["Wave", "Bars", "Neon", "Glow", "Frame", "Dots", "Aurora", "Spikes", "Ripple", "Rim", "Trace"];

const SPOKE = Array.from({ length: 128 }, (_, i) => -Math.PI / 2 + (i / 128) * Math.PI * 2);
const SPOKE_X = SPOKE.map((a) => Math.cos(a));
const SPOKE_Y = SPOKE.map((a) => Math.sin(a));
const BAND_HZ = Array.from({ length: 65 }, (_, k) => 42 * Math.pow(12000 / 42, k / 64));

function hexToRgba(hex, alpha) {
  const clean = (hex || "#ff4a1c").replace("#", "");
  const full = clean.length === 3 ? clean.split("").map((c) => c + c).join("") : clean;
  const num = parseInt(full, 16) || 0;
  return `rgba(${(num >> 16) & 255},${(num >> 8) & 255},${num & 255},${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
}

export class BeatVisualizer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.beatStyle = "Wave";
    this.edgeStyle = "Wave";
    this.edgesOn = true;
    this.oscilloscopeOn = false;
    this.pal = { a: "#ff4a1c", b: "#ffb21e", ink: "#f6ede4" };
    this.disc = null;
    this.lastMeasure = 0;

    this.state = {
      bands: new Float32Array(64),
      slow: new Float32Array(64),
      mean: new Float32Array(64),
      peak: new Float32Array(64).fill(0.18),
      avg: new Float32Array(128),
      hist: Array.from({ length: 21 }, () => new Float32Array(64)),
      flux: 0,
      dev: 1,
      lastBeat: 0,
      rot: 0,
      spin: 0,
      sparks: [],
      dust: null,
      run: 0,
      rip: [],
      seenBeat: 0,
    };
  }

  setStyle(beatStyle, edgeStyle) {
    if (beatStyle && BEAT_STYLES.includes(beatStyle)) this.beatStyle = beatStyle;
    if (edgeStyle && EDGE_STYLES.includes(edgeStyle)) this.edgeStyle = edgeStyle;
  }

  setEdgesEnabled(on) {
    this.edgesOn = Boolean(on);
  }

  setOscilloscope(on) {
    this.oscilloscopeOn = Boolean(on);
  }

  setColors(a, b, ink) {
    if (a) this.pal.a = a;
    if (b) this.pal.b = b;
    if (ink) this.pal.ink = ink;
  }

  invalidateDisc() {
    this.disc = null;
  }

  draw({ now, dt, live, kick = 0, freq = null, timeWave = null, sampleRate = 48000, coverVisible = false }) {
    const c = this.canvas;
    const g = this.ctx;
    if (!g) return;
    const W = c.clientWidth || window.innerWidth;
    const H = c.clientHeight || window.innerHeight;
    const d = Math.min(2, window.devicePixelRatio || 1);
    if (c.width !== Math.round(W * d) || c.height !== Math.round(H * d)) {
      c.width = Math.round(W * d);
      c.height = Math.round(H * d);
    }
    g.setTransform(d, 0, 0, d, 0, 0);
    g.clearRect(0, 0, W, H);

    const ease = (rate) => 1 - Math.pow(1 - rate, Math.min(4, dt * 60));
    const st = this.state;

    // 64 log-spaced adaptive frequency bands
    const binLen = freq ? freq.length : 1024;
    const binHz = sampleRate / 2 / binLen;
    for (let k = 0; k < 64; k++) {
      let v = 0;
      if (live && freq) {
        const lo = BAND_HZ[k] / binHz;
        const hi = BAND_HZ[k + 1] / binHz;
        if (hi - lo < 1) {
          const i = Math.min(binLen - 2, Math.max(0, Math.floor(lo)));
          const f = lo - i;
          v = freq[i] * (1 - f) + freq[i + 1] * f;
        } else {
          for (let i = Math.floor(lo); i < Math.min(binLen, Math.ceil(hi)); i++) {
            if (freq[i] > v) v = freq[i];
          }
        }
        const r = v / 255;
        st.mean[k] += (r - st.mean[k]) * ease(0.03);
        st.peak[k] = Math.max(r, st.peak[k] - dt * 0.15);
        const jump = Math.max(0, r - st.mean[k]) / Math.max(0.06, st.peak[k] - st.mean[k]);
        v = Math.min(1, jump * 0.62 + Math.pow(r, 2.4) * (0.45 + (k / 63) * 0.5));
      } else if (live) {
        v = Math.max(0, 0.18 + Math.sin(now * 0.004 + k * 0.25) * 0.12 + kick * 0.45);
      }
      st.bands[k] += (v - st.bands[k]) * ease(v > st.bands[k] ? 0.65 : 0.13);
      st.slow[k] += (st.bands[k] - st.slow[k]) * ease(st.bands[k] > st.slow[k] ? 0.25 : 0.04);
    }

    // Spectral flux beat onset detection
    let beatTriggered = false;
    if (live && freq && freq.length > 110) {
      let kickRise = 0;
      let clickRise = 0;
      for (let i = 2; i <= 4; i++) kickRise += Math.max(0, freq[i] - st.avg[i]);
      for (let i = 40; i <= 110; i++) clickRise += Math.max(0, freq[i] - st.avg[i]);
      for (let i = 0; i <= 110; i++) st.avg[i] += (freq[i] - st.avg[i]) * ease(0.15);
      const flux = kickRise / 3 + (2 * clickRise) / 71;
      const limit = st.flux + st.dev * 2.4 + 0.5;
      if (flux > limit && freq[2] + freq[3] + freq[4] > 115 && now - st.lastBeat > 220) {
        st.lastBeat = now;
        beatTriggered = true;
      }
      st.dev += (Math.abs(flux - st.flux) - st.dev) * ease(0.1);
      st.flux += (flux - st.flux) * ease(0.1);
    }

    st.rot += dt * 0.12;
    st.hist.push(st.bands.slice());
    if (st.hist.length > 21) st.hist.shift();

    // 1. Edge Glow reactive perimeter (all 11 NetherFlow styles)
    if (this.edgesOn) {
      this.drawEdges(g, W, H, kick, now, dt, beatTriggered);
    }

    // 2. Innovation: optional Stereo Oscilloscope ribbon across lower stage horizon
    if (this.oscilloscopeOn && timeWave) {
      this.drawOscilloscope(g, W, H, timeWave, kick);
    }

    // 3. Beat Ring around the spinning vinyl record when Cover stage is visible
    if (!coverVisible) return;

    const discEl = document.querySelector(".cs-disc");
    if (!discEl) return;
    if (!this.disc || now - this.lastMeasure > 900) {
      const cr = c.getBoundingClientRect();
      const dr = discEl.getBoundingClientRect();
      if (dr.width > 20) {
        this.disc = {
          cx: dr.left + dr.width / 2 - cr.left,
          cy: dr.top + dr.height / 2 - cr.top,
          r: discEl.offsetWidth / 2,
        };
        this.lastMeasure = now;
      }
    }
    if (!this.disc) return;

    const cx = this.disc.cx;
    const cy = this.disc.cy;
    const R = this.disc.r * (1 + kick * 0.055);
    const r0 = R * 1.07;

    if (beatTriggered) {
      for (let i = 0; i < 14; i++) {
        const ang = Math.random() * Math.PI * 2;
        const sp = R * (0.5 + Math.random() * 1.15) * (0.7 + kick * 0.8);
        st.sparks.push({
          x: cx + Math.cos(ang) * R * 1.12,
          y: cy + Math.sin(ang) * R * 1.12,
          vx: Math.cos(ang) * sp,
          vy: Math.sin(ang) * sp,
          life: 1,
          size: 1.2 + Math.random() * 2.4,
        });
      }
    }
    if (live && Math.random() < dt * 16) {
      const ang = Math.random() * Math.PI * 2;
      const sp = R * (0.14 + Math.random() * 0.28);
      st.sparks.push({
        x: cx + Math.cos(ang) * R * 1.1,
        y: cy + Math.sin(ang) * R * 1.1,
        vx: Math.cos(ang) * sp,
        vy: Math.sin(ang) * sp,
        life: 0.8,
        size: 1 + Math.random() * 1.5,
      });
    }

    const { a, b, ink } = this.pal;
    const grd = g.createRadialGradient(cx, cy, R * 0.8, cx, cy, R * 2.05);
    grd.addColorStop(0, hexToRgba(a, 0.16 + kick * 0.36));
    grd.addColorStop(1, hexToRgba(a, 0));
    g.fillStyle = grd;
    g.fillRect(cx - R * 2.1, cy - R * 2.1, R * 4.2, R * 4.2);

    const len = (arr, i) => R * (0.035 + arr[i < 64 ? i : 127 - i] * 0.5);
    const curve = (radiusFn, rot = 0) => {
      const cs = Math.cos(rot);
      const sn = Math.sin(rot);
      const pt = (i) => {
        const k = i % 128;
        const x = SPOKE_X[k];
        const y = SPOKE_Y[k];
        const q = radiusFn(k);
        return [cx + (x * cs - y * sn) * q, cy + (x * sn + y * cs) * q];
      };
      const [x0, y0] = pt(127);
      const [x1, y1] = pt(0);
      g.beginPath();
      g.moveTo((x0 + x1) / 2, (y0 + y1) / 2);
      for (let i = 0; i < 128; i++) {
        const [ax, ay] = pt(i);
        const [bx, by] = pt(i + 1);
        g.quadraticCurveTo(ax, ay, (ax + bx) / 2, (ay + by) / 2);
      }
      g.closePath();
    };

    const grad = g.createRadialGradient(cx, cy, r0, cx, cy, r0 + R * 0.56);
    grad.addColorStop(0, a);
    grad.addColorStop(0.6, b);
    grad.addColorStop(1, ink);
    g.lineCap = g.lineJoin = "round";

    const bs = this.beatStyle;
    if (bs === "Silk") {
      for (let j = 9; j >= 0; j--) {
        const histB = st.hist[Math.max(0, st.hist.length - 1 - j * 2)];
        curve((i) => r0 + R * 0.025 * j + len(histB, i) * (1 - j * 0.03), st.rot * 0.6 + j * 0.03);
        g.strokeStyle = j ? hexToRgba(j % 2 ? b : a, 0.7 - j * 0.06) : grad;
        g.lineWidth = j ? 1.1 : 2.4;
        g.stroke();
      }
    } else if (bs === "Aura") {
      g.globalCompositeOperation = "lighter";
      for (const [k, col, rot] of [[1.4, b, st.rot], [1.1, a, -st.rot * 1.4], [0.75, ink, st.rot * 0.6]]) {
        curve((i) => r0 + (len(st.slow, i) * 0.6 + len(st.bands, i) * 0.4) * k, rot);
        const veil = g.createRadialGradient(cx, cy, r0 * 0.95, cx, cy, r0 + R * 0.6 * k);
        veil.addColorStop(0, hexToRgba(col, 0));
        veil.addColorStop(0.5, hexToRgba(col, 0.3));
        veil.addColorStop(1, hexToRgba(col, 0));
        g.fillStyle = veil;
        g.fill();
      }
      g.globalCompositeOperation = "source-over";
    } else if (bs === "Petals") {
      const P = (ang, rad) => [cx + Math.cos(ang) * rad, cy + Math.sin(ang) * rad];
      for (let n = 0; n < 16; n++) {
        let top = 0;
        for (let i = n * 8; i < n * 8 + 8; i++) top = Math.max(top, len(st.bands, i));
        const L = top * 1.35;
        const a0 = SPOKE[n * 8] - Math.PI / 128 + st.rot * 0.5;
        const a1 = a0 + Math.PI / 8;
        const am = (a0 + a1) / 2;
        g.beginPath();
        g.moveTo(...P(a0 + 0.03, r0));
        g.bezierCurveTo(...P(a0 - 0.02, r0 + L * 0.45), ...P(am - 0.07, r0 + L * 0.9), ...P(am, r0 + L));
        g.bezierCurveTo(...P(am + 0.07, r0 + L * 0.9), ...P(a1 + 0.02, r0 + L * 0.45), ...P(a1 - 0.03, r0));
        g.closePath();
        const fade = g.createRadialGradient(cx, cy, r0, cx, cy, r0 + L);
        fade.addColorStop(0, hexToRgba(a, 0.72));
        fade.addColorStop(1, hexToRgba(b, 0.14));
        g.fillStyle = fade;
        g.fill();
        g.strokeStyle = hexToRgba(ink, 0.25);
        g.lineWidth = 1;
        g.stroke();
      }
    } else if (bs === "Liquid") {
      const crest = (i) => r0 + len(st.bands, i) * 1.1;
      const sheen = g.createLinearGradient(cx, cy - R * 1.7, cx, cy + R * 1.7);
      sheen.addColorStop(0, a);
      sheen.addColorStop(1, b);
      curve(crest);
      g.fillStyle = sheen;
      g.globalAlpha = 0.62;
      g.fill();
      g.globalAlpha = 1;
      g.save();
      g.clip();
      g.translate(-R * 0.03, -R * 0.03);
      curve((i) => crest(i) - R * 0.02);
      g.strokeStyle = hexToRgba(ink, 0.55);
      g.lineWidth = 2;
      g.stroke();
      g.restore();
      curve(crest);
      g.strokeStyle = hexToRgba(ink, 0.35);
      g.lineWidth = 1;
      g.stroke();
    } else if (bs === "Nova") {
      g.globalCompositeOperation = "lighter";
      const rays = g.createRadialGradient(cx, cy, r0, cx, cy, r0 + R * 1.6);
      rays.addColorStop(0, hexToRgba(ink, 0.9));
      rays.addColorStop(0.12, hexToRgba(a, 0.7));
      rays.addColorStop(0.5, hexToRgba(b, 0.25));
      rays.addColorStop(1, hexToRgba(b, 0));
      g.fillStyle = rays;
      for (let i = 0; i < 128; i++) {
        const bv = st.bands[i < 64 ? i : 127 - i];
        const ang = SPOKE[i] + st.rot * 0.4;
        const L = R * (0.12 + bv * 1.3) * (1 + kick * 0.3);
        const w = (Math.PI / 128) * (0.5 + bv);
        g.globalAlpha = 0.2 + bv * 0.8;
        g.beginPath();
        g.moveTo(cx + Math.cos(ang - w) * r0, cy + Math.sin(ang - w) * r0);
        g.lineTo(cx + Math.cos(ang) * (r0 + L), cy + Math.sin(ang) * (r0 + L));
        g.lineTo(cx + Math.cos(ang + w) * r0, cy + Math.sin(ang + w) * r0);
        g.fill();
      }
      g.globalAlpha = 1;
      const cr = r0 * (1.35 + kick * 0.2);
      const cor = g.createRadialGradient(cx, cy, r0 * 0.95, cx, cy, cr);
      cor.addColorStop(0, hexToRgba(ink, 0.28 + kick * 0.35));
      cor.addColorStop(0.35, hexToRgba(a, 0.2));
      cor.addColorStop(1, hexToRgba(a, 0));
      g.fillStyle = cor;
      g.beginPath();
      g.arc(cx, cy, cr, 0, Math.PI * 2);
      g.fill();
      for (const [half, th, al] of [[R * 3.4, 1.2 + kick * 3, 0.18 + kick * 0.55], [R * 1.5, 4 + kick * 7, 0.07 + kick * 0.2]]) {
        const fl = g.createLinearGradient(cx - half, 0, cx + half, 0);
        fl.addColorStop(0, hexToRgba(a, 0));
        fl.addColorStop(0.5, hexToRgba(ink, al));
        fl.addColorStop(1, hexToRgba(a, 0));
        g.fillStyle = fl;
        g.fillRect(cx - half, cy - th / 2, half * 2, th);
      }
      g.globalCompositeOperation = "source-over";
    } else if (bs === "Vortex") {
      if (!st.dust) {
        st.dust = Array.from({ length: 420 }, (_, k) => {
          const f = Math.pow(Math.random(), 0.8);
          return { f, a0: (k % 3) * 2.094 + f * 3.6 + (Math.random() - 0.5) * 0.55, v: 0.97 + Math.random() * 0.06, s: 0.5 + Math.random() * 1.6, c: Math.random() };
        });
      }
      st.spin += dt * (0.4 + kick * 1.2);
      g.globalCompositeOperation = "lighter";
      for (const p of st.dust) {
        const ang = p.a0 + st.spin * p.v;
        const k = Math.floor((((ang + Math.PI / 2) % 6.2832) + 6.2832) % 6.2832 / 6.2832 * 128) % 128;
        const bv = st.bands[k < 64 ? k : 127 - k];
        const rr = r0 + R * (0.06 + p.f * 1.28) * (1 + bv * 0.45 + kick * 0.12);
        const trail = 0.06 + bv * 0.2 + kick * 0.1;
        g.strokeStyle = hexToRgba(p.c < 0.5 ? a : p.c < 0.85 ? b : ink, (0.2 + bv * 0.8) * (1 - p.f * 0.6));
        g.lineWidth = p.s * (1 + bv * 1.3);
        g.beginPath();
        g.arc(cx, cy, rr, ang - trail, ang);
        g.stroke();
      }
      g.globalCompositeOperation = "source-over";
    } else if (bs === "Flame") {
      g.globalCompositeOperation = "lighter";
      const fire = g.createRadialGradient(cx, cy, r0 * 0.97, cx, cy, r0 + R);
      fire.addColorStop(0, hexToRgba(ink, 0.85));
      fire.addColorStop(0.12, hexToRgba(a, 0.75));
      fire.addColorStop(0.45, hexToRgba(b, 0.35));
      fire.addColorStop(1, hexToRgba(b, 0));
      g.fillStyle = fire;
      const tt = now / 1000;
      for (const [k, sp, al] of [[1, 1, 0.5], [0.72, 1.6, 0.45], [0.45, 2.3, 0.6]]) {
        curve((i) => {
          const j = i < 64 ? i : 127 - i;
          const bv = st.slow[j] * 0.6 + st.bands[j] * 0.4;
          const lick = Math.abs(Math.sin(i * 0.9 + tt * 7 * sp) * Math.sin(i * 0.37 - tt * 4.3 * sp + k * 3));
          return r0 + R * (0.05 + bv * 0.85 * k) * (0.3 + 0.7 * lick) * (1 + kick * 0.25);
        }, -st.rot * 0.2);
        g.globalAlpha = al;
        g.fill();
      }
      g.globalAlpha = 1;
      g.globalCompositeOperation = "source-over";
    } else {
      // Wave (default signature ring)
      curve((i) => r0 + len(st.slow, i) * 1.3);
      g.fillStyle = hexToRgba(b, 0.18);
      g.fill();
      curve((i) => r0 + len(st.bands, i));
      g.fillStyle = hexToRgba(a, 0.3);
      g.fill();
      g.strokeStyle = hexToRgba(a, 0.22);
      g.lineWidth = 8;
      g.stroke();
      g.strokeStyle = grad;
      g.lineWidth = 2.4;
      g.stroke();
      curve((i) => r0 + len(st.bands, i) * 0.55);
      g.strokeStyle = hexToRgba(ink, 0.55);
      g.lineWidth = 1.2;
      g.stroke();
    }

    // Sparks
    g.fillStyle = ink;
    for (const p of st.sparks) {
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.vx *= 1 - dt * 0.6;
      p.vy *= 1 - dt * 0.6;
      p.life -= dt * 0.7;
      g.globalAlpha = Math.max(0, p.life);
      g.fillRect(p.x - p.size / 2, p.y - p.size / 2, p.size, p.size);
    }
    g.globalAlpha = 1;
    st.sparks = st.sparks.filter((p) => p.life > 0).slice(-140);
  }

  drawEdges(g, W, H, kick, now, dt, beat) {
    const st = this.state;
    const { a, b, ink } = this.pal;
    const D = Math.min(W, H) * (W <= 720 ? 0.095 : 0.068);
    const bass = (st.bands[0] + st.bands[1] + st.bands[2] + st.bands[3]) / 4;
    const sides = [
      [W, (s, d) => [s, H - d]],
      [W, (s, d) => [W - s, d]],
      [H, (s, d) => [d, s]],
      [H, (s, d) => [W - d, s]],
    ];
    const wavePath = (len, at, dFn, closed) => {
      const N = 64;
      const P = (i) => at((i / N) * len, dFn(Math.min(63, Math.round(Math.abs(i / N - 0.5) * 126))));
      g.beginPath();
      let [px, py] = P(0);
      if (closed) {
        g.moveTo(...at(0, 0));
        g.lineTo(px, py);
      } else g.moveTo(px, py);
      for (let i = 1; i <= N; i++) {
        const [qx, qy] = P(i);
        g.quadraticCurveTo(px, py, (px + qx) / 2, (py + qy) / 2);
        px = qx;
        py = qy;
      }
      g.lineTo(px, py);
      if (closed) {
        g.lineTo(...at(len, 0));
        g.closePath();
      }
    };
    const framePath = (s) => {
      g.beginPath();
      g.roundRect(s, s, W - 2 * s, H - 2 * s, Math.max(4, Math.min(28, Math.min(W, H) * 0.04) - s * 0.3));
    };
    const reach = (src, f) => (k) => D * (0.04 + src[k] * 0.96) * f;
    const band = (i, B) => Math.min(63, Math.round(Math.abs((i + 0.5) / B - 0.5) * 126));
    const es = this.edgeStyle;

    g.lineJoin = g.lineCap = "round";
    if (es === "Frame") {
      const inset = 3 + D * 0.08;
      const per = 2 * (W + H - 4 * inset);
      const seg = per * (0.05 + kick * 0.07);
      framePath(inset);
      g.strokeStyle = hexToRgba(a, 0.08 + bass * 0.22);
      g.lineWidth = 10 + bass * 24;
      g.stroke();
      g.strokeStyle = hexToRgba(a, 0.4 + bass * 0.55);
      g.lineWidth = 1.5 + bass * 4;
      g.stroke();
      st.run = (st.run + dt * per * (0.06 + bass * 0.3) + (beat ? per * 0.1 : 0)) % per;
      g.setLineDash([seg, per - seg]);
      for (const [off, col] of [[0, ink], [per / 2, b]]) {
        g.lineDashOffset = -st.run - off;
        g.strokeStyle = hexToRgba(col, 0.3);
        g.lineWidth = 9;
        g.stroke();
        g.strokeStyle = hexToRgba(col, 0.95);
        g.lineWidth = 2.5;
        g.stroke();
      }
      g.setLineDash([]);
      g.lineDashOffset = 0;
      return;
    }
    if (es === "Ripple") {
      if (beat) st.rip.push({ t: now, s: 0.55 + kick * 0.45 });
      st.rip = st.rip.filter((r) => now - r.t < 1100).slice(-8);
      framePath(2);
      g.strokeStyle = hexToRgba(a, 0.14 + bass * 0.4);
      g.lineWidth = 2 + bass * 6;
      g.stroke();
      for (const r of st.rip) {
        const p = (now - r.t) / 1100;
        framePath(2 + D * 2.4 * (1 - Math.pow(1 - p, 2)));
        g.strokeStyle = hexToRgba(p < 0.25 ? ink : a, (1 - p) * r.s);
        g.lineWidth = 1 + 4 * (1 - p);
        g.stroke();
      }
      return;
    }
    if (es === "Glow") {
      const slow = st.slow.reduce((x, y) => x + y, 0) / st.slow.length;
      const deep = D * (0.5 + bass * 1.6);
      const boxes = [
        [0, H, 0, H - deep, W, deep, 0, H - deep],
        [0, 0, 0, deep, W, deep, 0, 0],
        [0, 0, deep, 0, deep, H, 0, 0],
        [W, 0, W - deep, 0, deep, H, W - deep, 0],
      ];
      for (const [x0, y0, x1, y1, w, h, x, y] of boxes) {
        const gr = g.createLinearGradient(x0, y0, x1, y1);
        gr.addColorStop(0, hexToRgba(a, 0.16 + bass * 0.46));
        gr.addColorStop(0.45, hexToRgba(b, 0.05 + slow * 0.12));
        gr.addColorStop(1, hexToRgba(b, 0));
        g.fillStyle = gr;
        g.fillRect(x, y, w, h);
      }
      return;
    }
    if (es === "Rim") {
      const s = 1.5;
      const thick = 4 + bass * 10;
      framePath(s);
      g.strokeStyle = hexToRgba(a, 0.25 + bass * 0.45);
      g.lineWidth = thick * 1.8;
      g.stroke();
      g.strokeStyle = hexToRgba(ink, 0.35 + kick * 0.55);
      g.lineWidth = 1.5;
      g.stroke();
      return;
    }

    const mids = st.slow.slice(8, 40).reduce((x, y) => x + y, 0) / 32;
    if (es === "Aurora") g.globalCompositeOperation = "lighter";

    for (const [len, at] of sides) {
      if (es === "Dots") {
        const B = Math.max(8, Math.round(len / Math.max(14, D * 0.32)));
        for (let i = 0; i < B; i++) {
          const v = st.bands[band(i, B)];
          const [x, y] = at(((i + 0.5) / B) * len, 4 + D * 0.14);
          if (v > 0.35) {
            g.fillStyle = hexToRgba(a, (v - 0.35) * 0.35);
            g.beginPath();
            g.arc(x, y, 3 + v * D * 0.16, 0, Math.PI * 2);
            g.fill();
          }
          g.fillStyle = hexToRgba(v > 0.6 ? ink : a, 0.2 + v * 0.8);
          g.beginPath();
          g.arc(x, y, 1.6 + v * D * 0.07, 0, Math.PI * 2);
          g.fill();
        }
      } else if (es === "Aurora") {
        const t = now / 1000;
        const [x0, y0] = at(len / 2, 0);
        const [x1, y1] = at(len / 2, D * 1.65);
        for (const [k, col, sp] of [[0, a, 0.5], [1, b, 0.8], [2, ink, 1.3]]) {
          const gr = g.createLinearGradient(x0, y0, x1, y1);
          gr.addColorStop(0, hexToRgba(col, (k === 2 ? 0.07 : 0.2) * (0.45 + mids * 1.1 + bass * 0.5)));
          gr.addColorStop(1, hexToRgba(col, 0));
          g.beginPath();
          g.moveTo(...at(0, 0));
          for (let i = 0; i <= 48; i++) {
            const u = i / 48;
            const dVal = D * (0.45 + 0.4 * Math.sin(u * 9 + t * sp + k * 2.1) * Math.sin(u * 3.3 - t * sp * 0.6 + k)) * (0.7 + mids * 1.1 + bass * 0.5) * (0.2 + 0.8 * Math.sin(Math.PI * u));
            g.lineTo(...at(u * len, dVal));
          }
          g.lineTo(...at(len, 0));
          g.closePath();
          g.fillStyle = gr;
          g.fill();
        }
      } else if (es === "Spikes") {
        const B = Math.max(24, Math.round(len / 18));
        const w = len / B;
        const [x0, y0] = at(len / 2, 0);
        const [x1, y1] = at(len / 2, D * 1.3);
        g.beginPath();
        g.moveTo(...at(0, 0));
        for (let i = 0; i < B; i++) {
          g.lineTo(...at((i + 0.5) * w, reach(st.bands, 1.3)(band(i, B))));
          g.lineTo(...at((i + 1) * w, 0));
        }
        g.closePath();
        const gr = g.createLinearGradient(x0, y0, x1, y1);
        gr.addColorStop(0, hexToRgba(a, 0.78));
        gr.addColorStop(1, hexToRgba(b, 0.06));
        g.fillStyle = gr;
        g.fill();
        g.strokeStyle = hexToRgba(ink, 0.42);
        g.lineWidth = 1;
        g.stroke();
      } else if (es === "Bars") {
        const B = Math.max(18, Math.round(len / 22));
        const step = len / B;
        for (let i = 0; i < B; i++) {
          const v = reach(st.bands, 1.15)(band(i, B));
          const [x0, y0] = at((i + 0.5) * step, 2);
          const [x1, y1] = at((i + 0.5) * step, 2 + v);
          g.strokeStyle = hexToRgba(i % 2 ? b : a, 0.65);
          g.lineWidth = Math.max(2, step * 0.42);
          g.beginPath();
          g.moveTo(x0, y0);
          g.lineTo(x1, y1);
          g.stroke();
        }
      } else if (es === "Neon" || es === "Trace") {
        wavePath(len, at, reach(st.bands, 1.05), false);
        g.strokeStyle = hexToRgba(a, es === "Neon" ? 0.35 : 0.14);
        g.lineWidth = es === "Neon" ? 9 : 4;
        g.stroke();
        g.strokeStyle = hexToRgba(es === "Neon" ? ink : b, es === "Neon" ? 0.92 : 0.7);
        g.lineWidth = es === "Neon" ? 2 : 1.5;
        g.stroke();
      } else {
        // Wave (default)
        wavePath(len, at, reach(st.slow, 1.2), true);
        g.fillStyle = hexToRgba(b, 0.16);
        g.fill();
        wavePath(len, at, reach(st.bands, 0.95), true);
        g.fillStyle = hexToRgba(a, 0.28);
        g.fill();
        wavePath(len, at, reach(st.bands, 0.95), false);
        g.strokeStyle = hexToRgba(ink, 0.42);
        g.lineWidth = 1.2;
        g.stroke();
      }
    }
    if (es === "Aurora") g.globalCompositeOperation = "source-over";
  }

  drawOscilloscope(g, W, H, timeWave, kick) {
    const cy = H - 134;
    const amp = 26 + kick * 28;
    const n = timeWave.length;
    g.save();
    g.globalCompositeOperation = "lighter";
    g.beginPath();
    for (let i = 0; i < n; i += 2) {
      const x = (i / (n - 1)) * W;
      const y = cy + ((timeWave[i] - 128) / 128) * amp;
      if (i === 0) g.moveTo(x, y);
      else g.lineTo(x, y);
    }
    g.strokeStyle = hexToRgba(this.pal.a, 0.32);
    g.lineWidth = 6;
    g.stroke();
    g.strokeStyle = hexToRgba(this.pal.ink, 0.72);
    g.lineWidth = 1.6;
    g.stroke();
    g.restore();
  }
}
