// Party mode helpers shared by the Party page and the player cards.

import { toHex } from "./color";
import { TEAM_COLORS } from "./defaults";
import { t, type Key } from "./i18n.svelte";
import type { Party } from "./types";

const COLOR_NAMES: Key[] = ["party.team.red", "party.team.blue", "party.team.green", "party.team.yellow"];

/** A team's name: its own, or one from its color ("The Reds"), or "Team 2". */
export function teamName(party: Party, index: number): string {
  const team = party.teams[index];
  if (!team) return "";
  if (team.name.trim()) return team.name;
  const hex = toHex(team.color);
  const preset = TEAM_COLORS.findIndex((c) => toHex(c) === hex);
  // Two teams with the same color would get the same name.
  const unique = party.teams.filter((o) => toHex(o.color) === hex).length === 1;
  return preset >= 0 && unique ? t(COLOR_NAMES[preset]) : t("party.team.n", { n: index + 1 });
}

/** The team of a player, or -1. */
export function teamOf(party: Party, identity: string): number {
  const team = party.members[identity];
  return team !== undefined && team < party.teams.length ? team : -1;
}
