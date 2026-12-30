// How a fight's damage is told once its last blow has landed (#9952, R9952001): each survivor's stars and the winner's
// tavern's, the count they gather into, the round's cap, and the blow. Every number is the host's own (R9261001).
//
// In: the fight's result and parts, the board's last view, and the time there is.
// Out: where the stars stand, in what order they are counted, and when each part of it comes.

import type { BgDamageParts, BgFightView } from "@jackioh/run";
import type { PlayerView, Row } from "@jackioh/shared";

import { scaleForSpeed } from "../../game/animations.ts";
import type { Side } from "../../game/contract.ts";
import { FINALE_MS } from "../config.ts";

/** Stars that stand somewhere: on a survivor's zone, or on the winner's hero, which has none. */
export type Mark = { tier: number; zone?: { row: Row; lane: number } };

export const sideOfPlayer = ({ you }: PlayerView, player: PlayerView["viewer"]): Side => (you.player === player ? "you" : "opponent");

/** The winner's tavern, then each survivor in the result's order. */
export function marksOf({ result, parts }: BgFightView, last: PlayerView): Mark[] {
  // R10317003: nothing adds up against a ghost, which takes nothing.
  if (parts === undefined || endingOf({ result }, parts.left) === "ghost" || result.winner === "draw") return [];
  const side = last[sideOfPlayer(last, result.winner)];
  const lanes = result.survivors[result.winner].map(({ lane }) => lane);
  const marks = parts.survivors.map((tier, index): Mark => {
    const lane = lanes[index] ?? 0;
    // Two in one lane are a Unit and the one behind it, in that order.
    const behind = lanes.indexOf(lane) < index || side.units[lane - 1] == null;
    return { tier, zone: { row: behind ? "backrow" : "units", lane } };
  });
  return [{ tier: parts.tier }, ...marks];
}

/** One star: whose it is, and whether the round's cap keeps it out of the damage. */
export type Star = { mark: number; spent: boolean };

/** Every star in the order it is counted, one from each mark in turn. */
export function starsOf(marks: readonly Mark[], damage: number): Star[] {
  const most = Math.max(0, ...marks.map(({ tier }) => tier));
  const order = Array.from({ length: most }, (_, turn) => marks.flatMap(({ tier }, mark) => (tier > turn ? [mark] : []))).flat();
  return order.map((mark, index) => ({ mark, spent: index >= damage }));
}

export type Ending = "tie" | "hit" | "ghost" | "out";

/** `left` is not said of a ghost, which takes nothing (R9261001). */
export function endingOf({ result }: Pick<BgFightView, "result">, left: BgDamageParts["left"]): Ending {
  if (result.winner === "draw") return "tie";
  if (left === undefined) return "ghost";
  return left.health <= 0 ? "out" : "hit";
}

export type Beats = {
  /** When the first mark shows, and from each to the next. */
  marks: number;
  mark: number;
  /** When the first star leaves, from each to the next, and how long one flies. */
  gather: number;
  star: number;
  fly: number;
  /** When the cap comes down, if there is one. */
  cap: number | null;
  /** When the number draws back, when it flies, and when it lands. */
  draw: number;
  throw: number;
  hit: number;
  /** When all of it is told. */
  done: number;
};

type Told = { ending: Ending; marks: number; stars: readonly Star[] };

/** Before the effects speed and with time to spare. */
function planned({ ending, marks, stars }: Told): Beats {
  const { hold, mark, stay, fly, star, stars: stream, cap, draw, throw: thrown, hit, out, tie } = FINALE_MS;
  if (ending === "tie" || ending === "ghost") return { marks: hold, mark, gather: hold, star: 0, fly, cap: null, draw: hold, throw: hold, hit: hold, done: hold + tie };
  const gather = hold + marks * mark + stay;
  const step = Math.min(star, stream / Math.max(1, stars.length - 1));
  const arrives = (index: number): number => gather + fly + index * step;
  const counted = stars.findIndex(({ spent }) => spent);
  const capped = counted < 0 ? null : arrives(counted);
  const drawn = Math.max(arrives(stars.length - 1), capped === null ? 0 : capped + cap);
  const landed = drawn + draw + thrown;
  return { marks: hold, mark, gather, star: step, fly, cap: capped, draw: drawn, throw: drawn + draw, hit: landed, done: landed + (ending === "out" ? out : hit) };
}

/** The same, at the player's effects speed and within `given`. */
export function beatsOf(told: Told, given: number, speed: number): Beats {
  const beats = planned(told);
  const share = Math.min(1, scaleForSpeed(beats.done, speed) / beats.done, Math.max(0, given) / beats.done);
  return Object.fromEntries(Object.entries(beats).map(([name, ms]) => [name, ms === null ? null : ms * share])) as Beats;
}
