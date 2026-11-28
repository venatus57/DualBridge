// Where everything is on each controller photo.
//
// Coordinates are in the controller's own space: 1600 units wide, origin at
// the top-left corner of the cut-out controller. They were measured on the
// photos, so the live marks land on the real buttons. The pictures are made
// by tools/controller-art; their authors are in assets/controllers/CREDITS.md.

import dualsense from "../assets/controllers/dualsense.webp";
import dualsenseCore from "../assets/controllers/dualsense-core.webp";
import dualsenseLight from "../assets/controllers/dualsense-light.webp";
import dualsenseStickL from "../assets/controllers/dualsense-stick-l.webp";
import dualsenseStickR from "../assets/controllers/dualsense-stick-r.webp";
import dualshock4 from "../assets/controllers/dualshock4.webp";
import dualshock4StickL from "../assets/controllers/dualshock4-stick-l.webp";
import dualshock4StickR from "../assets/controllers/dualshock4-stick-r.webp";
import pro from "../assets/controllers/pro.webp";
import proStickL from "../assets/controllers/pro-stick-l.webp";
import proStickR from "../assets/controllers/pro-stick-r.webp";

export type Pt = [x: number, y: number];
export type Box = [x: number, y: number, w: number, h: number];

export type Glyph =
  | "triangle"
  | "circle"
  | "cross"
  | "square"
  | "up"
  | "down"
  | "left"
  | "right"
  | "minus"
  | "plus"
  | "home"
  | "capture"
  | "A"
  | "B"
  | "X"
  | "Y";

/** A button on the photo: it lights up in the player color while pressed. */
export interface Spot {
  /** Button name, as the engine reports it. */
  b: string;
  /** Round button: center and radii. */
  e?: [cx: number, cy: number, rx: number, ry: number];
  /** Bar-shaped button: center, size and rotation in degrees. */
  bar?: [cx: number, cy: number, w: number, h: number, rot: number];
  /** Any other outline. */
  d?: string;
  glyph?: Glyph;
  /** Center of the glyph, when it is not the middle of the shape. */
  at?: Pt;
  /** Glyph size (half its width). */
  size?: number;
  /** Not on the photo: drawn even when not pressed. */
  drawn?: boolean;
}

export interface StickArt {
  /** The cap, cut out of the photo so it can move. */
  src: string;
  /** Where the cap sits at rest. */
  box: Box;
}

export interface Art {
  /** The controller with its shadow: larger than the controller by `PHOTO_PAD`. */
  photo: string;
  /** Height of the controller (its width is always 1600). */
  h: number;
  /** Light bar: an alpha map of its glow and the bright core of the strips. */
  light?: { map: string; core: string; box: Box };
  /** Light bar on the far side (DualShock 4): a glow rising behind the top edge. */
  backLight?: Box;
  /** Left stick, then right stick. */
  sticks: [StickArt, StickArt];
  /** How far a cap moves when its stick is pushed all the way. */
  travel: number;
  spots: Spot[];
  /** Only on the DualSense Edge. */
  edge?: Spot[];
  touchpad?: {
    d: string;
    /** Corners of the touch surface: top left, top right, bottom right, bottom left. */
    quad: [Pt, Pt, Pt, Pt];
    /** Height of the touch coordinates (the width is 1920). */
    range: number;
  };
  /** Player lights, left to right. */
  leds: { at: Pt[]; size: Pt; color: string };
  /** Marks along the top edge for L1 and R1. */
  l1: string;
  r1: string;
  /** Top-left corner of the L2 and R2 gauges (above the photo). */
  l2: Pt;
  r2: Pt;
}

/** Width of every controller, in its own units. */
export const ART_W = 1600;
/** Room around the controller in its image, for the shadow that is part of it. */
export const PHOTO_PAD = { x: 72, top: 16, bottom: 160 };
/** Room above the photo for the trigger gauges. */
export const ART_TOP = 128;
/** Height of the whole view: the gauges and the tallest controller. Every
 *  controller is drawn in this same frame, so cards line up. */
