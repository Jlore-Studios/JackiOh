// The per-PR legibility check of the animation plan (#8520): three rules over what the runner plays for a
// batch. They read the batch's events and causes and the entries the runner signalled, and work out times,
// targets and thresholds for themselves, so a planner that is wrong about its own beats does not pass.

import type { GameEvent } from "@jackioh/shared";

import { animationRow, locateInstance, spanMs, targetFor, type AnimationEntry } from "../game/animations.ts";
import { HIDDEN_CARD } from "../game/cardInView.ts";
import {
  CAUSE_BEAT_MS,
  CAUSE_FACE_TESTID,
  CAUSE_FLOOR_MS,
  CAUSE_OVERLAP_MAX,
  CHAIN_LONG_CAUSES,
  CHAIN_LONG_EFFECTS,
  causePlan,
  isMarked,
  mergeRunAt,
  type CauseNode,
} from "../game/causes.ts";
import { sideOf, testid } from "../game/contract.ts";
import { planCauseLinks } from "../fx/motifs/causeLink.ts";
import type { LegibilityBatch } from "./legibilityClip.ts";

export const SHOWN = "every cause is shown";
export const LINKED = "every effect is linked";
export const BOUNDED = "bounded overlap";

/** An entry as the runner plays it: when it starts, from the batch's first. */
export type Cue = { entry: AnimationEntry; atMs: number };

/** Each entry starts once the one before has held the queue (`spanMs`). */
export function timeline(entries: readonly AnimationEntry[]): Cue[] {
  let atMs = 0;
  return entries.map((entry) => {
    const cue = { entry, atMs };
    atMs += spanMs(entry);
    return cue;
  });
}

export type Checked = { name: string; batch: LegibilityBatch; cues: readonly Cue[] };

/** A play's bookkeeping, which is no effect. */
const BOOKKEEPING: ReadonlySet<GameEvent["type"]> = new Set(["cardAnnounced", "cardResolved", "enteredGraveyard"]);

const isEffect = (event: GameEvent): boolean => !BOOKKEEPING.has(event.type) && (animationRow(event.type)?.durationMs ?? 0) > 0;

/** The cards an event brings into view as doing something. */
function introduced(event: GameEvent): readonly string[] {
  switch (event.type) {
    case "cardAnnounced":
    case "cardPlayed":
    case "trapFired":
    case "activated":
      return [event.instanceId];
    case "attackDeclared":
      return [event.attackerId, event.targetId];
    default:
      return [];
  }
}

/** The cards an event takes off the place the board draws them in. */
function leaving(event: GameEvent): readonly string[] {
  switch (event.type) {
    case "destroyed":
    case "exiled":
    case "bounced":
    case "crumbled":
    case "discarded":
    case "disenchanted":
    case "held":
    case "stolen":
    case "transformed":
      return [event.instanceId];
    case "fused":
      return event.instanceIds;
    default:
      return [];
  }
}

function read(checked: Checked): { nodes: readonly (CauseNode | null)[]; indexOf: (event: GameEvent) => number } {
  const { fresh, causes } = checked.batch;
  const plan = causePlan(fresh, causes);
  if (plan === null) throw new Error(`${checked.name}: the batch names no cause`);
  const indexes = new Map(fresh.map((event, i) => [event, i]));
  return {
    nodes: plan.nodes,
    indexOf: (event) => {
      const i = indexes.get(event);
      if (i === undefined) throw new Error(`${checked.name}: the runner plays a ${event.type} the batch does not hold`);
      return i;
    },
  };
}

const said = (name: string, at: number, events: readonly GameEvent[], rule: string, why: string): string =>
  `${name}: event ${String(at)} (${events[at]?.type ?? "none"}): ${rule}: ${why}`;

/**
 * Rule 1: before the first effect of each cause, its card has been on screen for `CAUSE_FLOOR_MS`: since the
 * entry that brought it into view or since its beat, until it left or another cause had its beat.
 */
export function causesShown(checked: Checked): string[] {
  const { name, batch, cues } = checked;
  const { nodes, indexOf } = read(checked);
  const wrong: string[] = [];
  const met = new Set<string>();
  const shown = new Map<string, number>();
  for (const { entry } of cues) {
    for (const event of entry.events) {
      const at = indexOf(event);
      const node = nodes[at] ?? null;
      if (node === null || !isEffect(event) || met.has(node.key)) continue;
      met.add(node.key);
      const ms = (shown.get(node.actor) ?? 0) + (entry.setPiece?.holdMs ?? 0);
      if (ms < CAUSE_FLOOR_MS) {
        wrong.push(said(name, at, batch.fresh, SHOWN, `${node.actor} was on screen ${String(ms)} ms, under ${String(CAUSE_FLOOR_MS)}`));
      }
    }
    if (entry.beat !== undefined && entry.cause !== undefined) {
      const id = entry.cause.instanceId ?? HIDDEN_CARD;
      const had = shown.get(id) ?? 0;
      shown.clear();
      shown.set(id, had);
    }
    // An announce and its play are one showing: the play does not start the count again.
    for (const event of entry.events) for (const id of introduced(event)) if (!shown.has(id) || event.type !== "cardPlayed") shown.set(id, 0);
    for (const [id, ms] of shown) shown.set(id, ms + spanMs(entry));
    for (const event of entry.events) for (const id of leaving(event)) shown.delete(id);
  }
  return wrong;
}

const HERO = /^hero-(p1|p2)$/;

/**
 * Rule 2: each caused effect with an element of its own has a link to it from its cause, in the entry that
 * plays it; a cast has one from its caster, when the board draws the caster, to the face held up. Answers the
 * links it found too, so a fixture whose every effect is excused does not pass. Full motion only.
 */
