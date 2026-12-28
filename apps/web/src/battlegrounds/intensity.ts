// How intense a fight is at each of its steps, the one number that its music (`fightMusic.ts`) and its pace read (R9953001).
//
// In: the views the playback shows, in order (`playbackOf`), so the whole fight is known before its first step.
// Out: a number from 0 (calm) to 1 for each view, at the view's own index, and one more for the damage being counted.
//   It starts at `CALM`, only rises until the decisive stretch, holds its highest there, comes halfway down by the last
//   view, so that the killing blow still lands, and ends at `SETTLED`.
// The rise is half how far the fight has come and half how much of what will fall has fallen, so it climbs with the deaths
//   and never stands still. The top is the last view in which a Unit falls before the close, and the close is the last
//   views, one in eight of them and three at most.
// A close fight and a rout have the same shape and other heights: the top is 1 where the winner is left with nothing,
//   and `ROUT_TOP` where it loses nothing (`closenessOf`).
// Three blows are four views, the first board among them: 0.1, about 0.5, the top, halfway down, then 0.2.

import type { PlayerView, UnitView } from "@jackioh/shared";

/** The first step's, before a blow. */
const CALM = 0.1;
/** Once the fight is over and its damage is counted. */
const SETTLED = 0.2;
/** How far down from the top the last view is. */
const LAST_BLOW = 0.5;
/** The top of a fight in which the winner loses nothing. */
const ROUT_TOP = 0.75;
/** How much of a fight is its close, and the most steps that may be. */
const CLOSE_SHARE = 0.125;
const CLOSE_STEPS_MAX = 3;

type Side = PlayerView["you"] | PlayerView["opponent"];

/** The Units `side` can still fight with: a launched Starship in the backrow too, and no Dormant one (§18.3). */
function fightersOf(side: Side): UnitView[] {
  const behind = side.backrow.map((slot) => (slot?.faceDown === false ? slot.unit : null));
  return [...side.units, ...behind].filter((unit): unit is UnitView => unit !== null && unit !== undefined && unit.slumber === undefined);
}

/** What `side` has left to fight with: every Unit's Attack and Health. */
const worthOf = (side: Side): number => fightersOf(side).reduce((sum, { attack, health }) => sum + attack + Math.max(0, health), 0);

const clamped = (value: number): number => Math.min(1, Math.max(0, value));

/** 1 for a fight that leaves neither side anything, 0 for one whose winner ends it as strong as it began. */
export function closenessOf(views: readonly PlayerView[]): number {
  const first = views[0];
  const last = views.at(-1);
  if (first === undefined || last === undefined) return 0;
  const winner = worthOf(last.you) >= worthOf(last.opponent) ? "you" : "opponent";
  const began = worthOf(first[winner]);
  return began === 0 ? 0 : clamped(1 - worthOf(last[winner]) / began);
}

/** How many Units have left the board by each step; one summoned into the fight counts once it falls too. */
function fallenBy(views: readonly PlayerView[]): number[] {
  let before = new Set<string>();
  let fallen = 0;
  return views.map((view) => {
    const now = new Set([...fightersOf(view.you), ...fightersOf(view.opponent)].map(({ instanceId }) => instanceId));
    for (const id of before) if (!now.has(id)) fallen += 1;
    before = now;
    return fallen;
  });
}

export function intensityOf(views: readonly PlayerView[]): number[] {
  const last = views.length - 1;
  if (last < 1) return [...views.map(() => CALM), SETTLED];
  const fallen = fallenBy(views);
  const close = Math.min(CLOSE_STEPS_MAX, Math.max(1, Math.round(views.length * CLOSE_SHARE)));
  const until = Math.max(1, last - close);
  let peak = until;
  while (peak > Math.ceil(until / 2) && fallen[peak] === fallen[peak - 1]) peak -= 1;
  const top = ROUT_TOP + (1 - ROUT_TOP) * closenessOf(views);
  const all = Math.max(1, fallen[peak] ?? 1);
  const shown = views.map((_, at) => {
    if (at >= peak) return at <= until ? top : top - ((top - SETTLED) * LAST_BLOW * (at - until)) / (last - until);
    return CALM + (top - CALM) * (0.5 * (at / peak) + 0.5 * ((fallen[at] ?? 0) / all));
  });
  return [...shown, SETTLED];
}
