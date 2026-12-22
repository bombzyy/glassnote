// Full 27-animation kinetic typography lyrics engine for Glassnote:
// Clear: classic, tower, lens, pop, drift, wall, fisheye, fisheye-emoji, emoji-stack
// Motion: wave, spiral, shatter, fireworks, swarm, blackhole, ribbon
// 3D: cylinder, globe, helix, dna, tornado, knot, mobius, orbit, atom, tunnel, cube

import { EMOJI_WORDS } from "./catalogs.js";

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

export class LyricsRenderer {
  constructor({ container, scroller, mapEl, onSeek, onActiveLineChange }) {
    this.container = container;
    this.scroller = scroller;
    this.mapEl = mapEl;
    this.onSeek = onSeek;
    this.onActiveLineChange = onActiveLineChange;

    this.payload = null;
    this.lineNodes = [];
    this.wordNodesByLine = [];
    this.activeIdx = -1;
    this.offsetMs = 0;
    this.animationMode = "tower";
    this.userScrolled = false;
    this.scrollLockTimer = null;

    this.scroller.addEventListener("wheel", () => this.pauseAutoScroll(), { passive: true });
    this.scroller.addEventListener("touchmove", () => this.pauseAutoScroll(), { passive: true });
  }

  setAnimationMode(mode) {
    this.animationMode = (mode || "tower").toLowerCase();
    document.body.dataset.anim = this.animationMode;
    this.lineNodes.forEach(({ el }) => { el.style.transform = ""; el.style.opacity = ""; });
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
  }

