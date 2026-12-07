export const C = {
  night: '#0e1628',
  night2: '#141f36',
  brass: '#c9a45c',
  brassHi: '#e3c27e',
  brassDim: 'rgba(201,164,92,0.32)',
  light: '#fff1c2',
  verdigris: '#6fae9c',
  paper: '#ebe1c8',
  ink: '#2b2318',
  text: '#d9d0bb',
  dim: '#8f8a7c',
};

export const FONT_DISPLAY = "'IM Fell English', Georgia, serif";
export const FONT_UI = "'Alegreya Sans', 'Segoe UI', system-ui, sans-serif";
export const FONT_GLYPH = "'Apple Symbols', 'Segoe UI Symbol', 'Noto Sans Symbols 2', 'Noto Sans Symbols', serif";

export function fitCanvas(c: HTMLCanvasElement): { w: number; h: number; dpr: number } {
  const dpr = Math.min(2, window.devicePixelRatio || 1);
  const r = c.getBoundingClientRect();
  const w = Math.max(1, Math.round(r.width * dpr));
  const h = Math.max(1, Math.round(r.height * dpr));
  if (c.width !== w || c.height !== h) {
    c.width = w;
    c.height = h;
  }
  return { w, h, dpr };
}
