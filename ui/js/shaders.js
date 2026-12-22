// Full 36-shader WebGL GLSL reactive backdrop engine for Glassnote v2.0.
// Every named shader implements distinct procedural geometry/optics colored by the active Mood or album artwork.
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
uniform float u_kick;
uniform vec3 u_bg;
uniform vec3 u_a;
uniform vec3 u_b;
uniform int u_mode;

float hash(vec2 p) {
  p = fract(p * vec2(127.1, 311.7));
  p += dot(p, p + 34.5);
  return fract(p.x * p.y);
}
vec2 hash2(vec2 p) {
  return vec2(hash(p), hash(p + vec2(41.7, 28.3)));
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
float voronoi(vec2 p) {
  vec2 n = floor(p), f = fract(p);
  float md = 8.0;
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 g = vec2(float(i), float(j));
      vec2 o = hash2(n + g);
      o = 0.5 + 0.42 * sin(u_time * 0.45 + 6.2831 * o);
      vec2 r = g + o - f;
      md = min(md, dot(r, r));
    }
  }
  return sqrt(md);
}
mat2 rot(float a) { float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }

float gyroidMap(vec3 p) {
  return abs(dot(sin(p), cos(p.yzx))) - 0.14 - u_bass * 0.08;
}

vec3 glassCaustics(vec2 p, float t) {
  vec2 q = p * 2.9;
  float v = 0.0;
  float ripple = sin(length(p) * 14.0 - t * 3.0) * exp(-length(p) * 1.4) * (0.12 + u_kick * 0.25);
  q += normalize(p + 0.0001) * ripple;
  for (float i = 1.0; i < 5.0; i++) {
    q = rot(0.68) * q + vec2(sin(q.y * 1.35 + t * 0.52 * i), cos(q.x * 1.25 - t * 0.46 * i)) * 0.5;
    v += 1.0 / max(0.16, abs(sin(q.x) + cos(q.y)) + 0.11);
  }
  float c = pow(clamp(v * 0.068, 0.0, 1.0), 2.0);
  vec3 tint = mix(u_a, u_b, 0.5 + 0.5 * sin(p.x * 2.2 + p.y * 1.4 + t * 0.6));
  float sheen = smoothstep(0.5, 1.0, c) * (0.35 + u_high * 0.4);
  return mix(u_bg, tint, c * (0.72 + u_bass * 0.65)) + vec3(0.88, 0.94, 1.0) * sheen * 0.22;
}
`;

const FRAG_SRC = `${COMMON}
void main() {
  vec2 uv = gl_FragCoord.xy / u_res.xy;
  vec2 p = (uv - 0.5) * vec2(u_res.x / u_res.y, 1.0);
  float r = length(p);
  float a = atan(p.y, p.x);
  float t = u_time * (0.24 + u_bass * 0.045);
  vec3 col = u_bg;

  if (u_mode == 0) { // Smoke (domain-warped silk plumes)
    vec2 q = vec2(fbm(p * 1.65 + vec2(0.0, -t)), fbm(p * 1.65 + vec2(5.2, -t * 0.85)));
    vec2 w = vec2(fbm(p * 2.25 + 2.3 * q + vec2(1.7, 9.2 - t * 0.65)), fbm(p * 2.15 + 2.1 * q + vec2(8.3, 2.8 - t * 0.58)));
    float f = fbm(p * 1.7 + 2.2 * w);
    col = mix(u_bg, u_a, clamp(f * 0.88, 0.0, 1.0) * (0.68 + u_bass * 0.55));
    col = mix(col, u_b, clamp(w.x * length(q) * 0.78, 0.0, 1.0));
  } else if (u_mode == 1) { // Aurora (curtained vertical shafts)
    float w1 = sin(p.x * 2.6 + t * 1.4 + fbm(p * 1.5 + t * 0.45) * 2.7);
    float w2 = cos(p.x * 2.0 - t * 1.15 + fbm(p * 2.1 - t * 0.35) * 2.9);
    float rays = 0.65 + 0.35 * sin(p.x * 42.0 + t * 4.0 + w1 * 6.0);
    float b1 = exp(-abs(p.y - w1 * 0.22 - 0.1) * (4.1 - u_bass * 1.5)) * rays;
    float b2 = exp(-abs(p.y - w2 * 0.25 + 0.12) * (4.6 - u_mid * 1.3));
    col += u_a * b1 * (0.85 + u_bass * 0.55) + u_b * b2 * (0.72 + u_mid * 0.45);
  } else if (u_mode == 2) { // Liquid (specular satin waves)
    vec2 q = p * 1.65;
    for (float i = 1.0; i < 6.0; i++) {
      q.x += (0.5 / i) * sin(i * 1.85 * q.y + t + u_bass * 0.35);
      q.y += (0.5 / i) * cos(i * 1.55 * q.x - t * 0.85);
    }
    float m = 0.5 + 0.5 * sin(q.x * 2.4 + q.y * 1.6);
    float hi = pow(clamp(0.5 + 0.5 * cos(q.x * 4.2 - q.y * 3.1), 0.0, 1.0), 6.0);
    col = mix(u_bg, u_a, smoothstep(0.05, 0.95, m) * 0.88);
    col = mix(col, u_b, pow(0.5 + 0.5 * cos(q.y * 2.0), 1.6) * 0.55) + vec3(1.0) * hi * (0.12 + u_high * 0.18);
  } else if (u_mode == 3) { // Lava (glowing viscous fissures)
    vec2 q = p * 2.15;
    for (float i = 1.0; i < 5.0; i++) {
      q += vec2(sin(q.y * 1.6 + t * 0.8), cos(q.x * 1.4 - t * 0.7)) * (0.48 / i);
    }
    float n = fbm(q + t * 0.3);
    float cracks = smoothstep(0.56, 0.25, abs(n - 0.5) * 2.4);
    col = mix(u_bg, u_a, smoothstep(0.25, 0.85, n) * 0.85) + u_b * pow(cracks, 2.2) * (0.9 + u_bass * 0.9);
  } else if (u_mode == 4) { // Rings (concentric sound ripples)
    float d = sin(r * 22.0 - t * 4.2 + fbm(p * 2.2) * 1.4);
    float g = smoothstep(0.62, 1.0, d) * exp(-r * 1.05);
    float pulse = exp(-pow((r - fract(t * 0.6) * 0.95) * 12.0, 2.0));
    col += mix(u_a, u_b, 0.5 + 0.5 * sin(a * 2.0 + t)) * (g * 0.85 + pulse * u_kick * 0.9);
  } else if (u_mode == 5) { // Nebula (volumetric gas + stars)
    float f1 = fbm(p * 2.0 + vec2(t * 0.35, -t * 0.25));
    float f2 = fbm(p * 3.6 - vec2(t * 0.45, t * 0.22) + f1 * 1.4);
    col = mix(u_bg, u_a, smoothstep(0.28, 0.88, f1) * (0.85 + u_bass * 0.45));
    col += u_b * smoothstep(0.46, 0.94, f2) * 0.72;
    vec2 sp = floor(p * 30.0 + vec2(t * 0.15, 0.0));
    vec2 sf = fract(p * 30.0 + vec2(t * 0.15, 0.0)) - 0.5;
    col += vec3(0.98) * step(0.962, hash(sp)) * smoothstep(0.16, 0.01, length(sf)) * (0.6 + u_high * 0.8);
  } else if (u_mode == 6) { // Prism (chromatic refracted beams)
    vec3 beam = vec3(0.0);
    for (int i = 0; i < 3; i++) {
      float off = float(i - 1) * (0.045 + u_bass * 0.03);
      float s = pow(0.5 + 0.5 * sin((p.x + off) * 5.2 + sin(p.y * 3.6 + t * 1.4) * 2.0), 4.0);
      beam[i] = s;
    }
    col = mix(u_bg, mix(u_a, u_b, uv.x), 0.35) + beam * mix(u_a, u_b, uv.y) * (0.85 + u_mid * 0.5);
  } else if (u_mode == 7) { // Silk (luminous flowing cloth folds)
    float s = sin(p.x * 4.5 + p.y * 2.2 + sin(p.y * 4.0 + t) * 1.8);
    float sheen = pow(0.5 + 0.5 * sin(s * 3.0 + t), 5.0);
    col = mix(u_bg, u_a, (0.5 + 0.5 * s) * 0.72) + u_b * sheen * (0.75 + u_mid * 0.45);
  } else if (u_mode == 8) { // Mesh (breathing organic gradient blobs)
    vec2 c1 = vec2(sin(t * 0.9) * 0.42 - 0.24, cos(t * 0.7) * 0.24 + 0.12);
    vec2 c2 = vec2(cos(t * 0.75) * 0.38 + 0.26, sin(t * 0.65) * 0.22 - 0.12);
    vec2 c3 = vec2(sin(t * 0.5 + 2.0) * 0.28, cos(t * 0.8 + 1.0) * 0.26);
    col += u_a * exp(-length(p - c1) * (2.2 - u_bass * 0.55)) * 0.95;
    col += u_b * exp(-length(p - c2) * (2.3 - u_mid * 0.45)) * 0.88;
    col += mix(u_a, u_b, 0.5) * exp(-length(p - c3) * 3.0) * 0.42;
  } else if (u_mode == 9) { // Fireflies (swarming soft bokeh lights)
    float g = 0.0;
    for (float i = 0.0; i < 16.0; i++) {
      vec2 fp = vec2(sin(t * (0.55 + i * 0.07) + i * 2.13) * 0.68, cos(t * (0.48 + i * 0.06) + i * 1.71) * 0.38);
      float d = length(p - fp);
      g += 0.0065 / max(d * d, 0.0009);
    }
    col += mix(u_a, u_b, 0.5 + 0.5 * sin(t + p.x * 2.0)) * clamp(g * (0.34 + u_bass * 0.45), 0.0, 1.5);
  } else if (u_mode == 10) { // Black Hole (lensed accretion disk + shadow)
    vec2 lp = p * (1.0 - 0.05 / max(r, 0.12));
    float disk = exp(-pow(abs(lp.y) * 9.0 + abs(r - 0.34) * 1.8, 1.7));
    float swirl = fbm(vec2(r * 7.0 - t * 1.2, a * 2.0 + 1.8 / max(r, 0.14) - t * 2.4));
    float photon = exp(-pow((r - (0.21 + u_bass * 0.025)) * 22.0, 2.0));
    col += u_a * disk * (0.55 + swirl * 0.9) + u_b * photon * (1.35 + u_kick * 0.7);
    col *= smoothstep(0.175, 0.205, r);
  } else if (u_mode == 11) { // Tunnel (warped hyperspace rings)
    vec2 tp = vec2(a / 3.14159, 0.34 / max(r, 0.035) + t * 2.4);
    float pat = sin(tp.x * 10.0 + t * 0.8) * cos(tp.y * 9.0 - t * 2.1);
    float grid = smoothstep(0.84, 0.98, abs(sin(tp.y * 14.0))) * 0.5;
    col += mix(u_a, u_b, 0.5 + 0.5 * pat) * (smoothstep(0.2, 0.95, abs(pat)) * 0.75 + grid) * clamp(r * 1.5, 0.0, 1.0);
  } else if (u_mode == 12) { // Storm (thunderhead fbm + electric flash)
    float cl = fbm(p * 2.6 + vec2(t * 0.75, -t * 0.15));
    float bolt = exp(-abs(p.x - sin(p.y * 9.0 + u_time * 3.0) * 0.12 - sin(t * 5.0) * 0.2) * 32.0);
    float strike = pow(0.5 + 0.5 * sin(u_time * 2.7 + cl * 5.0), 18.0) * (0.4 + u_kick * 1.4);
    col = mix(u_bg, u_a * 0.65, cl * 0.95) + u_b * (bolt * strike + strike * 0.35);
  } else if (u_mode == 13) { // Kaleido (6-fold crystalline mirror)
    float seg = 3.14159 / 3.0;
    float ka = abs(mod(a + t * 0.35, seg) - seg * 0.5);
    vec2 kp = vec2(cos(ka), sin(ka)) * r * (2.3 - u_bass * 0.25);
    float n1 = fbm(kp * 2.8 + t * 0.5);
    float pat = abs(sin(r * 14.0 - t * 2.2 + n1 * 4.5));
    col = mix(u_bg, u_a, n1 * 0.85) + u_b * smoothstep(0.75, 0.98, pat) * (0.7 + u_high * 0.55);
  } else if (u_mode == 14) { // Gyroid (true 3D raymarched minimal surface!)
    vec3 ro = vec3(0.0, 0.0, u_time * 0.45);
    vec3 rd = normalize(vec3(p * 1.2, 1.0));
    rd.xy = rot(t * 0.22) * rd.xy;
    float d = 0.0, glow = 0.0;
    for (int i = 0; i < 24; i++) {
      vec3 q = ro + rd * d;
      float s = gyroidMap(q * 2.3);
      glow += 0.035 / (0.14 + s * 3.8);
      d += max(0.06, s * 0.55);
      if (d > 7.0) break;
    }
    col = mix(u_bg, u_a, clamp(glow * 0.28, 0.0, 1.0)) + u_b * pow(clamp(glow * 0.22, 0.0, 1.0), 2.2) * (0.8 + u_bass * 0.5);
  } else if (u_mode == 15) { // Mandala (10-petal lotus geometry)
    float seg = 3.14159 / 5.0;
    float ka = abs(mod(a - t * 0.2, seg) - seg * 0.5);
    float petal = abs(sin(ka * 5.0 + r * 6.0 - t * 1.5));
    float ring = smoothstep(0.08, 0.0, abs(r - 0.36 - petal * 0.14 - u_bass * 0.04));
    float inner = smoothstep(0.06, 0.0, abs(r - 0.2 + sin(ka * 10.0) * 0.04));
    col += u_a * exp(-r * 2.0) * 0.55 + u_b * (ring + inner) * (0.85 + u_high * 0.55);
  } else if (u_mode == 16) { // Fractal (warped burning-ship escape field)
    vec2 z = p * 2.1;
    vec2 c = vec2(-0.55 + sin(t * 0.3) * 0.1, -0.5 + cos(t * 0.24) * 0.08);
    float it = 0.0;
    for (int i = 0; i < 24; i++) {
      z = abs(z);
      z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
      if (dot(z, z) > 10.0) break;
      it += 1.0;
    }
    float f = it / 24.0;
    col = mix(u_bg, u_a, smoothstep(0.06, 0.65, f)) + u_b * pow(f, 2.0) * (0.7 + u_bass * 0.7);
  } else if (u_mode == 17) { // Julia (classic breathing orbital set)
    vec2 z = rot(t * 0.12) * p * 1.9;
    vec2 c = vec2(-0.76 + sin(t * 0.42) * 0.07, 0.12 + cos(t * 0.36) * 0.07);
    float it = 0.0;
    for (int i = 0; i < 28; i++) {
      z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
      if (dot(z, z) > 12.0) break;
      it += 1.0;
    }
    float sm = (it - log2(max(1.0, log2(max(dot(z, z), 1.01))))) / 28.0;
    col = mix(u_bg, u_a, smoothstep(0.05, 0.55, sm)) + u_b * sin(sm * 10.0) * sm * (0.65 + u_mid * 0.5);
  } else if (u_mode == 18) { // Crystal (voronoi faceted gem cells)
    float v1 = voronoi(rot(t * 0.08) * p * 4.5);
    float v2 = voronoi(rot(-t * 0.06) * p * 7.5 + 1.3);
    float edge = smoothstep(0.08, 0.0, abs(v1 - v2) * 0.6);
    col = mix(u_bg, u_a, pow(clamp(1.0 - v1, 0.0, 1.0), 1.6) * 0.9) + u_b * edge * (0.85 + u_high * 0.9);
  } else if (u_mode == 19) { // Cosmos (deep parallax starfield + dust)
    vec3 star = vec3(0.0);
    for (float i = 1.0; i <= 3.0; i++) {
      vec2 sp = p * (10.0 * i) + vec2(t * 0.4 * i, -t * 0.2 * i);
      vec2 id = floor(sp), f = fract(sp) - 0.5;
      float rnd = hash(id);
      float s = step(0.94, rnd) * smoothstep(0.14 / i, 0.01, length(f));
      star += mix(u_a, vec3(1.0), rnd) * s * (0.5 + 0.5 * sin(u_time * 3.0 + rnd * 20.0));
    }
    col = mix(u_bg, u_a * 0.55, fbm(p * 1.9 + t * 0.2)) + star * (0.8 + u_high * 0.8);
  } else if (u_mode == 20) { // Galaxy (3-arm logarithmic spiral)
    float arms = 0.5 + 0.5 * sin(a * 3.0 - r * 8.2 + t * 1.35);
    float dust = fbm(vec2(r * 5.0, a * 2.0 - t * 0.5));
    col += u_a * exp(-r * 3.6) * (1.1 + u_bass * 0.8) + u_b * pow(arms, 1.6) * exp(-r * 1.6) * (0.55 + dust * 0.75);
  } else if (u_mode == 21) { // Plasma (retro interference sine field)
    float v = sin(p.x * 5.0 + t * 1.8) + sin(p.y * 5.0 - t * 1.5) + sin((p.x + p.y) * 4.0 + t) + sin(r * 9.0 - t * 2.6);
    float n = 0.5 + 0.5 * sin(v * 0.85);
    col = mix(u_bg, mix(u_a, u_b, n), smoothstep(0.1, 0.9, n) * (0.75 + u_bass * 0.35));
  } else if (u_mode == 22) { // Ribbons (layered drifting silk bands)
    vec3 acc = vec3(0.0);
    for (float i = 0.0; i < 4.0; i++) {
      float y = sin(p.x * (2.2 + i * 0.45) + t * (1.1 + i * 0.2) + i * 1.7) * (0.18 + i * 0.04);
      float band = exp(-abs(p.y - y) * (10.0 - u_bass * 2.8));
      acc += mix(u_a, u_b, i / 3.0) * band * 0.48;
    }
    col = u_bg + acc;
  } else if (u_mode == 23) { // Synapse (glowing neural web nodes)
    float v = voronoi(p * 3.8 + vec2(t * 0.2, 0.0));
    float web = smoothstep(0.14, 0.015, abs(v - 0.32));
    float spark = smoothstep(0.08, 0.01, v) * (0.9 + u_high * 1.2);
    col = mix(u_bg, u_a, web * 0.85) + u_b * spark;
  } else if (u_mode == 24) { // Halo (radiant eclipse corona)
    float rad = 0.28 + u_bass * 0.055;
    float corona = exp(-pow((r - rad) * (7.5 - u_mid * 2.2), 2.0));
    float inner = exp(-r * 6.0) * 0.25;
    col += mix(u_a, u_b, 0.5 + 0.5 * cos(a + t)) * (corona * 1.15 + inner);
  } else if (u_mode == 25) { // Bloom (soft pulsing bokeh aura)
    float d1 = length(p - vec2(cos(t * 0.7) * 0.22, sin(t * 0.5) * 0.14));
    float d2 = length(p + vec2(sin(t * 0.6) * 0.25, cos(t * 0.45) * 0.16));
    col += u_a * exp(-d1 * d1 * (6.0 - u_bass * 2.2)) * 1.05 + u_b * exp(-d2 * d2 * 6.5) * 0.85;
  } else if (u_mode == 26) { // Hyperbolic (Poincaré disk circle inversions)
    vec2 q = rot(t * 0.2) * p * 1.45;
    float v = 0.0;
    for (int i = 0; i < 5; i++) {
      q = abs(q) / max(dot(q, q), 0.15) - vec2(0.85 + sin(t * 0.3) * 0.08);
      v += exp(-abs(length(q) - 0.5) * 8.0);
    }
    col = mix(u_bg, u_a, clamp(v * 0.35, 0.0, 1.0)) + u_b * pow(clamp(v * 0.26, 0.0, 1.0), 2.0) * (0.8 + u_high * 0.6);
  } else if (u_mode == 27) { // Apollonian (nested fractal circle gasket)
    vec2 q = p * 1.9;
    float s = 1.0, acc = 0.0;
    for (int i = 0; i < 6; i++) {
      q = -1.0 + 2.0 * fract(0.5 * q + 0.5);
      float k = 1.18 / max(dot(q, q), 0.08);
      q *= k; s *= k;
      acc += abs(sin(length(q) * 2.5 - t));
    }
    float glow = clamp(acc * 0.12, 0.0, 1.0);
    col = mix(u_bg, u_a, glow * 0.85) + u_b * smoothstep(0.65, 0.98, glow) * (0.7 + u_bass * 0.5);
  } else if (u_mode == 28) { // Newton (z^3 - 1 fractal basin glow)
    vec2 z = rot(t * 0.15) * p * 2.4;
    float it = 0.0;
    for (int i = 0; i < 16; i++) {
      float r2 = max(dot(z, z), 0.001);
      vec2 z2 = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y);
      vec2 z4 = vec2(z2.x * z2.x - z2.y * z2.y, 2.0 * z2.x * z2.y);
      float inv = 1.0 / max(dot(z2, z2), 0.001);
      vec2 num = z2 * 2.0 + vec2(z2.x, -z2.y) * inv;
      z = num * 0.34;
      if (length(z4) > 25.0) break;
      it += 1.0;
    }
    float ang = 0.5 + 0.5 * sin(atan(z.y, z.x) * 3.0 + t);
    col = mix(u_bg, mix(u_a, u_b, ang), smoothstep(0.1, 0.9, abs(sin(r * 6.0 - t))) * 0.72 + (it / 16.0) * 0.28);
  } else if (u_mode == 29) { // Coral (organic maze-like reaction ridges)
    vec2 q = p * 4.2;
    float v = fbm(q + fbm(q * 1.4 + t * 0.35) * 1.8);
    float ridge = smoothstep(0.46, 0.52, v) - smoothstep(0.52, 0.58, v);
    col = mix(u_bg, u_a, smoothstep(0.38, 0.62, v) * 0.7) + u_b * ridge * (1.2 + u_bass * 0.8);
  } else if (u_mode == 30) { // Mandelbrot (slow breathing seahorse valley zoom)
    float zoom = mix(1.8, 0.55, 0.5 + 0.5 * sin(t * 0.32));
    vec2 c = vec2(-0.745, 0.115) + p * zoom;
    vec2 z = vec2(0.0);
    float it = 0.0;
    for (int i = 0; i < 32; i++) {
      z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
      if (dot(z, z) > 12.0) break;
      it += 1.0;
    }
    float f = it / 32.0;
    col = mix(u_bg, u_a, pow(f, 0.75)) + u_b * smoothstep(0.3, 0.9, f) * sin(f * 16.0) * 0.45;
  } else if (u_mode == 31) { // Vortex (turbulent polar drain)
    float sw = a + (0.24 / max(r, 0.09)) * 2.8 - t * 2.4;
    float d = fbm(vec2(r * 6.5 - t * 1.4, sin(sw) * 2.4 + cos(sw) * 2.4));
    col += mix(u_a, u_b, d) * exp(-pow(r - 0.35, 2.0) * 4.5) * (0.85 + u_bass * 0.55);
  } else if (u_mode == 32) { // Deep Field (warp stars + cosmic dust)
    float d = r + 0.02;
    vec2 wp = vec2(a * 4.0, 0.6 / d - t * 3.0);
    float streak = smoothstep(0.95, 0.995, noise(wp * vec2(8.0, 1.5)));
    col = mix(u_bg, u_a * 0.5, fbm(p * 2.2)) + mix(u_b, vec3(1.0), 0.5) * streak * clamp(r * 2.2, 0.0, 1.0) * (0.9 + u_high * 0.8);
  } else if (u_mode == 33) { // Ridges (topographic mountain contour lines)
    float h = fbm(rot(0.25) * p * 3.2 + vec2(t * 0.25, -t * 0.15));
    float lines = smoothstep(0.08, 0.0, abs(fract(h * 10.0) - 0.5));
    col = mix(u_bg, u_a, h * 0.65) + u_b * lines * (0.75 + u_mid * 0.6);
  } else if (u_mode == 34) { // Rosette (spirograph harmonic curves)
    float sp = abs(r - (0.34 + 0.14 * cos(a * 7.0 + t * 1.6) * sin(a * 3.0 - t * 0.8)));
    float sp2 = abs(r - (0.28 + 0.12 * sin(a * 5.0 - t * 1.2)));
    col += u_a * exp(-sp * 16.0) * (0.95 + u_bass * 0.6) + u_b * exp(-sp2 * 18.0) * (0.85 + u_high * 0.5);
  } else if (u_mode == 35) { // Moiré (dual-center interference ripples)
    vec2 d1 = p - vec2(sin(t * 0.9) * 0.22, cos(t * 0.6) * 0.08);
    vec2 d2 = p + vec2(sin(t * 0.9) * 0.22, cos(t * 0.6) * 0.08);
    float pat = sin(length(d1) * 38.0 - t * 3.0) * sin(length(d2) * 38.0 - t * 3.0);
    col += mix(u_a, u_b, 0.5 + 0.5 * pat) * smoothstep(0.18, 0.92, abs(pat)) * (0.72 + u_mid * 0.35);
  } else if (u_mode == 36) { // Glass Caustics
    col = glassCaustics(p, u_time * 0.45);
  } else { // Gradient
    col = mix(mix(u_bg, u_a, clamp(uv.x * 0.8 + sin(t) * 0.12, 0.0, 1.0) * 0.68), u_b, clamp(uv.y * 0.88, 0.0, 1.0) * 0.48);
  }

  col *= 1.0 - smoothstep(0.55, 1.6, r) * 0.34;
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