export const ART_H = 1268;

export const GAUGE_W = 240;
export const GAUGE_H = 56;
/** How much the gauges lean, like the rest of the interface. */
export const GAUGE_LEAN = 14;

const DUALSENSE: Art = {
  photo: dualsense,
  h: 1128,
  light: { map: dualsenseLight, core: dualsenseCore, box: [216, 0, 966, 360] },
  sticks: [
    { src: dualsenseStickL, box: [480, 330, 206, 182] },
    { src: dualsenseStickR, box: [990, 332, 198, 184] },
  ],
  travel: 34,
  spots: [
    { b: "triangle", e: [1301, 141, 53, 49], glyph: "triangle" },
    { b: "circle", e: [1421.5, 249, 52, 50], glyph: "circle" },
    { b: "cross", e: [1313, 355.5, 52.5, 52], glyph: "cross" },
    { b: "square", e: [1193, 245.5, 54, 51], glyph: "square" },
    { b: "dpad_up", d: "M289 124L356 124L364 134L364 184L327 216L283 184L283 134Z", glyph: "up", at: [323, 153] },
    { b: "dpad_down", d: "M330 263L370 296L373 338L366 350L300 350L294 338L296 296Z", glyph: "down", at: [333, 326] },
    { b: "dpad_left", d: "M302 242L268 206L212 203L202 213L202 262L212 271L270 271Z", glyph: "left", at: [232, 238] },
    { b: "dpad_right", d: "M353 240L384 203L443 198L453 208L453 256L446 263L390 263Z", glyph: "right", at: [424, 232] },
    { b: "share", bar: [444, 89, 40, 64, -11] },
    { b: "options", bar: [1178, 89, 40, 64, 8] },
    { b: "ps", e: [828, 441, 56, 50] },
    { b: "mute", bar: [825, 548.5, 78, 27, 0] },
  ],
  edge: [
    { b: "left_fn", bar: [583, 600, 78, 26, 0], drawn: true },
    { b: "right_fn", bar: [1089, 602, 78, 26, 0], drawn: true },
    { b: "left_paddle", bar: [334, 794, 24, 170, 22.5], drawn: true },
    { b: "right_paddle", bar: [1265, 794, 24, 170, -22.5], drawn: true },
  ],
  touchpad: {
    d: "M508 19L1108 19Q1124 19 1120 36L1066 266Q1059 294 1030 294L590 294Q561 294 554 266L496 36Q492 19 508 19Z",
    quad: [
      [494, 22],
      [1122, 22],
      [1050, 292],
      [566, 292],
    ],
    range: 1080,
  },
  leds: {
    at: [
      [715, 312],
      [765, 312],
      [815, 312],
      [865, 312],
      [915, 312],
    ],
    size: [14, 5.5],
    color: "#fff",
  },
  l1: "M172 80C215 22 300 -6 440 -6",
  r1: "M1176 -6C1310 -6 1395 22 1440 104",
  l2: [240, -116],
  r2: [1122, -116],
};

