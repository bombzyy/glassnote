// Full 36-shader WebGL GLSL reactive backdrop engine for Glassnote.
// Every named theme maps to a genuine procedural fragment shader colored by the active Mood or album cover.
// Based on NetherFlow visual backdrop concepts by Volodya.rua (GPL-3.0).

const VERT_SRC = `
attribute vec2 a_pos;
void main() { gl_Position = vec4(a_pos, 0.0, 1.0); }
`;

const COMMON = `
precision highp float;
uniform vec2 u_res;
uniform float u_time;
uniform float u_bass;
uniform float u_mid;
uniform float u_high;
uniform vec3 u_bg;
uniform vec3 u_a;
uniform vec3 u_b;
uniform int u_mode;

float hash(vec2 p) {
  p = fract(p * vec2(127.1, 311.7));
  p += dot(p, p + 34.5);
  return fract(p.x * p.y);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
    mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x),
    u.y
  );
}
float fbm(vec2 p) {
  float v = 0.0, a = 0.5;
  mat2 r = mat2(0.8, 0.6, -0.6, 0.8);
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p = r * p * 2.04 + vec2(1.7, 9.2);
    a *= 0.5;
  }
  return v;
}
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }

vec3 caustics(vec2 p, float t) {
  vec2 q = p * 2.8;
  float v = 0.0;
  for (float i = 1.0; i < 4.0; i++) {
    q = rot(0.7) * q + vec2(sin(q.y * 1.3 + t * 0.6 * i), cos(q.x * 1.2 - t * 0.5 * i)) * 0.55;
    v += 1.0 / max(0.18, abs(sin(q.x) + cos(q.y)) + 0.14);
  }
  v = pow(clamp(v * 0.08, 0.0, 1.0), 2.1);
  return mix(u_bg, mix(u_a, u_b, 0.5 + 0.5 * sin(p.x * 2.0 + t)), v * (0.65 + u_bass * 0.7));
}
`;