export function effectsLinked(checked: Checked): { wrong: string[]; found: number } {
  const { name, batch, cues } = checked;
  const { nodes, indexOf } = read(checked);
  const wrong: string[] = [];
  const gone = new Set<string>();
  let found = 0;
  for (const { entry } of cues) {
    for (const event of entry.events) if (event.type === "cardPlayed") gone.add(event.formerId ?? event.instanceId).add(event.instanceId);
    const links = planCauseLinks(entry, 1);
    for (const event of entry.events) {
      const at = indexOf(event);
      const node = nodes[at] ?? null;
      if (node === null || !isEffect(event)) continue;
      // R8519001: a cast card's landing is its own move, in the entry that links its caster to its face.
      if (event.type === "summoned" && entry.cast !== undefined && entry.cause?.instanceId === event.instanceId) continue;
      let to: string | null;
      let from: string | null;
      if (event.type === "cardPlayed" && entry.cast !== undefined) {
        const hero = HERO.exec(node.actor)?.[1];
        const landed = entry.landed?.some((unit) => unit.instanceId === node.actor) === true;
        if (hero !== undefined) from = testid.hero(sideOf(entry.view, hero === "p1" ? "p1" : "p2"));
        else if (landed) from = testid.card(node.actor);
        else from = gone.has(node.actor) ? null : locateInstance(entry.view, node.actor);
        to = from === null ? null : CAUSE_FACE_TESTID;
      } else {
        to = targetFor(event, entry.view);
        from = entry.cause?.at ?? CAUSE_FACE_TESTID;
        // R8519001: nothing links a card to itself.
        if (to === entry.cause?.at || (to !== null && !isMarked(to))) to = null;
      }
      if (to === null) continue;
      // A cast's entry names the cast card: its link comes from the caster's element.
      const source = entry.cast !== undefined && event.type === "cardPlayed" ? node.actor : entry.cause?.instanceId;
      const linked = links.some((drawn) => drawn.link.to === to && drawn.link.from === from);
      if (!linked || source !== node.actor) {
        wrong.push(said(name, at, batch.fresh, LINKED, `no link from ${node.actor} to ${to}`));
      } else {
        found += 1;
      }
    }
    for (const event of entry.events) for (const id of leaving(event)) gone.add(id);
  }
  return { wrong, found };
}

/** The first event an entry at `i` or after plays: a cause beat has none of its own. */
function eventFrom(cues: readonly Cue[], i: number): GameEvent | undefined {
  return cues.slice(i).flatMap((cue) => cue.entry.events)[0];
}

/** Rule 3: at most `CAUSE_OVERLAP_MAX` entries play at once. */
export function overlapBounded(checked: Checked): string[] {
  const { name, batch, cues } = checked;
  const { indexOf } = read(checked);
  return cues.flatMap(({ entry, atMs }, i) => {
    if (entry.durationMs <= 0) return [];
    const playing = cues.slice(0, i + 1).filter((cue) => cue.atMs + cue.entry.durationMs > atMs).length;
    if (playing <= CAUSE_OVERLAP_MAX) return [];
    const event = eventFrom(cues, i);
    const at = event === undefined ? batch.fresh.length - 1 : indexOf(event);
    return [said(name, at, batch.fresh, BOUNDED, `${String(playing)} cues at once, over ${String(CAUSE_OVERLAP_MAX)}`)];
  });
}

/**
 * Rule 3, past either threshold of a long chain (counted here from the events): each beat past the
 * `CHAIN_LONG_CAUSES`-th is shorter than a whole one, and no run of repeats plays as separate entries. At
 * speed 1.
 */
export function longChainCompressed(checked: Checked): string[] {
  const { name, batch, cues } = checked;
  const { nodes, indexOf } = read(checked);
  const keys = new Set<string>();
  let effects = 0;
  batch.fresh.forEach((event, i) => {
    const node = nodes[i] ?? null;
    if (node === null || !isEffect(event)) return;
    keys.add(node.key);
    // A cast is a cause of its own: its card's.
    if (event.type === "cardPlayed") keys.add(`${event.instanceId}@${String(i)}`);
    else effects += 1;
  });
  if (keys.size <= CHAIN_LONG_CAUSES && effects <= CHAIN_LONG_EFFECTS) return [];

  const wrong: string[] = [];
  let beats = 0;
  cues.forEach(({ entry }, i) => {
    if (entry.beat === undefined) return;
    beats += 1;
    if (beats <= CHAIN_LONG_CAUSES || entry.durationMs < CAUSE_BEAT_MS) return;
    const event = eventFrom(cues, i);
    const at = event === undefined ? batch.fresh.length - 1 : indexOf(event);
    wrong.push(said(name, at, batch.fresh, BOUNDED, `beat ${String(beats)} of a long chain holds ${String(entry.durationMs)} ms, not compressed`));
  });

  const entryOf = new Map(cues.flatMap(({ entry }, i) => entry.events.map((event) => [indexOf(event), i] as const)));
  const plan = { nodes, causes: batch.causes ?? [], long: true };
  for (let at = 0; at < batch.fresh.length; at += 1) {
    const run = mergeRunAt(batch.fresh, at, plan);
    if (run === null) continue;
    const entries = new Set(Array.from({ length: run.length }, (_, k) => entryOf.get(at + k)));
    if (entries.size > 1) {
      wrong.push(said(name, at, batch.fresh, BOUNDED, `${String(run.length)} repeats of a long chain play as ${String(entries.size)} entries, not merged`));
    }
    at += run.length - 1;
  }
  return wrong;
}
