// R8389003: a card names the option it takes (Deal with the Devil's deal), to both players.
//
// The engine reports it as `optionTaken { player, instanceId, defId, option, random? }`, the option as its
// card prints it, `random` when no choice named one and it was rolled. The reveal is Call to Chaos's panel
// (chaos.ts, R436): a title, "Chosen:" or "Rolled:", over one line naming the option, landing inside the
// entry. Nothing here is a rule: the option is the event's, public on both seats (CLAUDE.md rule 7).

import type { GameEvent } from "@jackioh/shared";

import { frac, tunedBurst } from "./build.ts";
import { FX_BANNER_TAIL_MS, FX_CENTER, FX_CHAOS_LAND_AT, FX_TEXT } from "./constants.ts";
import type { FxAnchor, FxChaosCue, FxCue } from "./types.ts";

/** The sparks thrown as the option lands (rule 9). */
const OPTION_TUNING = { landing: { count: 20, power: 1 } } as const;

const PANEL: FxAnchor = { kind: "viewport", at: { x: FX_CENTER.x, y: FX_CENTER.y } };

/** The panel's title: whether the option was chosen or rolled. */
export function optionTitle(random: boolean): string {
  return random ? FX_TEXT.optionRolled : FX_TEXT.optionChosen;
}

/** R8389003, R200: the reveal for one `optionTaken` entry of duration D, gone D + FX_BANNER_TAIL_MS after it starts. */
export function optionCues(event: GameEvent, D: number, intensity: number): FxCue[] {
  if (event.type !== "optionTaken" || event.option.trim() === "") return [];
  const landMs = Math.min(D, frac(FX_CHAOS_LAND_AT, D));
  const panel: FxChaosCue = {
    kind: "chaos",
    title: optionTitle(event.random === true),
    lines: [{ text: event.option, reel: [event.option], landMs }],
    delayMs: 0,
    durationMs: D + FX_BANNER_TAIL_MS,
  };
  return [panel, tunedBurst(intensity, "prismatic", PANEL, "point", landMs, OPTION_TUNING.landing)];
}