const DUALSHOCK4: Art = {
  photo: dualshock4,
  h: 1112,
  backLight: [520, -62, 570, 152],
  sticks: [
    { src: dualshock4StickL, box: [352, 312, 190, 178] },
    { src: dualshock4StickR, box: [841, 315, 206, 186] },
  ],
  travel: 34,
  spots: [
    { b: "triangle", e: [1261, 124, 54, 50], glyph: "triangle", at: [1256, 117] },
    { b: "circle", e: [1357, 232, 55, 51], glyph: "circle", at: [1352, 229] },
    { b: "cross", e: [1224, 340, 56, 52], glyph: "cross", at: [1219, 336] },
    { b: "square", e: [1127, 236, 55, 50], glyph: "square", at: [1121, 228] },
    { b: "dpad_up", d: "M262 116L332 114L334 150L318 186L288 208L258 180L256 130Z", glyph: "up", at: [294, 152] },
    { b: "dpad_down", d: "M282 250L308 284L310 340L298 356L232 348L222 326L238 280Z", glyph: "down", at: [268, 312] },
    { b: "dpad_left", d: "M266 230L240 193L172 194L158 208L158 256L172 268L236 258Z", glyph: "left", at: [200, 230] },
    { b: "dpad_right", d: "M302 232L332 194L404 192L418 206L418 258L404 274L336 264Z", glyph: "right", at: [370, 232] },
    { b: "share", bar: [479, 100, 46, 72, 11] },
    { b: "options", bar: [1101, 100, 46, 72, 9] },
    { b: "ps", e: [734, 463, 43, 46] },
  ],
  touchpad: {
    d: "M552 50L1052 47Q1062 47 1060 58L1016 262Q1012 288 990 290L530 292Q502 292 504 262L540 60Q542 50 552 50Z",
    quad: [
      [542, 50],
      [1058, 48],
      [1010, 288],
      [506, 290],
    ],
    range: 942,
  },
  leds: { at: [], size: [0, 0], color: "#fff" },
  l1: "M172 114C220 76 290 14 420 0",
  r1: "M1232 6C1296 -30 1406 -6 1466 110",
  l2: [204, -116],
  r2: [1228, -116],
};

// The Pro Controller names its buttons by position: X on top, A on the right.
const PRO: Art = {
  photo: pro,
  h: 1140,
  sticks: [
    { src: proStickL, box: [230, 137, 188, 172] },
    { src: proStickR, box: [850, 307, 198, 178] },
  ],
  travel: 30,
  spots: [
    { b: "triangle", e: [1195, 132, 53, 43], glyph: "X" },
    { b: "circle", e: [1317, 224, 54, 44], glyph: "A" },
    { b: "cross", e: [1183, 316, 57, 45], glyph: "B" },
    { b: "square", e: [1064, 224, 56, 44], glyph: "Y" },
    { b: "dpad_up", d: "M480 339L540 337L541 403L474 409Z", glyph: "up", at: [508, 367], size: 16 },
    { b: "dpad_right", d: "M541 403L612 402L614 452L544 455Z", glyph: "right", at: [580, 428], size: 16 },
    { b: "dpad_down", d: "M470 463L544 455L528 527L466 527Z", glyph: "down", at: [498, 497], size: 16 },
    { b: "dpad_left", d: "M392 411L474 409L470 463L392 462Z", glyph: "left", at: [428, 436], size: 16 },
    { b: "share", e: [590, 146, 31, 27], glyph: "minus", size: 15 },
    { b: "options", e: [969, 139, 31, 27], glyph: "plus", size: 15 },
    { b: "touchpad", d: "M637 224L683 222Q691 222 691 230L689 268Q688 276 680 276L636 277Q628 277 628 269L629 232Q629 224 637 224Z", glyph: "capture", at: [659, 249], size: 17 },
    { b: "ps", e: [882, 242, 40, 34], glyph: "home", size: 17 },
  ],
  leds: {
    at: [
      [689, 695],
      [731, 695],
      [773, 694],
      [815, 693],
    ],
    size: [9, 3.5],
    color: "#8dff5c",
  },
  l1: "M196 168C245 88 360 26 520 12",
  r1: "M1090 -6C1230 -18 1352 10 1440 122",
  l2: [250, -116],
  r2: [1150, -116],
};

export type PadKind = "ps5" | "edge" | "ps4" | "pro";

/** The photo of each model. The DualSense Edge is a DualSense with extras. */
export const ART: Record<PadKind, Art> = {
  ps5: DUALSENSE,
  edge: DUALSENSE,
  ps4: DUALSHOCK4,
  pro: PRO,
};