const QUALITY_SCALE = { Low: 0.4, Medium: 0.56, High: 0.78, Ultra: 1.0 };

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
    this.quality = "High";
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
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
        console.warn("Shader link error:", gl.getProgramInfoLog(prog));
        return;
      }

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
        kick: gl.getUniformLocation(prog, "u_kick"),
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

  setQuality(q) {
    if (QUALITY_SCALE[q]) {
      this.quality = q;
      this.resize();
    }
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
    const scale = QUALITY_SCALE[this.quality] || 0.78;
    const dpr = Math.min(window.devicePixelRatio || 1, this.quality === "Ultra" ? 2.0 : 1.4);
    const w = Math.max(320, Math.floor(window.innerWidth * scale * dpr));
    const h = Math.max(200, Math.floor(window.innerHeight * scale * dpr));
    this.canvas.width = w;
    this.canvas.height = h;
    this.gl.viewport(0, 0, w, h);
  }

  render(energy = { low: 0.1, mid: 0.08, high: 0.06, kick: 0 }) {
    if (!this.gl || !this.prog) return;
    const gl = this.gl;
    for (let i = 0; i < 3; i++) {
      this.bg[i] += (this.tBg[i] - this.bg[i]) * 0.045;
      this.a[i] += (this.tA[i] - this.a[i]) * 0.045;
      this.b[i] += (this.tB[i] - this.b[i]) * 0.045;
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
    gl.uniform1f(this.locs.kick, energy.kick || 0);
    gl.uniform3fv(this.locs.bg, this.bg);
    gl.uniform3fv(this.locs.a, this.a);
    gl.uniform3fv(this.locs.b, this.b);
    gl.uniform1i(this.locs.mode, this.modeIdx);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }
}
