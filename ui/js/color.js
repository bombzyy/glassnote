// Samples dominant atmospheric colors from album artwork to tint both
// the CSS glass highlights and the WebGL GLSL shader palette in real time.

const RGB_PALETTES = [
  [[0.18, 0.42, 0.56], [0.58, 0.34, 0.2], [0.16, 0.46, 0.38]],
  [[0.14, 0.44, 0.48], [0.64, 0.42, 0.18], [0.22, 0.32, 0.52]],
  [[0.58, 0.26, 0.18], [0.62, 0.48, 0.2], [0.18, 0.34, 0.46]],
  [[0.16, 0.48, 0.38], [0.18, 0.38, 0.58], [0.52, 0.36, 0.18]],
  [[0.52, 0.22, 0.32], [0.6, 0.34, 0.2], [0.18, 0.34, 0.5]],
];

function hashString(str) {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return Math.abs(h);
}

function rgbToCss(rgb) {
  const [r, g, b] = rgb.map((v) => Math.round(Math.max(0, Math.min(1, v)) * 255));
  return `rgb(${r}, ${g}, ${b})`;
}

export function applyAmbientPalette(rgbTriplet, onRgb = null) {
  const root = document.documentElement.style;
  root.setProperty("--bloom-a", rgbToCss(rgbTriplet[0]));
  root.setProperty("--bloom-b", rgbToCss(rgbTriplet[1]));
  root.setProperty("--bloom-c", rgbToCss(rgbTriplet[2]));
  root.setProperty("--beat-rgb", `${Math.round(rgbTriplet[1][0] * 255)}, ${Math.round(rgbTriplet[1][1] * 255)}, ${Math.round(rgbTriplet[1][2] * 255)}`);
  if (onRgb) onRgb(rgbTriplet);
}

export function updateAmbientFromArtwork(imageUrl, seedText = "glassnote", onRgb = null) {
  const fallback = RGB_PALETTES[hashString(seedText) % RGB_PALETTES.length];
  if (!imageUrl) {
    applyAmbientPalette(fallback, onRgb);
    return;
  }

  const img = new Image();
  img.crossOrigin = "anonymous";
  img.onload = () => {
    try {
      const size = 24;
      const canvas = document.createElement("canvas");
      canvas.width = size;
      canvas.height = size;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(img, 0, 0, size, size);
      const { data } = ctx.getImageData(0, 0, size, size);

      const bins = [
        [0, 0, 0, 0],
        [0, 0, 0, 0],
        [0, 0, 0, 0],
      ];
      for (let i = 0; i < data.length; i += 4) {
        const px = (i / 4) % size;
        const py = Math.floor(i / 4 / size);
        const bucket = py < 10 ? 0 : px < 12 ? 1 : 2;
        bins[bucket][0] += data[i] / 255;
        bins[bucket][1] += data[i + 1] / 255;
        bins[bucket][2] += data[i + 2] / 255;
        bins[bucket][3] += 1;
      }

      const palette = bins.map(([r, g, b, n], idx) => {
        if (!n) return fallback[idx];
        let ar = r / n, ag = g / n, ab = b / n;
        const max = Math.max(ar, ag, ab, 0.001);
        const lift = Math.min(0.66 / max, 1.8);
        ar = Math.min(0.75, ar * lift);
        ag = Math.min(0.75, ag * lift);
        ab = Math.min(0.75, ab * lift);
        return [ar, ag, ab];
      });
      applyAmbientPalette(palette, onRgb);
    } catch {
      applyAmbientPalette(fallback, onRgb);
    }
  };
  img.onerror = () => applyAmbientPalette(fallback, onRgb);
  img.src = imageUrl;
}
