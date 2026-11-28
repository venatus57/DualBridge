// Helpers for the controller artwork (viewBox 480 x 320, centered on x = 240).

/** A cubic segment: two control points then the end point. */
export type Seg = [number, number, number, number, number, number];

const W = 480;
const f = (n: number) => Math.round(n * 100) / 100;

/**
 * A closed path symmetric around x = 240: `segs` draw the right half from
 * (240, startY) down to a point on the axis, and the left half is mirrored.
 */
export function mirrored(startY: number, segs: Seg[]): string {
  let d = `M240 ${f(startY)}`;
  for (const [a, b, c, e, x, y] of segs) d += `C${f(a)} ${f(b)} ${f(c)} ${f(e)} ${f(x)} ${f(y)}`;
  // Walk the segments back, mirrored: (P0, C1, C2, P1) becomes (P1', C2', C1', P0').
  for (let i = segs.length - 1; i >= 0; i--) {
    const [a, b, c, e] = segs[i];
    const p0 = i === 0 ? [240, startY] : [segs[i - 1][4], segs[i - 1][5]];
    d += `C${f(W - c)} ${f(e)} ${f(W - a)} ${f(b)} ${f(W - p0[0])} ${f(p0[1])}`;
  }
  return d + "Z";
}

/** A path mirrored around x = 240. */
export function flipX(d: string): string {
  // Only absolute commands with x/y pairs (M, L, C, Q) are used by the artwork.
  return d.replace(/([MLCQ])([^MLCQZ]*)/g, (_, cmd: string, args: string) => {
    const n = args.trim().split(/[\s,]+/).filter(Boolean).map(Number);
    const out: string[] = [];
    for (let i = 0; i < n.length; i += 2) out.push(`${f(W - n[i])} ${f(n[i + 1])}`);
    return cmd + out.join(" ");
  });
}

/** Brightness (0-1) and full-brightness version of a hex color. */
export function glowOf(hex: string): { alpha: number; vivid: string } {
  const v = parseInt((hex || "#000000").replace("#", ""), 16) || 0;
  const r = (v >> 16) & 255;
  const g = (v >> 8) & 255;
  const b = v & 255;
  const m = Math.max(r, g, b);
  if (m === 0) return { alpha: 0, vivid: "#ffffff" };
  const k = 255 / m;
  const h = (x: number) => Math.round(x * k).toString(16).padStart(2, "0");
  return { alpha: m / 255, vivid: `#${h(r)}${h(g)}${h(b)}` };
}

/** Stick offset in px for a 0-255 axis value. */
export const stickOffset = (v: number | undefined, max: number) => (v === undefined ? 0 : ((v - 128) / 128) * max);
