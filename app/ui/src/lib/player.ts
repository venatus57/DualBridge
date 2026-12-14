// Player colors: the UI shows each controller in its lightbar color, kept
// vivid and stable so it reads well on the dark theme.

import { contrastText, fromHex, toHex } from "./color";
import { SLOT_COLORS } from "./defaults";
import { teamOf } from "./party";
import type { ControllerView, LightingConfig, Party, PhoneView, Rgb, Settings } from "./types";

/** Last vivid color seen per controller, used while its light is off. */
const lastVivid = new Map<string, string>();

/** The default color of a slot (the "slot color" lighting effect). */
export function slotColor(slot: number): string {
  return toHex(SLOT_COLORS[(Math.max(1, slot) - 1) % SLOT_COLORS.length]);
}

/** Scales a color up so its brightest channel is bright, keeping the hue. */
function vivid(c: Rgb): string {
  const max = Math.max(c.r, c.g, c.b);
  const k = max < 225 ? 225 / max : 1;
  return toHex({ r: Math.min(255, c.r * k), g: Math.min(255, c.g * k), b: Math.min(255, c.b * k) });
}

/**
 * A controller's color in the UI: its live lightbar color, brightened. While
 * the light is off or in a dark phase (battery saver, strobe, breathing) the
 * last bright color stays, or the slot color if there is none yet.
 */
export function playerColor(c: Pick<ControllerView, "identity" | "slot" | "lightbar">): string {
  const rgb = fromHex(c.lightbar || "#000000");
  if (Math.max(rgb.r, rgb.g, rgb.b) >= 28) {
    const v = vivid(rgb);
    lastVivid.set(c.identity, v);
    return v;
  }
  return lastVivid.get(c.identity) ?? slotColor(c.slot);
}

/** Inline style setting `--pc` (player color) and `--pc-ink` (text on it). */
export function playerStyle(c: Pick<ControllerView, "identity" | "slot" | "lightbar">): string {
  const pc = playerColor(c);
  return `--pc:${pc};--pc-ink:${contrastText(pc)}`;
}

/**
 * A phone's color, as its screen shows it: its team's in party mode, else
 * the slot colors taken from the end (away from the controllers' P1 blue,
 * P2 red...), like the backend.
 */
export function phoneColor(p: Pick<PhoneView, "id" | "number">, party: Party): string {
  const team = party.enabled ? teamOf(party, p.id) : -1;
  return team >= 0 ? toHex(party.teams[team].color) : slotColor(8 - ((p.number - 1) % 8));
}

export function phoneStyle(p: Pick<PhoneView, "id" | "number">, party: Party): string {
  const pc = phoneColor(p, party);
  return `--pc:${pc};--pc-ink:${contrastText(pc)}`;
}

/** Player LEDs pattern (bit 0 = leftmost), as `LightingConfig::render` makes it. */
export function ledPattern(l: LightingConfig, slot: number, battery: number): number {
  const m = l.player_leds;
  switch (m.type) {
    case "slot_number":
      return slot < 1 ? 0 : [0b00100, 0b01010, 0b10101, 0b11011, 0b11111][(slot - 1) % 5];
    case "battery":
      return (1 << Math.min(5, Math.ceil(battery / 20))) - 1;
    case "custom":
      return m.pattern & 0x1f;
    default:
      return 0;
  }
}

/** The lighting a controller uses: its own, or its profile's. */
export function lightingOf(c: ControllerView, s: Settings): LightingConfig {
  return (
    s.controller_lighting[c.identity] ?? (s.profiles.find((p) => p.name === c.profile) ?? s.profiles[0]).lighting
  );
}
