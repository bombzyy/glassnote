// Full 27-animation kinetic typography lyrics engine + particle FX + Extreme Lyrics Cut mode for Glassnote v2.0.
// Clear: classic, tower, lens, pop, drift, wall, fisheye, fisheye-emoji, emoji-stack
// Motion: wave, spiral, shatter, fireworks, swarm, blackhole, ribbon
// 3D: cylinder, globe, helix, dna, tornado, knot, mobius, orbit, atom, tunnel, cube
// Extreme cut styles: slam, echo, marker, vhs, typewriter, decode, chrome, neon, split-flap, strobe, highlighter, ripple
// Based on NetherFlow by Volodya.rua (GPL-3.0).

import { EMOJI_WORDS } from "./catalogs.js";

const EXTREME_CUTS = [
  "slam", "echo", "marker", "vhs", "typewriter", "decode",
  "chrome", "neon", "flap", "strobe", "highlighter", "ripple",
];

function fmtMs(ms) {
  const s = Math.max(0, Math.floor(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

function findEmoji(text) {
  const words = (text || "").toLowerCase().replace(/[^a-z\s]/g, "").split(/\s+/);
  for (const w of words) {
    if (EMOJI_WORDS[w]) return EMOJI_WORDS[w];
  }
  return "";
}

function scrambleText(target, progress) {
  const chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#%&*";
  const reveal = Math.floor(target.length * Math.max(0, Math.min(1, progress)));
  let out = "";
  for (let i = 0; i < target.length; i++) {
    const ch = target[i];
    if (ch === " " || i < reveal) out += ch;
    else out += chars[(i * 7 + Math.floor(progress * 97)) % chars.length];
  }
  return out;
}

export class LyricsRenderer {
  constructor({ container, scroller, mapEl, kinEl, kinCanvas, onSeek, onActiveLineChange }) {
    this.container = container;
    this.scroller = scroller;
    this.mapEl = mapEl;
    this.kinEl = kinEl || null;
    this.kinCanvas = kinCanvas || null;
    this.kinCtx = kinCanvas ? kinCanvas.getContext("2d") : null;
    this.onSeek = onSeek;
    this.onActiveLineChange = onActiveLineChange;

    this.payload = null;
    this.lineNodes = [];
    this.wordNodesByLine = [];
    this.activeIdx = -1;
    this.activeWordKey = "";
    this.offsetMs = 0;
    this.animationMode = "tower";
    this.extreme = false;
    this.extremeCut = "slam";
    this.cutStartedAt = 0;
    this.userScrolled = false;
    this.scrollLockTimer = null;
    this.pal = { a: "#ff4a1c", b: "#ffb21e", ink: "#f6ede4" };

    this.particles = [];
    this.lastParticleFrame = performance.now();

    this.scroller.addEventListener("wheel", () => this.pauseAutoScroll(), { passive: true });
    this.scroller.addEventListener("touchmove", () => this.pauseAutoScroll(), { passive: true });
  }

  setColors(a, b, ink) {
    if (a) this.pal.a = a;
    if (b) this.pal.b = b;
    if (ink) this.pal.ink = ink;
  }

  setAnimationMode(mode) {
    this.animationMode = (mode || "tower").toLowerCase();
    document.body.dataset.anim = this.animationMode;
    this.lineNodes.forEach(({ el }) => {
      el.style.transform = "";
      el.style.opacity = "";
    });
    if (!["shatter", "fireworks", "swarm"].includes(this.animationMode)) {
      this.particles = [];
    }
  }

  setExtreme(enabled) {
    this.extreme = Boolean(enabled);
    document.body.classList.toggle("extreme", this.extreme);
    if (this.kinEl) this.kinEl.hidden = !this.extreme;
    if (!this.extreme && this.kinEl) {
      this.kinEl.innerHTML = "";
    }
  }

  setOffsetMs(ms) {
    this.offsetMs = ms;
  }

  pauseAutoScroll() {
    if (!this.payload || this.payload.mode === "plain" || this.payload.mode === "not_found") return;
    this.userScrolled = true;
    clearTimeout(this.scrollLockTimer);
    this.scrollLockTimer = setTimeout(() => { this.userScrolled = false; }, 7000);
  }

  showLoading() {
    this.payload = null;
    this.lineNodes = [];
    this.wordNodesByLine = [];
    this.activeIdx = -1;
    this.container.innerHTML = `<p class="lyric-empty">Listening for lyrics…</p>`;
    if (this.mapEl) this.mapEl.innerHTML = "";
    if (this.kinEl) this.kinEl.innerHTML = "";
  }

  render(payload) {
    this.payload = payload;
    this.activeIdx = -1;
    this.activeWordKey = "";
    this.userScrolled = false;
    this.lineNodes = [];
    this.wordNodesByLine = [];
    this.container.innerHTML = "";
    if (this.mapEl) this.mapEl.innerHTML = "";
    if (this.kinEl) this.kinEl.innerHTML = "";

    if (!payload || payload.mode === "not_found") {
      this.container.innerHTML = `<p class="lyric-empty">No synced lyrics yet.<br><small>Switch to the spinning vinyl cover stage or enjoy the live shader.</small></p>`;
      return;
    }
    if (payload.mode === "instrumental") {
      this.container.innerHTML = `<p class="lyric-empty">Instrumental<br><small>Pure sound and light.</small></p>`;
      return;
    }

    const frag = document.createDocumentFragment();
    const isPlain = payload.mode === "plain";

    payload.lines.forEach((line, idx) => {
      const el = document.createElement("div");
      el.className = "lyric-line";
      if (isPlain) el.classList.add("is-plain");
      if (line.lane === 1) el.classList.add("lane-1");

      const emoji = findEmoji(line.text);
      if (emoji) el.dataset.emoji = emoji;

      if (line.start_ms != null) {
        const ts = document.createElement("span");
        ts.className = "lyric-ts";
        ts.textContent = fmtMs(line.start_ms);
        el.appendChild(ts);
        el.addEventListener("click", () => {
          this.onSeek(Math.max(0, (line.start_ms - this.offsetMs) / 1000));
          this.userScrolled = false;
        });
      }

      const wordEls = [];
      if (!isPlain && line.words && line.words.length > 0) {
        line.words.forEach((w) => {
          const sp = document.createElement("span");
          sp.className = "lw";
          sp.textContent = w.text.trimEnd();
          el.appendChild(sp);
          wordEls.push({ el: sp, text: w.text.trimEnd(), startMs: w.start_ms, endMs: w.end_ms });
        });
      } else {
        const sp = document.createElement("span");
        sp.textContent = line.text || " ";
        el.appendChild(sp);
      }

      if (emoji) {
        const em = document.createElement("span");
        em.className = "lyric-emoji";
        em.textContent = emoji;
        em.setAttribute("aria-hidden", "true");
        el.appendChild(em);
      }

      this.lineNodes.push({ el, text: line.text, startMs: line.start_ms, endMs: line.end_ms });
      this.wordNodesByLine.push(wordEls);
      frag.appendChild(el);

      if (this.mapEl && line.start_ms != null && (idx % Math.max(1, Math.floor(payload.lines.length / 20)) === 0)) {
        const tick = document.createElement("button");
        tick.className = "map-tick";
        tick.title = `${fmtMs(line.start_ms)} · ${line.text.slice(0, 32)}`;
        tick.dataset.idx = String(idx);
        tick.addEventListener("click", () => {
          this.onSeek(Math.max(0, (line.start_ms - this.offsetMs) / 1000));
        });
        this.mapEl.appendChild(tick);
      }
    });

    this.container.appendChild(frag);
    this.scroller.scrollTop = 0;
  }

  getActiveLineText() {
    if (this.activeIdx >= 0 && this.lineNodes[this.activeIdx]) return this.lineNodes[this.activeIdx].text;
    return "";
  }

  spawnBurst(kind, kick = 0.5) {
    if (!this.kinCanvas) return;
    const W = this.kinCanvas.clientWidth || window.innerWidth;
    const H = this.kinCanvas.clientHeight || window.innerHeight;
    const cx = W * (kind === "fireworks" ? 0.25 + Math.random() * 0.5 : 0.48);
    const cy = H * (kind === "fireworks" ? 0.24 + Math.random() * 0.36 : 0.48);
    const count = kind === "shatter" ? 24 : kind === "fireworks" ? 30 : 18;
    for (let i = 0; i < count; i++) {
      const ang = (Math.PI * 2 * i) / count + (Math.random() - 0.5) * 0.4;
      const spd = (kind === "shatter" ? 130 : kind === "fireworks" ? 160 : 80) * (0.45 + Math.random() * 0.9) * (0.7 + kick * 0.6);
      this.particles.push({
        kind,
        x: cx + (Math.random() - 0.5) * 40,
        y: cy + (Math.random() - 0.5) * 20,
        vx: Math.cos(ang) * spd,
        vy: Math.sin(ang) * spd - (kind === "fireworks" ? 40 : 0),
        rot: Math.random() * 6.28,
        vr: (Math.random() - 0.5) * 8,
        size: kind === "shatter" ? 4 + Math.random() * 8 : 2 + Math.random() * 3.5,
        life: 1,
        color: i % 3 === 0 ? this.pal.ink : i % 2 === 0 ? this.pal.b : this.pal.a,
      });
    }
    if (this.particles.length > 260) this.particles = this.particles.slice(-260);
  }

  renderParticlesAndExtreme(now, kick, curWord) {
    if (!this.kinCanvas || !this.kinCtx) return;
    const c = this.kinCanvas;
    const g = this.kinCtx;
    const W = c.clientWidth || window.innerWidth;
    const H = c.clientHeight || window.innerHeight;
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    if (c.width !== Math.round(W * dpr) || c.height !== Math.round(H * dpr)) {
      c.width = Math.round(W * dpr);
      c.height = Math.round(H * dpr);
    }
    const dt = Math.min(0.05, (now - this.lastParticleFrame) / 1000);
    this.lastParticleFrame = now;
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, W, H);

    // Light leak / kick strobe for Extreme cut mode
    if (this.extreme && kick > 0.14) {
      const leak = g.createRadialGradient(W * 0.5, H * 0.5, 20, W * 0.5, H * 0.5, Math.max(W, H) * 0.72);
      leak.addColorStop(0, "rgba(255,255,255,0)");
      leak.addColorStop(1, `${this.pal.a}${Math.round(Math.min(55, kick * 70)).toString(16).padStart(2, "0")}`);
      g.fillStyle = leak;
      g.fillRect(0, 0, W, H);
    }

    // Particle FX for Shatter / Fireworks / Swarm
    if (this.particles.length) {
      for (const p of this.particles) {
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        if (p.kind === "swarm") {
          p.vx += (W * 0.5 - p.x) * dt * 0.9;
          p.vy += (H * 0.45 - p.y) * dt * 0.9;
          p.vx *= 0.97;
          p.vy *= 0.97;
        } else {
          p.vy += (p.kind === "shatter" ? 260 : 120) * dt;
          p.vx *= 0.98;
        }
        p.rot += p.vr * dt;
        p.life -= dt * (p.kind === "swarm" ? 0.55 : 0.85);
        g.save();
        g.globalAlpha = Math.max(0, p.life);
        g.translate(p.x, p.y);
        g.rotate(p.rot);
        g.fillStyle = p.color;
        if (p.kind === "shatter") {
          g.beginPath();
          g.moveTo(0, -p.size);
          g.lineTo(p.size * 0.7, p.size * 0.6);
          g.lineTo(-p.size * 0.8, p.size * 0.3);
          g.closePath();
          g.fill();
        } else {
          g.beginPath();
          g.arc(0, 0, p.size, 0, Math.PI * 2);
          g.fill();
        }
        g.restore();
      }
      this.particles = this.particles.filter((p) => p.life > 0);
    }

    // Live Decode / Typewriter update on Extreme cut overlay
    if (this.extreme && this.kinEl && this.activeIdx >= 0) {
      const elapsed = (now - this.cutStartedAt) / 420;
      const wordEl = this.kinEl.querySelector(".kin-word");
      const rawLine = this.lineNodes[this.activeIdx]?.text || "";
      if (wordEl && this.extremeCut === "decode") {
        wordEl.textContent = scrambleText(curWord || rawLine, elapsed);
      } else if (wordEl && this.extremeCut === "typewriter") {
        const len = Math.ceil(rawLine.length * Math.min(1, elapsed * 1.1));
        wordEl.textContent = rawLine.slice(0, len);
      }
    }
  }

  triggerExtremeCut(lineText, wordText) {
    if (!this.extreme || !this.kinEl) return;
    this.extremeCut = EXTREME_CUTS[Math.floor(Math.random() * EXTREME_CUTS.length)];
    this.cutStartedAt = performance.now();
    const display = (wordText || lineText || "").toUpperCase();
    const safeLine = (lineText || "").replace(/</g, "&lt;").replace(/>/g, "&gt;");
    const safeDisp = display.replace(/</g, "&lt;").replace(/>/g, "&gt;");
    this.kinEl.className = `kin-overlay cut-${this.extremeCut}`;
    if (this.extremeCut === "echo") {
      this.kinEl.innerHTML = `<div class="kin-echo"><span>${safeDisp}</span><span>${safeDisp}</span><span>${safeDisp}</span></div><small class="kin-sub">${safeLine}</small>`;
    } else if (this.extremeCut === "flap") {
      const chars = safeDisp.slice(0, 14).split("").map((c) => `<i>${c === " " ? "&nbsp;" : c}</i>`).join("");
      this.kinEl.innerHTML = `<div class="kin-flap">${chars}</div><small class="kin-sub">${safeLine}</small>`;
    } else {
      this.kinEl.innerHTML = `<div class="kin-word" data-text="${safeDisp}">${safeDisp}</div><small class="kin-sub">${safeLine}</small>`;
    }
  }

  update(playbackSec, energy = { low: 0, mid: 0, high: 0, beat: 0 }) {
    const now = performance.now();
    const b = energy.beat || 0;

    if (!this.payload || (this.payload.mode !== "word_synced" && this.payload.mode !== "line_synced")) {
      this.renderParticlesAndExtreme(now, b, "");
      return;
    }

    const nowMs = playbackSec * 1000 + this.offsetMs;
    const count = this.lineNodes.length;
    if (!count) return;

    let bestIdx = -1;
    for (let i = 0; i < count; i++) {
      const { startMs } = this.lineNodes[i];
      if (startMs != null && startMs <= nowMs + 120) bestIdx = i;
      else break;
    }

    if (bestIdx !== this.activeIdx) {
      this.activeIdx = bestIdx;
      const lineText = this.getActiveLineText();
      if (this.onActiveLineChange) this.onActiveLineChange(lineText);

      if (["shatter", "fireworks", "swarm"].includes(this.animationMode) && bestIdx >= 0) {
        this.spawnBurst(this.animationMode, b);
      }
      if (this.extreme && bestIdx >= 0) {
        this.triggerExtremeCut(lineText, "");
      }

      for (let i = 0; i < count; i++) {
        const { el } = this.lineNodes[i];
        const dist = bestIdx < 0 ? i : i - bestIdx;
        el.classList.toggle("is-active", i === bestIdx);
        el.classList.toggle("is-near", Math.abs(dist) === 1 || Math.abs(dist) === 2);
        el.classList.toggle("is-past", bestIdx >= 0 && i < bestIdx);
        if (i < bestIdx) {
          this.wordNodesByLine[i].forEach((w) => {
            w.el.style.setProperty("--wp", "100%");
            w.el.classList.remove("is-current");
          });
        } else if (i > bestIdx) {
          this.wordNodesByLine[i].forEach((w) => {
            w.el.style.setProperty("--wp", "0%");
            w.el.classList.remove("is-current");
          });
        }
      }
      if (this.mapEl) {
        this.mapEl.querySelectorAll(".map-tick").forEach((tk) => {
          tk.classList.toggle("is-active", Math.abs(Number(tk.dataset.idx) - bestIdx) <= 2);
        });
      }
      if (!this.userScrolled && bestIdx >= 0) this.scrollToActive(false);
    }

    // Per-frame physics across all 27 animation families
    const m = this.animationMode;
    const t = now / 1000;
    const lo = Math.max(0, bestIdx - 4);
    const hi = Math.min(count - 1, bestIdx + 4);

    for (let i = lo; i <= hi; i++) {
      const el = this.lineNodes[i].el;
      const d = bestIdx < 0 ? i : i - bestIdx;
      const ad = Math.abs(d);

      if (m === "wave") {
        el.style.transform = `translate3d(${(Math.sin(t * 1.4 + i) * 12).toFixed(1)}px, ${(Math.sin(t * 2.2 + i * 0.7) * (8 + b * 12)).toFixed(1)}px, 0) scale(${d === 0 ? 1.05 + b * 0.04 : 0.92})`;
      } else if (m === "spiral" || m === "tornado") {
        const ang = d * (m === "tornado" ? -28 : -15);
        const xo = Math.sin(d * 0.85 + (m === "tornado" ? t * 1.4 : 0)) * (m === "tornado" ? 56 : 36);
        el.style.transform = `perspective(760px) translateX(${xo.toFixed(1)}px) rotateY(${(ang * 0.65).toFixed(1)}deg) rotateX(${ang.toFixed(1)}deg) scale(${Math.max(0.7, 1.08 - ad * 0.1).toFixed(3)})`;
      } else if (m === "lens" || m === "fisheye" || m === "fisheye-emoji") {
        const sc = Math.max(0.68, (m === "lens" ? 1.2 : 1.26) - ad * 0.18 + (d === 0 ? b * 0.06 : 0));
        el.style.transform = `perspective(620px) scale(${sc.toFixed(3)}) rotateX(${(d * -10).toFixed(1)}deg)`;
      } else if (m === "drift") {
        el.style.transform = `translateX(${(d * 22 + Math.sin(t + i) * 8).toFixed(1)}px) scale(${d === 0 ? 1.06 : 0.93})`;
      } else if (m === "ribbon" || m === "mobius") {
        const sk = m === "mobius" ? Math.sin(t * 1.2 + d) * 16 : d === 0 ? -4 : -11;
        el.style.transform = `perspective(700px) skewX(${sk.toFixed(1)}deg) rotateY(${(m === "mobius" ? Math.cos(t + d) * 14 : 0).toFixed(1)}deg) translateX(${(d * -14).toFixed(1)}px) scale(${d === 0 ? 1.07 : 0.92})`;
      } else if (m === "cylinder" || m === "globe" || m === "cube") {
        const rx = d * (m === "cube" ? -34 : m === "globe" ? -24 : -19);
        const tz = d === 0 ? 48 + b * 24 : -ad * (m === "cube" ? 66 : 52);
        el.style.transform = `perspective(920px) translateZ(${tz.toFixed(0)}px) rotateX(${rx}deg) scale(${Math.max(0.72, 1.07 - ad * 0.09).toFixed(3)})`;
      } else if (m === "helix" || m === "dna" || m === "orbit" || m === "atom") {
        const phase = t * (m === "dna" ? 1.8 : 1.35) + i * 0.9;
        const xo = Math.sin(phase) * (m === "dna" ? 44 : 30);
        const tz = Math.cos(phase) * (m === "orbit" || m === "atom" ? 45 : 22);
        const rz = m === "orbit" || m === "atom" ? Math.sin(t + i) * 5 : 0;
        el.style.transform = `perspective(760px) translate3d(${xo.toFixed(1)}px, 0, ${tz.toFixed(0)}px) rotateZ(${rz.toFixed(1)}deg) scale(${d === 0 ? 1.07 + b * 0.05 : 0.9})`;
      } else if (m === "tunnel") {
        const tz = d === 0 ? 36 + b * 18 : d < 0 ? 150 : -ad * 118;
        el.style.transform = `perspective(580px) translateZ(${tz.toFixed(0)}px) scale(${d === 0 ? 1.08 : 0.88})`;
      } else if (m === "shatter" || m === "fireworks" || m === "swarm" || m === "blackhole" || m === "knot") {
        const pull = m === "blackhole" ? Math.sin(t * 1.4 + i) * 14 : Math.sin(i * 4.7 + t * 2) * 16;
        const rot = d === 0 ? 0 : (i % 2 === 0 ? 1 : -1) * Math.min(14, ad * 4.5);
        el.style.transform = `perspective(700px) translate(${pull.toFixed(1)}px, 0) rotate(${rot.toFixed(1)}deg) rotateY(${(m === "knot" ? Math.sin(t + i) * 18 : 0).toFixed(1)}deg) scale(${d === 0 ? 1.08 + b * 0.06 : Math.max(0.68, 0.92 - ad * 0.08).toFixed(3)})`;
      } else if (el.style.transform) {
        el.style.transform = "";
      }
    }

    // Word-by-word illumination sweeps + trigger fireworks/extreme cuts on emphasized words
    let activeWordText = "";
    for (let i = Math.max(0, bestIdx); i <= Math.min(count - 1, bestIdx + 1); i++) {
      const line = this.lineNodes[i];
      if (i !== bestIdx && (line.startMs == null || line.startMs > nowMs + 60)) continue;
      for (let wi = 0; wi < this.wordNodesByLine[i].length; wi++) {
        const w = this.wordNodesByLine[i][wi];
        if (nowMs <= w.startMs) {
          w.el.style.setProperty("--wp", "0%");
          w.el.classList.remove("is-current");
        } else if (nowMs >= w.endMs) {
          w.el.style.setProperty("--wp", "100%");
          w.el.classList.remove("is-current");
        } else {
          const pct = Math.max(0, Math.min(100, ((nowMs - w.startMs) / Math.max(40, w.endMs - w.startMs)) * 100));
          w.el.style.setProperty("--wp", `${pct.toFixed(1)}%`);
          w.el.classList.add("is-current");
          activeWordText = w.text;
          const wk = `${i}:${wi}`;
          if (wk !== this.activeWordKey) {
            this.activeWordKey = wk;
            if (["shatter", "fireworks"].includes(this.animationMode) && wi % 3 === 0) {
              this.spawnBurst(this.animationMode, b);
            }
            if (this.extreme && w.text.length >= 4 && wi % 2 === 0) {
              this.triggerExtremeCut(line.text, w.text);
            }
          }
        }
      }
    }

    this.renderParticlesAndExtreme(now, b, activeWordText);
  }

  scrollToActive(instant) {
    if (this.activeIdx < 0 || !this.lineNodes[this.activeIdx]) return;
    const node = this.lineNodes[this.activeIdx].el;
    const targetTop = node.offsetTop - this.scroller.clientHeight * 0.36 + node.offsetHeight * 0.5;
    this.scroller.scrollTo({ top: Math.max(0, targetTop), behavior: instant ? "auto" : "smooth" });
  }
}
