// R10440000: a view's `trail`, rebuilt: the board after each effect of its action, so a chain the engine
// resolves in one action (The Enigmata's Jogg's Boxes, a run of Deaths) is drawn as it plays. Each step is the
// patch from the one after it, the last from the view itself (`ViewStep`), so nothing here knows a rule
// (CLAUDE.md rule 7): it puts back what the engine showed this seat then.

import type { GameEvent, PlayerView, ViewPatch } from "@jackioh/shared";

import { isRecord } from "../wire/json.ts";
import { shareView } from "./shareView.ts";

/** A moment of a batch: the board once the first `at` of its events have happened. */
export type TrailStep = { readonly at: number; readonly view: PlayerView };

/** What a step's board holds of a view (the engine's `view_for::Board`); one absent from a step was absent then. */
const BOARD_KEYS = ["turn", "active", "phase", "you", "opponent", "marketplace", "jlards", "blackHole", "slashedLane", "defs"] as const;

/** `value` with `patch` laid over it, sharing every part the patch leaves alone. */
export function applyPatch(value: unknown, patch: ViewPatch): unknown {
  if (Array.isArray(value)) {
    const items: unknown[] = [...(value as readonly unknown[])];
    if (patch.splice !== undefined) items.splice(patch.splice.at, patch.splice.cut, ...patch.splice.put);
    for (const [index, item] of Object.entries(patch.set ?? {})) items[Number(index)] = item;
    for (const [index, inner] of Object.entries(patch.within ?? {})) items[Number(index)] = applyPatch(items[Number(index)], inner);
    return items;
  }
  if (!isRecord(value)) return value;
  const fields: Record<string, unknown> = { ...value };
  for (const key of patch.gone ?? []) delete fields[key];
  for (const [key, item] of Object.entries(patch.set ?? {})) fields[key] = item;
  for (const [key, inner] of Object.entries(patch.within ?? {})) fields[key] = applyPatch(fields[key], inner);
  return fields;
}

/**
 * `view` as a board on the way to a newer one: it asks nothing and ends nothing, whoever its prompt or result is
 * for, since only the newest view may be answered. Nor does it offer a premove, whose face-down targets
 * `hiddenTargets` alone places (R10370006).
 */
export function passingView(view: PlayerView): PlayerView {
  const { trail: _trail, hiddenTargets: _targets, ...rest } = view;
  const passing = { ...rest, pending: null, result: null };
  if (rest.jlards === undefined) return passing;
  const { premoves: _premoves, ...jlards } = rest.jlards;
  return { ...passing, jlards };
}

/**
 * The boards along `fresh`, the events at the end of `view.events`, oldest first; none for a view with no trail.
 * `before` is the board they start from, whose unchanged cards each step shares (shareView.ts). A step's
 * `events` are the very objects `view.events` holds, as far as it had come: the log, the turn banner and the
 * sound director match events by identity.
 */
export function trailOf(view: PlayerView, fresh: readonly GameEvent[], before: PlayerView): TrailStep[] {
  const steps = view.trail ?? [];
  if (steps.length === 0) return [];
  const passing = passingView(view);
  let board: unknown = Object.fromEntries(BOARD_KEYS.flatMap((key) => (view[key] === undefined ? [] : [[key, view[key]]])));
  const boards = steps.map(() => ({}) as Partial<PlayerView>);
  for (let i = steps.length - 1; i >= 0; i -= 1) {
    board = applyPatch(board, steps[i]?.undo ?? {});
    boards[i] = board as Partial<PlayerView>;
  }
  const rest: Partial<PlayerView> = { ...passing };
  for (const key of BOARD_KEYS) delete rest[key];
  const from = view.events.length - fresh.length;
  const out: TrailStep[] = [];
  let last = before;
  steps.forEach((step, i) => {
    // One the last view already told, when a view is read twice.
    if (step.at <= from) return;
    const held = boards[i] ?? {};
    // The events name match-made cards the board may not hold (R243).
    const defs = view.defs === undefined ? held.defs : { ...view.defs, ...held.defs };
    const at = {
      ...rest,
      ...held,
      ...(defs === undefined ? {} : { defs }),
      events: view.events.slice(0, step.at),
      ...(view.causes === undefined ? {} : { causes: view.causes.slice(0, step.at) }),
    } as PlayerView;
    last = shareView(last, at);
    out.push({ at: step.at - from, view: last });
  });
  return out;
}

/** The newest of `steps` that `events` events are enough for, or null before the first. */
export function stepBy(steps: readonly TrailStep[], events: number): TrailStep | null {
  let low = 0;
  let high = steps.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((steps[middle]?.at ?? Infinity) <= events) low = middle + 1;
    else high = middle;
  }
  return steps[low - 1] ?? null;
}