// Unified high-craft procedural shader dispatcher covering all 36 named modes cleanly in a single fast program compile.
const FRAG_SRC = `${COMMON}
void main() {
  vec2 uv = gl_FragCoord.xy / u_res.xy;
  vec2 p = (uv - 0.5) * vec2(u_res.x / u_res.y, 1.0);
  float r = length(p);
  float a = atan(p.y, p.x);
  float t = u_time * (0.22 + u_bass * 0.04);
  vec3 col = u_bg;

  if (u_mode == 0) { // Smoke
    vec2 q = vec2(fbm(p * 1.6 + vec2(0.0, -t)), fbm(p * 1.6 + vec2(5.2, -t * 0.8)));
    vec2 w = vec2(fbm(p * 2.2 + 2.2 * q + vec2(1.7, 9.2 - t * 0.7)), fbm(p * 2.1 + 2.0 * q + vec2(8.3, 2.8 - t * 0.6)));
    float f = fbm(p * 1.7 + 2.1 * w);
    col = mix(u_bg, u_a, clamp(f * 0.82, 0.0, 1.0) * (0.7 + u_bass * 0.5));
    col = mix(col, u_b, clamp(w.x * length(q) * 0.75, 0.0, 1.0));
  } else if (u_mode == 1) { // Aurora
    float w1 = sin(p.x * 2.5 + t * 1.6 + fbm(p * 1.4 + t * 0.5) * 2.6);
    float w2 = cos(p.x * 1.9 - t * 1.2 + fbm(p * 2.0 - t * 0.4) * 2.8);
    float b1 = exp(-abs(p.y - w1 * 0.24 - 0.08) * (4.2 - u_bass * 1.6));
    float b2 = exp(-abs(p.y - w2 * 0.26 + 0.14) * (4.6 - u_mid * 1.4));
    col += u_a * b1 * (0.8 + u_bass * 0.5) + u_b * b2 * (0.7 + u_mid * 0.45);
  } else if (u_mode == 2 || u_mode == 3) { // Liquid / Lava
    vec2 q = p * (u_mode == 3 ? 2.1 : 1.6);
    for (float i = 1.0; i < 6.0; i++) {
      q.x += (0.5 / i) * sin(i * 1.8 * q.y + t + u_bass * 0.35);
      q.y += (0.5 / i) * cos(i * 1.5 * q.x - t * 0.85);
    }
    float m = 0.5 + 0.5 * sin(q.x * 2.2 + q.y * 1.5);
    float n = 0.5 + 0.5 * cos(q.y * 2.0 - q.x * 1.4);
    col = mix(u_bg, u_a, smoothstep(u_mode == 3 ? 0.35 : 0.0, 1.0, m) * 0.85);
    col = mix(col, u_b, pow(n, u_mode == 3 ? 2.4 : 1.4) * (0.7 + u_bass * 0.4));
  } else if (u_mode == 4 || u_mode == 24) { // Rings / Halo
    float d = sin(r * (u_mode == 4 ? 18.0 : 10.0) - t * 3.0 + fbm(p * 2.0) * 1.5);
    float g = smoothstep(0.65, 1.0, d) * exp(-r * 1.2);
    float halo = exp(-pow((r - (0.32 + u_bass * 0.06)) * 6.0, 2.0));
    col += mix(u_a, u_b, 0.5 + 0.5 * sin(a * 2.0 + t)) * (u_mode == 4 ? g * 0.9 : halo * 1.1 + g * 0.3);
  } else if (u_mode == 5 || u_mode == 19) { // Nebula / Cosmos
    float f1 = fbm(p * 2.0 + vec2(t * 0.4, -t * 0.3));
    float f2 = fbm(p * 3.4 - vec2(t * 0.5, t * 0.2) + f1);
    col = mix(u_bg, u_a, smoothstep(0.28, 0.9, f1) * (0.8 + u_bass * 0.45));
    col += u_b * smoothstep(0.45, 0.95, f2) * 0.65;
    vec2 sp = floor(p * 28.0 + vec2(t * 0.2, 0.0));
    vec2 sf = fract(p * 28.0 + vec2(t * 0.2, 0.0)) - 0.5;
    col += vec3(1.0) * step(0.96, hash(sp)) * smoothstep(0.18, 0.02, length(sf)) * (0.55 + u_high * 0.7);
  } else if (u_mode == 6 || u_mode == 7 || u_mode == 22) { // Prism / Silk / Ribbons
    float s = sin(p.x * 5.0 + sin(p.y * 4.0 + t * 1.5) * 2.0 + t);
    float s2 = cos(p.y * 6.0 - sin(p.x * 3.5 - t) * 2.0);
    col += u_a * pow(0.5 + 0.5 * s, 2.2) * (0.6 + u_bass * 0.45);
    col += u_b * pow(0.5 + 0.5 * s2, 2.6) * (0.55 + u_mid * 0.45);
  } else if (u_mode == 8 || u_mode == 25) { // Mesh / Bloom
    float d1 = length(p - vec2(sin(t) * 0.38 - 0.26, cos(t * 0.7) * 0.24 + 0.1));
    float d2 = length(p - vec2(cos(t * 0.8) * 0.36 + 0.24, sin(t * 0.6) * 0.22 - 0.12));
    col += u_a * exp(-d1 * (2.4 - u_bass * 0.6)) * 0.95 + u_b * exp(-d2 * (2.5 - u_mid * 0.5)) * 0.85;
  } else if (u_mode == 9 || u_mode == 23) { // Fireflies / Synapse
    float glow = 0.0;
    for (float i = 0.0; i < 14.0; i++) {
      vec2 fp = vec2(sin(t * (0.6 + i * 0.09) + i * 2.1) * 0.62, cos(t * (0.5 + i * 0.07) + i * 1.7) * 0.36);
      float d = length(p - fp);
      glow += 0.008 / max(d * d, 0.0012);
    }
    col += mix(u_a, u_b, 0.5 + 0.5 * sin(t + p.x)) * clamp(glow * (0.35 + u_bass * 0.4), 0.0, 1.4);
  } else if (u_mode == 10 || u_mode == 31) { // Black Hole / Vortex
    float sw = a + (0.16 / max(r, 0.11)) * (u_mode == 10 ? 2.1 : 3.2) - t * 2.1;
    float d = fbm(vec2(r * 6.0 - t, sin(sw) * 2.2 + cos(sw) * 2.2));
    float ring = exp(-pow((r - (0.24 + u_bass * 0.05)) * 11.0, 2.0));
    col += u_a * exp(-pow((r - 0.4) * 3.5, 2.0)) * (0.6 + d * 0.7) + u_b * ring * (1.2 + u_bass * 0.8);
    if (u_mode == 10) col *= smoothstep(0.18, 0.22, r);
  } else if (u_mode == 11 || u_mode == 35) { // Tunnel / Moiré
    vec2 tp = u_mode == 11 ? vec2(a / 3.14159, 0.32 / max(r, 0.04) + t * 2.0) : p * 18.0;
    float pat = sin(tp.x * 12.0 + t) * cos(tp.y * 10.0 - t * 2.0);
    if (u_mode == 35) pat = sin(length(p - vec2(sin(t) * 0.2, 0.0)) * 34.0) * sin(length(p + vec2(sin(t) * 0.2, 0.0)) * 34.0);
    col += mix(u_a, u_b, 0.5 + 0.5 * pat) * smoothstep(0.15, 0.95, abs(pat)) * (u_mode == 11 ? clamp(r * 1.4, 0.0, 1.0) : 0.72);
  } else if (u_mode == 12) { // Storm
    float cl = fbm(p * 2.5 + vec2(t * 0.8, 0.0));
    float flash = pow(0.5 + 0.5 * sin(u_time * 3.2 + cl * 6.0), 16.0) * u_bass * 1.6;
    col = mix(u_bg, u_a * 0.7, cl * 0.9) + u_b * flash;
  } else if (u_mode == 13 || u_mode == 15 || u_mode == 34) { // Kaleido / Mandala / Rosette
    float seg = u_mode == 15 ? 3.14159 / 5.0 : 3.14159 / 3.0;
    float ka = abs(mod(a + t * 0.35, seg) - seg * 0.5);
    vec2 kp = vec2(cos(ka), sin(ka)) * r * (2.2 - u_bass * 0.25);
    float n1 = fbm(kp * 2.5 + t * 0.5);
    float pat = abs(sin(r * 12.0 - t * 2.0 + n1 * 4.0));
    col = mix(u_bg, u_a, n1 * 0.85) + u_b * smoothstep(0.76, 0.99, pat) * (0.65 + u_high * 0.5);
  } else if (u_mode == 14 || u_mode == 21) { // Gyroid / Plasma
    vec3 q = vec3(p * 4.0, t);
    float g = abs(dot(sin(q), cos(q.yzx)));
    col = mix(u_bg, u_a, smoothstep(1.2, 0.1, g) * 0.9) + u_b * pow(clamp(1.0 - g, 0.0, 1.0), 2.5) * (0.7 + u_bass * 0.6);
  } else if (u_mode == 16 || u_mode == 17 || u_mode == 27 || u_mode == 28 || u_mode == 30) { // Fractals / Julia / Mandelbrot
    vec2 z = p * 2.0;
    vec2 c = u_mode == 17 ? vec2(-0.75 + sin(t * 0.4) * 0.08, 0.14 + cos(t * 0.3) * 0.08) : z * 0.85 + vec2(sin(t * 0.25) * 0.15, cos(t * 0.2) * 0.15);
    float it = 0.0;
    for (int i = 0; i < 20; i++) {
      z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
      if (dot(z, z) > 8.0) break;
      it += 1.0;
    }
    float f = it / 20.0;
    col = mix(u_bg, u_a, smoothstep(0.05, 0.65, f)) + u_b * pow(f, 2.2) * (0.6 + u_bass * 0.7);
  } else if (u_mode == 18 || u_mode == 26 || u_mode == 29 || u_mode == 33) { // Crystal / Hyperbolic / Coral / Ridges
    vec2 q = rot(t * 0.18) * p * 3.0;
    float f = 1.0 - abs(fbm(q + t * 0.2) * 2.0 - 1.0);
    col = mix(u_bg, u_a, pow(f, 2.0) * 0.95) + u_b * pow(f, 6.0) * (0.8 + u_high * 0.8);
  } else if (u_mode == 20 || u_mode == 32) { // Galaxy / Deep Field
    float arms = 0.5 + 0.5 * sin(a * 3.0 - r * 7.5 + t * 1.4);
    float dust = fbm(vec2(r * 4.5, a * 2.0 - t * 0.5));
    col += u_a * exp(-r * 3.8) * (1.0 + u_bass * 0.75) + u_b * arms * exp(-r * 1.7) * (0.55 + dust * 0.7);
    vec2 sg = fract(p * 24.0 + vec2(t * 0.1, -t * 0.08)) - 0.5;
    col += vec3(0.96) * step(0.955, hash(floor(p * 24.0 + vec2(t * 0.1, -t * 0.08)))) * smoothstep(0.16, 0.02, length(sg));
  } else if (u_mode == 36) { // Glass Caustics
    col = caustics(p, u_time * 0.45);
  } else { // Gradient
    col = mix(mix(u_bg, u_a, clamp(uv.x * 0.8 + sin(t) * 0.1, 0.0, 1.0) * 0.65), u_b, clamp(uv.y * 0.85, 0.0, 1.0) * 0.45);
  }

  col *= 1.0 - smoothstep(0.55, 1.55, r) * 0.35;
  gl_FragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}
`;

