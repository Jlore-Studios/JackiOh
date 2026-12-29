// R3340000: the motion slots. At most COSMETIC_FOIL_ANIMATED_MAX faces move their foil, finish, border or art at once
// (R1295000, R2715001): a face that wants to move claims a slot when it mounts and gives it back when it unmounts or stops
// wanting one, and the slots are no longer first come first served. They go to, in order, the face under the pointer or
// holding focus (`rank.hovered`); the Mythics, the newest first; the Legendaries; then every other face, newest first, a
// face's age being fixed when that mounted face is created (`seq`), which a re-rank or a visibility pause keeps. A release
// hands its slot to the next face in the same tick. The hand and the board share the one budget. The page hidden pauses
// every face (`usePageVisible`) without making one newly visible the newest.
//
// R5389000: the same queue keeps a second limit, `MOTION_LOOP_MAX` looping decoration animations (a card's glow, marks,
// zzz, spent mark, Divine Shield, face-down breath and veil, countered bubbles, Dormant seal and Mythic hand shimmer, the
// board heroes' portrait idle, the hindered crystals). One host makes one claim that costs the `infinite` rules it runs
// (`useLoopSlot`); claims go hovered or focused first, then glowing, then the rest, the newest first in each, a claim's age
// taken again whenever what it runs changes. A claim too large for what is left is passed over for smaller ones behind it.
// A host past the limit holds its loops still where they stand (`--loop-play`, index.css) and takes a freed slot back in
// the same tick, without remounting. Faces and loops never share a slot.
//
// R5390000: the loop budget is the director's first shed (fx/shed.ts `shedLoopBudget`): `MOTION_LOOP_MAX` at full,
// `MOTION_LOOP_SHED_MAX` at the loops stage, none from the still stage on, the hovered host's loops too. A held claim keeps
// its token and age, so the loops take their old ranks back when the frames recover.
//
// Presentation only (CLAUDE.md rule 7).

import { useEffect, useRef, useState, useSyncExternalStore, type RefObject } from "react";

import type { Rarity } from "@jackioh/shared";

import { shedLevel, shedLoopBudget, shedStillsFaces, subscribeShed } from "../fx/shed.ts";
import { COSMETIC_FOIL_ANIMATED_MAX, MOTION_LOOP_MAX } from "./constants.ts";

/** R3340000: the rarities that rank ahead of the rest: a Mythic first, then a Legendary. */
export type SlotRarity = "Mythic" | "Legendary" | null;

/** R3340000: what a face ranks by: whether the pointer or focus is on it and the rarity its frame shows. */
export type SlotRank = { hovered: boolean; rarity: SlotRarity };

/** A face with no claim to rank ahead: every other face's rank. */
export const REST_RANK: SlotRank = { hovered: false, rarity: null };

/** R3340000: a card's rarity as a slot ranks it: Mythic and Legendary stand, every other rarity (and none) is the rest. */
export function slotRarityOf(rarity: Rarity | null): SlotRarity {
  return rarity === "Mythic" || rarity === "Legendary" ? rarity : null;
}

/** One face's claim: who, how it ranks and when it first asked. */
export type SlotClaim = { token: symbol; rank: SlotRank; seq: number };

/** The tiers a claim falls in, first to last: hovered, Mythic, Legendary, the rest. */
function tierOf(rank: SlotRank): number {
  if (rank.hovered) return 0;
  if (rank.rarity === "Mythic") return 1;
  if (rank.rarity === "Legendary") return 2;
  return 3;
}

/** R3340000: the tokens that hold a slot of `max`: the claims by tier, then newest first. */
export function allocate(claims: readonly SlotClaim[], max: number): Set<symbol> {
  const ordered = [...claims].sort((a, b) => tierOf(a.rank) - tierOf(b.rank) || b.seq - a.seq);
  return new Set(ordered.slice(0, max).map((claim) => claim.token));
}

/** R5389000: what a looping decoration's host ranks by: the pointer or focus on it, and whether it glows (playable or ready). */
export type LoopRank = { hovered: boolean; ready: boolean };

/** A host with no claim to rank ahead: the heroes' portraits, the mana tray, every card that neither glows nor is hovered. */
export const REST_LOOP_RANK: LoopRank = { hovered: false, ready: false };

/** One host's loop claim: who, how it ranks, its age and how many looping animations it runs. */
export type LoopClaim = { token: symbol; rank: LoopRank; seq: number; cost: number };

/** The tiers a loop claim falls in, first to last: hovered, glowing, the rest. */
function loopTierOf(rank: LoopRank): number {
  if (rank.hovered) return 0;
  return rank.ready ? 1 : 2;
}

/**
 * R5389000: the tokens whose loops run within `budget` animations: the claims by tier, then newest first, each taken while
 * its cost fits what is left; one that does not fit is passed over for smaller ones behind it.
 */