  render(payload) {
    this.payload = payload;
    this.activeIdx = -1;
    this.userScrolled = false;
    this.lineNodes = [];
    this.wordNodesByLine = [];
    this.container.innerHTML = "";
    if (this.mapEl) this.mapEl.innerHTML = "";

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
          wordEls.push({ el: sp, startMs: w.start_ms, endMs: w.end_ms });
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

      // Right-edge Song Sections Map ticks
      if (this.mapEl && line.start_ms != null && (idx % Math.max(1, Math.floor(payload.lines.length / 18)) === 0)) {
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

  update(playbackSec, energy = { low: 0, mid: 0, high: 0, beat: 0 }) {
    if (!this.payload || (this.payload.mode !== "word_synced" && this.payload.mode !== "line_synced")) return;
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
      if (this.onActiveLineChange) this.onActiveLineChange(this.getActiveLineText());

      for (let i = 0; i < count; i++) {
        const { el } = this.lineNodes[i];
        const dist = bestIdx < 0 ? i : i - bestIdx;
        el.classList.toggle("is-active", i === bestIdx);
        el.classList.toggle("is-near", Math.abs(dist) === 1 || Math.abs(dist) === 2);
        el.classList.toggle("is-past", bestIdx >= 0 && i < bestIdx);
        if (i < bestIdx) {
          this.wordNodesByLine[i].forEach((w) => { w.el.style.setProperty("--wp", "100%"); w.el.classList.remove("is-current"); });
        } else if (i > bestIdx) {
          this.wordNodesByLine[i].forEach((w) => { w.el.style.setProperty("--wp", "0%"); w.el.classList.remove("is-current"); });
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
    const b = energy.beat || 0;
    const t = performance.now() / 1000;
    const lo = Math.max(0, bestIdx - 4);
    const hi = Math.min(count - 1, bestIdx + 4);

    for (let i = lo; i <= hi; i++) {
      const el = this.lineNodes[i].el;
      const d = bestIdx < 0 ? i : i - bestIdx;
      const ad = Math.abs(d);

      if (m === "wave") {
        el.style.transform = `translate3d(${(Math.sin(t * 1.4 + i) * 10).toFixed(1)}px, ${(Math.sin(t * 2.2 + i * 0.7) * (7 + b * 11)).toFixed(1)}px, 0) scale(${d === 0 ? 1.05 + b * 0.04 : 0.92})`;
      } else if (m === "spiral" || m === "tornado") {
        const ang = d * (m === "tornado" ? -26 : -14);
        const xo = Math.sin(d * 0.8 + (m === "tornado" ? t : 0)) * (m === "tornado" ? 48 : 34);
        el.style.transform = `perspective(760px) translateX(${xo.toFixed(1)}px) rotateY(${(ang * 0.6).toFixed(1)}deg) rotateX(${ang.toFixed(1)}deg) scale(${Math.max(0.72, 1.08 - ad * 0.1).toFixed(3)})`;
      } else if (m === "lens" || m === "fisheye" || m === "fisheye-emoji") {
        const sc = Math.max(0.68, (m === "lens" ? 1.18 : 1.24) - ad * 0.18 + (d === 0 ? b * 0.05 : 0));
        el.style.transform = `perspective(600px) scale(${sc.toFixed(3)}) rotateX(${(d * -8).toFixed(1)}deg)`;
      } else if (m === "drift") {
        el.style.transform = `translateX(${(d * 18 + Math.sin(t + i) * 6).toFixed(1)}px) scale(${d === 0 ? 1.05 : 0.93})`;
      } else if (m === "ribbon" || m === "mobius") {
        const sk = m === "mobius" ? Math.sin(t + d) * 14 : d === 0 ? -4 : -10;
        el.style.transform = `skewX(${sk.toFixed(1)}deg) translateX(${(d * -12).toFixed(1)}px) scale(${d === 0 ? 1.07 : 0.92})`;
      } else if (m === "cylinder" || m === "globe" || m === "cube") {
        const rx = d * (m === "cube" ? -32 : -20);
        const tz = d === 0 ? 40 + b * 22 : -ad * 48;
        el.style.transform = `perspective(900px) translateZ(${tz.toFixed(0)}px) rotateX(${rx}deg) scale(${Math.max(0.75, 1.06 - ad * 0.09).toFixed(3)})`;
      } else if (m === "helix" || m === "dna" || m === "orbit" || m === "atom") {
        const xo = Math.sin(t * 1.4 + i * 0.9) * (m === "dna" ? 36 : 26);
        const rz = m === "orbit" || m === "atom" ? Math.sin(t + i) * 4 : 0;
        el.style.transform = `perspective(700px) translateX(${xo.toFixed(1)}px) rotateZ(${rz.toFixed(1)}deg) scale(${d === 0 ? 1.07 + b * 0.04 : 0.9})`;
      } else if (m === "tunnel") {
        const tz = d === 0 ? 30 : d < 0 ? 140 : -ad * 110;
        el.style.transform = `perspective(600px) translateZ(${tz}px) scale(${d === 0 ? 1.08 : 0.88})`;
      } else if (m === "shatter" || m === "fireworks" || m === "swarm" || m === "blackhole" || m === "knot") {
        const jx = d === 0 ? 0 : Math.sin(i * 4.7 + t * 2) * (m === "blackhole" ? 8 : 16);
        const rot = d === 0 ? 0 : (i % 2 === 0 ? 1 : -1) * Math.min(12, ad * 4);
        el.style.transform = `translate(${jx.toFixed(1)}px, 0) rotate(${rot}deg) scale(${d === 0 ? 1.08 + b * 0.06 : Math.max(0.68, 0.92 - ad * 0.08).toFixed(3)})`;
      } else if (el.style.transform) {
        el.style.transform = "";
      }
    }

    // Word-by-word illumination sweeps
    for (let i = Math.max(0, bestIdx); i <= Math.min(count - 1, bestIdx + 1); i++) {
      const line = this.lineNodes[i];
      if (i !== bestIdx && (line.startMs == null || line.startMs > nowMs + 60)) continue;
      for (const w of this.wordNodesByLine[i]) {
        if (nowMs <= w.startMs) { w.el.style.setProperty("--wp", "0%"); w.el.classList.remove("is-current"); }
        else if (nowMs >= w.endMs) { w.el.style.setProperty("--wp", "100%"); w.el.classList.remove("is-current"); }
        else {
          const pct = Math.max(0, Math.min(100, ((nowMs - w.startMs) / Math.max(40, w.endMs - w.startMs)) * 100));
          w.el.style.setProperty("--wp", `${pct.toFixed(1)}%`);
          w.el.classList.add("is-current");
        }
      }
    }
  }

  scrollToActive(instant) {
    if (this.activeIdx < 0 || !this.lineNodes[this.activeIdx]) return;
    const node = this.lineNodes[this.activeIdx].el;
    const targetTop = node.offsetTop - this.scroller.clientHeight * 0.36 + node.offsetHeight * 0.5;
    this.scroller.scrollTo({ top: Math.max(0, targetTop), behavior: instant ? "auto" : "smooth" });
  }
}