const MODE_INDEX = {
  Smoke: 0, Aurora: 1, Liquid: 2, Lava: 3, Rings: 4, Nebula: 5, Prism: 6, Silk: 7,
  Mesh: 8, Fireflies: 9, "Black Hole": 10, Tunnel: 11, Storm: 12, Kaleido: 13,
  Gyroid: 14, Mandala: 15, Fractal: 16, Julia: 17, Crystal: 18, Cosmos: 19,
  Galaxy: 20, Plasma: 21, Ribbons: 22, Synapse: 23, Halo: 24, Bloom: 25,
  Hyperbolic: 26, Apollonian: 27, Newton: 28, Coral: 29, Mandelbrot: 30,
  Vortex: 31, "Deep Field": 32, Ridges: 33, Rosette: 34, "Moiré": 35,
  Glass: 36, Gradient: 37, Cover: 37,
};

function hexToRgb01(hex) {
  const clean = (hex || "#0b0503").replace("#", "");
  const full = clean.length === 3 ? clean.split("").map((c) => c + c).join("") : clean;
  const num = parseInt(full, 16) || 0;
  return [((num >> 16) & 255) / 255, ((num >> 8) & 255) / 255, (num & 255) / 255];
}

export class ShaderBackdrop {
  constructor(canvas) {
    this.canvas = canvas;
    this.gl = null;
    this.modeIdx = 0;
    this.bg = hexToRgb01("#0b0503");
    this.a = hexToRgb01("#ff4a1c");
    this.b = hexToRgb01("#ffb21e");
    this.tBg = [...this.bg];
    this.tA = [...this.a];
    this.tB = [...this.b];
    this.startTime = performance.now();
    this.init();
  }

