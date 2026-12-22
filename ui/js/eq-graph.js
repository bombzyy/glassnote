// Interactive draggable 10-point SVG bezier frequency curve Equalizer.
// Drag any point vertically (or use Up/Down arrow keys when focused) to sculpt audio in real time.

import { EQ_BANDS } from "./catalogs.js";

const SVG_W = 600;
const SVG_H = 210;
const PAD_X = 34;
const PAD_Y = 26;
const USABLE_W = SVG_W - PAD_X * 2;
const USABLE_H = SVG_H - PAD_Y * 2;

export class EqCurveGraph {
  constructor(svgEl, onChange) {
    this.svg = svgEl;
    this.onChange = onChange;
    this.gains = new Array(10).fill(0);
    this.draggingIdx = -1;
    this.build();
    this.bindDrag();
  }

  bandX(i) {
    return PAD_X + (i / (EQ_BANDS.length - 1)) * USABLE_W;
  }

  gainY(db) {
    const clamped = Math.max(-12, Math.min(12, Number(db) || 0));
    return PAD_Y + ((12 - clamped) / 24) * USABLE_H;
  }

  yToGain(y) {
    const norm = (y - PAD_Y) / USABLE_H;
    const db = 12 - norm * 24;
    return Math.round(Math.max(-12, Math.min(12, db)) * 2) / 2;
  }

  build() {
    const NS = "http://www.w3.org/2000/svg";
    this.svg.innerHTML = "";

    const defs = document.createElementNS(NS, "defs");
    defs.innerHTML = `
      <linearGradient id="eqFill" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="var(--a)" stop-opacity="0.42"/>
        <stop offset="100%" stop-color="var(--a)" stop-opacity="0.02"/>
      </linearGradient>`;
    this.svg.appendChild(defs);

    // Subtle horizontal dB grid lines
    [-12, -6, 0, 6, 12].forEach((db) => {
      const y = this.gainY(db);
      const ln = document.createElementNS(NS, "line");
      ln.setAttribute("x1", PAD_X);
      ln.setAttribute("x2", SVG_W - PAD_X);
      ln.setAttribute("y1", y);
      ln.setAttribute("y2", y);
      ln.setAttribute("stroke", db === 0 ? "rgba(255,255,255,0.22)" : "rgba(255,255,255,0.08)");
      ln.setAttribute("stroke-dasharray", db === 0 ? "" : "3 5");
      this.svg.appendChild(ln);
    });

    this.fillPath = document.createElementNS(NS, "path");
    this.fillPath.setAttribute("fill", "url(#eqFill)");
    this.svg.appendChild(this.fillPath);

    this.strokePath = document.createElementNS(NS, "path");
    this.strokePath.setAttribute("fill", "none");
    this.strokePath.setAttribute("stroke", "var(--a)");
    this.strokePath.setAttribute("stroke-width", "3");
    this.strokePath.setAttribute("stroke-linecap", "round");
    this.svg.appendChild(this.strokePath);

    this.dots = EQ_BANDS.map((freq, i) => {
      const x = this.bandX(i);
      const label = document.createElementNS(NS, "text");
      label.setAttribute("x", x);
      label.setAttribute("y", SVG_H - 6);
      label.setAttribute("text-anchor", "middle");
      label.setAttribute("fill", "rgba(255,255,255,0.45)");
      label.setAttribute("font-size", "10");
      label.textContent = freq >= 1000 ? `${freq / 1000}k` : String(freq);
      this.svg.appendChild(label);

      const dot = document.createElementNS(NS, "circle");
      dot.setAttribute("cx", x);
      dot.setAttribute("cy", this.gainY(0));
      dot.setAttribute("r", "7");
      dot.setAttribute("tabindex", "0");
      dot.setAttribute("role", "slider");
      dot.setAttribute("aria-label", `${freq} Hz gain`);
      dot.setAttribute("aria-valuemin", "-12");
      dot.setAttribute("aria-valuemax", "12");
      dot.setAttribute("fill", "var(--ink)");
      dot.setAttribute("stroke", "var(--a)");
      dot.setAttribute("stroke-width", "2.5");
      dot.style.cursor = "ns-resize";
      dot.dataset.idx = String(i);

      dot.addEventListener("keydown", (e) => {
        if (e.key === "ArrowUp" || e.key === "ArrowDown") {
          e.preventDefault();
          const delta = e.key === "ArrowUp" ? 0.5 : -0.5;
          this.gains[i] = Math.max(-12, Math.min(12, this.gains[i] + delta));
          this.render();
          this.onChange([...this.gains]);
        }
      });

      this.svg.appendChild(dot);
      return dot;
    });

    this.render();
  }

  setGains(gains) {
    if (!Array.isArray(gains)) return;
    for (let i = 0; i < 10; i++) {
      this.gains[i] = Math.max(-12, Math.min(12, Number(gains[i]) || 0));
    }
    this.render();
  }

  render() {
    const pts = this.gains.map((g, i) => [this.bandX(i), this.gainY(g)]);
    let d = `M ${pts[0][0]} ${pts[0][1]}`;
    for (let i = 0; i < pts.length - 1; i++) {
      const [x1, y1] = pts[i];
      const [x2, y2] = pts[i + 1];
      const cx = (x1 + x2) / 2;
      d += ` C ${cx} ${y1}, ${cx} ${y2}, ${x2} ${y2}`;
    }
    this.strokePath.setAttribute("d", d);
    const baseline = this.gainY(0);
    this.fillPath.setAttribute("d", `${d} L ${pts[pts.length - 1][0]} ${baseline} L ${pts[0][0]} ${baseline} Z`);

    this.dots.forEach((dot, i) => {
      dot.setAttribute("cy", pts[i][1]);
      dot.setAttribute("aria-valuenow", String(this.gains[i]));
    });
  }

  bindDrag() {
    const updateFromEvent = (e) => {
      if (this.draggingIdx < 0) return;
      const rect = this.svg.getBoundingClientRect();
      const y = ((e.clientY - rect.top) / rect.height) * SVG_H;
      this.gains[this.draggingIdx] = this.yToGain(y);
      this.render();
      this.onChange([...this.gains]);
    };

    this.svg.addEventListener("pointerdown", (e) => {
      const idx = e.target?.dataset?.idx;
      if (idx == null) return;
      this.draggingIdx = Number(idx);
      this.svg.setPointerCapture(e.pointerId);
      updateFromEvent(e);
    });
    this.svg.addEventListener("pointermove", updateFromEvent);
    this.svg.addEventListener("pointerup", () => (this.draggingIdx = -1));
    this.svg.addEventListener("pointercancel", () => (this.draggingIdx = -1));
  }
}
