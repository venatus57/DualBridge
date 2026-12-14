// How each button is written on each controller, for the input history.

import type { Model } from "./types";

const PLAYSTATION: Record<string, string> = {
  cross: "✕",
  circle: "○",
  square: "□",
  triangle: "△",
  l1: "L1",
  r1: "R1",
  l2: "L2",
  r2: "R2",
  share: "Create",
  options: "Options",
  l3: "L3",
  r3: "R3",
  ps: "PS",
  touchpad: "Pad",
  mute: "Mic",
  left_fn: "Fn L",
  right_fn: "Fn R",
  left_paddle: "LB",
  right_paddle: "RB",
};

// The Pro Controller's buttons by position: the bottom one is B.
const SWITCH: Record<string, string> = {
  ...PLAYSTATION,
  cross: "B",
  circle: "A",
  square: "Y",
  triangle: "X",
  l1: "L",
  r1: "R",
  l2: "ZL",
  r2: "ZR",
  share: "−",
  options: "+",
  l3: "LS",
  r3: "RS",
  ps: "Home",
  touchpad: "Capture",
};

export function buttonLabel(model: Model, name: string): string {
  if (model === "switch_pro") return SWITCH[name] ?? name;
  if (model === "dual_shock4" && name === "share") return "Share";
  return PLAYSTATION[name] ?? name;
}

/** Face buttons get a shape of their own in the history. */
export function isFace(name: string): boolean {
  return name === "cross" || name === "circle" || name === "square" || name === "triangle";
}

/** Rotation of an arrow pointing right for a numpad direction (5: none). */
export const DIR_ANGLE: Record<number, number> = { 6: 0, 3: 45, 2: 90, 1: 135, 4: 180, 7: 225, 8: 270, 9: 315 };