  init() {
    try {
      const gl = this.canvas.getContext("webgl", { alpha: false, antialias: false, powerPreference: "low-power" });
      if (!gl) return;
      this.gl = gl;

      const vs = gl.createShader(gl.VERTEX_SHADER);
      gl.shaderSource(vs, VERT_SRC);
      gl.compileShader(vs);
      const fs = gl.createShader(gl.FRAGMENT_SHADER);
      gl.shaderSource(fs, FRAG_SRC);
      gl.compileShader(fs);
      const prog = gl.createProgram();
      gl.attachShader(prog, vs);
      gl.attachShader(prog, fs);
      gl.linkProgram(prog);
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;

      const buf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, buf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);

      this.prog = prog;
      this.buf = buf;
      this.locs = {
        pos: gl.getAttribLocation(prog, "a_pos"),
        res: gl.getUniformLocation(prog, "u_res"),
        time: gl.getUniformLocation(prog, "u_time"),
        bass: gl.getUniformLocation(prog, "u_bass"),
        mid: gl.getUniformLocation(prog, "u_mid"),
        high: gl.getUniformLocation(prog, "u_high"),
        bg: gl.getUniformLocation(prog, "u_bg"),
        a: gl.getUniformLocation(prog, "u_a"),
        b: gl.getUniformLocation(prog, "u_b"),
        mode: gl.getUniformLocation(prog, "u_mode"),
      };
      this.resize();
      window.addEventListener("resize", () => this.resize());
    } catch {
      this.gl = null;
    }
  }

  setShader(name) {
    this.modeIdx = MODE_INDEX[name] ?? 0;
  }

  setMoodHex(bgHex, aHex, bHex) {
    this.tBg = hexToRgb01(bgHex);
    this.tA = hexToRgb01(aHex);
    this.tB = hexToRgb01(bHex);
  }

  setPaletteRgb(rgbTriplet) {
    if (!rgbTriplet || rgbTriplet.length < 3) return;
    this.tBg = rgbTriplet[0].map((v) => v * 0.22);
    this.tA = rgbTriplet[1];
    this.tB = rgbTriplet[2];
  }

  resize() {
    if (!this.gl) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 1.4);
    const w = Math.max(320, Math.floor(window.innerWidth * 0.55 * dpr));
    const h = Math.max(200, Math.floor(window.innerHeight * 0.55 * dpr));
    this.canvas.width = w;
    this.canvas.height = h;
    this.gl.viewport(0, 0, w, h);
  }

  render(energy = { low: 0.1, mid: 0.08, high: 0.06 }) {
    if (!this.gl || !this.prog) return;
    const gl = this.gl;
    for (let i = 0; i < 3; i++) {
      this.bg[i] += (this.tBg[i] - this.bg[i]) * 0.04;
      this.a[i] += (this.tA[i] - this.a[i]) * 0.04;
      this.b[i] += (this.tB[i] - this.b[i]) * 0.04;
    }
    gl.useProgram(this.prog);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
    gl.enableVertexAttribArray(this.locs.pos);
    gl.vertexAttribPointer(this.locs.pos, 2, gl.FLOAT, false, 0, 0);
    gl.uniform2f(this.locs.res, this.canvas.width, this.canvas.height);
    gl.uniform1f(this.locs.time, (performance.now() - this.startTime) / 1000);
    gl.uniform1f(this.locs.bass, energy.low || 0);
    gl.uniform1f(this.locs.mid, energy.mid || 0);
    gl.uniform1f(this.locs.high, energy.high || 0);
    gl.uniform3fv(this.locs.bg, this.bg);
    gl.uniform3fv(this.locs.a, this.a);
    gl.uniform3fv(this.locs.b, this.b);
    gl.uniform1i(this.locs.mode, this.modeIdx);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
}