export function allocateLoops(claims: readonly LoopClaim[], budget: number): Set<symbol> {
  const ordered = [...claims].sort((a, b) => loopTierOf(a.rank) - loopTierOf(b.rank) || b.seq - a.seq);
  const moving = new Set<symbol>();
  let used = 0;
  for (const claim of ordered) {
    if (used + claim.cost > budget) continue;
    used += claim.cost;
    moving.add(claim.token);
  }
  return moving;
}

const claims = new Map<symbol, SlotClaim>();
const loopClaims = new Map<symbol, LoopClaim>();
const holders = new Set<symbol>();
const listeners = new Set<() => void>();
let counter = 0;

/** Re-runs both allocations, the loops' against the shed stage's budget, and tells the faces and the hosts only when who holds a slot changed. */
function refresh(): void {
  const next = allocate([...claims.values()], COSMETIC_FOIL_ANIMATED_MAX);
  for (const token of allocateLoops([...loopClaims.values()], shedLoopBudget(shedLevel()))) next.add(token);
  if (next.size === holders.size && [...next].every((token) => holders.has(token))) return;
  holders.clear();
  for (const token of next) holders.add(token);
  for (const listener of [...listeners]) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function nextSequence(): number {
  counter += 1;
  return counter;
}

function claim(token: symbol, rank: SlotRank, seq: number): void {
  claims.set(token, { token, rank, seq });
  refresh();
}

function release(token: symbol): void {
  claims.delete(token);
  refresh();
}

/** Moves a standing claim to `rank`, keeping its age; a face with no claim is left alone. */
function rerank(token: symbol, rank: SlotRank): void {
  const standing = claims.get(token);
  if (standing === undefined || (standing.rank.hovered === rank.hovered && standing.rank.rarity === rank.rarity)) return;
  claims.set(token, { ...standing, rank });
  refresh();
}

function claimLoop(token: symbol, rank: LoopRank, seq: number, cost: number): void {
  loopClaims.set(token, { token, rank, seq, cost });
  refresh();
}

function releaseLoop(token: symbol): void {
  loopClaims.delete(token);
  refresh();
}

/** Moves a standing loop claim to `rank`, keeping its age; a host with no claim is left alone. */
function rerankLoop(token: symbol, rank: LoopRank): void {
  const standing = loopClaims.get(token);
  if (standing === undefined || (standing.rank.hovered === rank.hovered && standing.rank.ready === rank.ready)) return;
  loopClaims.set(token, { ...standing, rank });
  refresh();
}

/** Gives a standing loop claim its new age and cost in one allocation; a host with no claim, or no change, is left alone. */
function reshapeLoop(token: symbol, seq: number, cost: number): void {
  const standing = loopClaims.get(token);
  if (standing === undefined || (standing.seq === seq && standing.cost === cost)) return;
  loopClaims.set(token, { ...standing, seq, cost });
  refresh();
}

/**
 * R3340000: whether this face holds a motion slot now: it `wanted` one (claiming when it mounts or starts to want, releasing
 * when it stops or unmounts) and its `rank` puts it among the first `COSMETIC_FOIL_ANIMATED_MAX`. Its age is assigned once
 * for this mounted face, so changes of rank and releases caused by a hidden tab or an off-screen face keep it.
 */
export function useMotionSlot(wanted: boolean, rank: SlotRank): boolean {
  const [token] = useState(() => Symbol("motion-slot"));
  const [seq] = useState(nextSequence);
  // R3351000: at shed stage 3 every face past the pointer's own holds still: the hovered face is
  // the nearest to the pointer, so it alone keeps its claim. The token and its age stay, so the
  // face reclaims its old rank when the frames recover (R3340000). #3674: it reads only whether the
  // stage stills faces, so a shed to motes or far auras, or a pointer move, re-renders no face.
  const stills = useSyncExternalStore(subscribeShed, () => shedStillsFaces(shedLevel()), () => false);
  const active = wanted && (!stills || rank.hovered);
  const standing = useRef(rank);
  useEffect(() => {
    standing.current = rank;
  });
  useEffect(() => {
    if (!active) return undefined;
    claim(token, standing.current, seq);
    return () => {
      release(token);
    };
  }, [active, token, seq]);
  useEffect(() => {
    rerank(token, { hovered: rank.hovered, rarity: rank.rarity });
  }, [token, rank.hovered, rank.rarity]);
  const holds = useSyncExternalStore(
    subscribe,
    () => holders.has(token),
    () => false,
  );
  return active && holds;
}

/**
 * R5389000: the keyframes of every looping decoration the loop budget holds. Each rule that runs one of them takes its
 * play state from `--loop-play` (loopBudget.test.tsx holds the stylesheets to it).
 */
export const MOTION_LOOP_KEYFRAMES: readonly string[] = [
  "glow-breathe-ready",
  "glow-breathe-condition",
  "fx-shield-pulse",
  "fx-hindered-glint",
  "marks-shimmer",
  "marks-crackle",
  "marks-drift",
  "marks-twinkle",
  "jk-spent-drift",
  "cf-sick-drift",
  "cf-mythic-hand-shimmer",
  "jk-facedown-breathe",
  "jk-facedown-glow",
  "jk-veil-drift",
  "countered-rise",
  "cf-dormant-pulse",
  "portrait-breathe",
  "portrait-mote",
  "face-turn",
  "face-breathe",
];

/**
 * R5389000: whether this host's looping decorations run now: it `wanted` to (claiming when it mounts or starts to want,
 * releasing when it stops or unmounts), it runs some (`cost`, its looping animations) and its claim fits among the first
 * `MOTION_LOOP_MAX` animations by `rank`. `look` names what it runs: when it changes, the claim takes a new age, so what
 * changed ranks first in its tier; a release while the tab is hidden keeps the age. R5390000: the budget is the shed
 * stage's, `MOTION_LOOP_MAX` less at the loops stage and none from the still stage on (the hovered host's loops too), so
 * a held claim stays registered with its token and age and takes its old rank back when the stage recovers; a host
 * re-renders only when the budget changes, so a pointer move or a shed to motes re-renders none.
 */
export function useLoopSlot(wanted: boolean, rank: LoopRank, cost: number, look: string): boolean {
  const [token] = useState(() => Symbol("loop-slot"));
  const active = wanted && cost > 0;
  const budget = useSyncExternalStore(subscribeShed, () => shedLoopBudget(shedLevel()), () => MOTION_LOOP_MAX);
  const seen = useRef(budget);
  useEffect(() => {
    if (seen.current === budget) return;
    seen.current = budget;
    refresh();
  }, [budget]);
  const standing = useRef(rank);
  const shape = useRef({ look, cost });
  const age = useRef<{ look: string; seq: number } | null>(null);
  useEffect(() => {
    standing.current = rank;
    shape.current = { look, cost };
  });
  useEffect(() => {
    if (!active) return undefined;
    claimLoop(token, standing.current, ageOf(age, shape.current.look), shape.current.cost);
    return () => {
      releaseLoop(token);
    };
  }, [active, token]);
  useEffect(() => {
    if (!active) return;
    reshapeLoop(token, ageOf(age, look), cost);
  }, [active, token, look, cost]);
  useEffect(() => {
    rerankLoop(token, { hovered: rank.hovered, ready: rank.ready });
  }, [token, rank.hovered, rank.ready]);
  const holds = useSyncExternalStore(
    subscribe,
    () => holders.has(token),
    () => false,
  );
  return active && holds;
}

/** The claim's age for `look`: the one it has while `look` is unchanged, else a new one, the newest. */
function ageOf(age: { current: { look: string; seq: number } | null }, look: string): number {
  if (age.current === null || age.current.look !== look) age.current = { look, seq: nextSequence() };
  return age.current.seq;
}

/**
 * R5389000: whether the pointer or focus is on the element at `ref` while `enabled`, for a loop claim's rank. Focus stays
 * while it moves inside the element. `shape` names which element the ref holds, so a new one is listened to.
 */
export function useHostEngaged(ref: RefObject<HTMLElement | null>, enabled: boolean, shape: string): boolean {
  const [engaged, setEngaged] = useState(false);
  useEffect(() => {
    const host = ref.current;
    if (!enabled || host === null) return undefined;
    let pointer = false;
    let focus = false;
    const update = (): void => {
      setEngaged(pointer || focus);
    };
    const enter = (): void => {
      pointer = true;
      update();
    };
    const leave = (): void => {
      pointer = false;
      update();
    };
    const focusIn = (): void => {
      focus = true;
      update();
    };
    const focusOut = (event: FocusEvent): void => {
      focus = event.relatedTarget instanceof Node && host.contains(event.relatedTarget);
      update();
    };
    host.addEventListener("pointerenter", enter);
    host.addEventListener("pointerleave", leave);
    host.addEventListener("focusin", focusIn);
    host.addEventListener("focusout", focusOut);
    return () => {
      host.removeEventListener("pointerenter", enter);
      host.removeEventListener("pointerleave", leave);
      host.removeEventListener("focusin", focusIn);
      host.removeEventListener("focusout", focusOut);
      setEngaged(false);
    };
  }, [ref, enabled, shape]);
  return enabled && engaged;
}

function subscribeVisibility(listener: () => void): () => void {
  document.addEventListener("visibilitychange", listener);
  return () => {
    document.removeEventListener("visibilitychange", listener);
  };
}

/** R3340000: whether the page is showing (not a hidden tab); true where there is no document to ask. */
export function usePageVisible(): boolean {
  return useSyncExternalStore(
    subscribeVisibility,
    () => document.visibilityState !== "hidden",
    () => true,
  );
}

/** Test seam: drops every claim (the loops' too), every holder and every listener. */
export function resetMotionSlotsForTests(): void {
  claims.clear();
  loopClaims.clear();
  holders.clear();
  listeners.clear();
  counter = 0;
}
