// The bartender at work: one remark at a time, never one twice in a game, behind the cards on the mode's floor
// (R9954001). What they say is drawn beside them whether or not it is heard.

import type { BgView } from "@jackioh/run";

import { getAudioEngine } from "../../audio/engine.ts";
import type { AudioScope, VoiceKey } from "../../audio/types.ts";
import type { VoiceFloor } from "../../audio/voiceFloor.ts";
import { createRng } from "../../fx/rng.ts";
import type { ShopEvent } from "../shop/events.ts";
import { FLOOR } from "../sound/config.ts";
import { cardPool, type Book, type Said, type Words } from "./book.ts";
import { BREATH_MS, BUBBLE_MIN_MS, BUBBLE_TRAIL_MS, CHATTER_GAP_MS, PRESSING_WAIT_MS, RUN_OF_PLAYS_MS, UNRECORDED_MS } from "./config.ts";
import { bartenderQuiet } from "./quiet.ts";
import { farewell, newTold, remarksOn, type Moment, type Remark } from "./remarks.ts";

export type Keeper = {
  /** They have their lines: from now on they speak, first of what they missed a moment ago. */
  begin: (book: Book) => void;
  hear: (event: ShopEvent, view: BgView) => void;
  /** Every view, whatever its phase. While the viewer watches another player they say nothing, and keep the farewell. */
  see: (view: BgView, watching?: boolean) => void;
  /** Stops mid-word: the table is gone, or they were quieted. */
  hush: () => void;
  /** What the bubble says now. */
  saying: () => Words | null;
  subscribe: (listener: () => void) => () => void;
};

/** Kept a line ahead, since a word on these comes at once. The rest are fetched as they are said. */
const FETCHED_AHEAD: readonly Moment[] = ["open", "tier", "triple", "play", "won", "lost"];

type Waiting = { remark: Remark; withdraw: () => void };

function shuffled<T>(from: readonly T[], roll: () => number): T[] {
  const out = [...from];
  for (let at = out.length - 1; at > 0; at -= 1) {
    const other = Math.floor(roll() * (at + 1));
    [out[at], out[other]] = [out[other] as T, out[at] as T];
  }
  return out;
}

export function createKeeper(floor: VoiceFloor, seed: number): Keeper {
  const roll = createRng(seed);
  const told = newTold();
  const listeners = new Set<() => void>();
  let who = "";
  /** What is left to say of each moment, in the order it will be said. */
  let left: Map<string, Said[]> | null = null;
  let missed: { event: ShopEvent; view: BgView; at: number } | null = null;
  let out: AudioScope | null = null;
  let waiting: Waiting | null = null;
  let bubble: Words | null = null;
  let bubbleTimer: ReturnType<typeof setTimeout> | null = null;
  let spokenUntil = -Infinity;
  let lastPlay = -Infinity;
  /** The viewer's place, once they are done watching the others. */
  let place: number | null | undefined;

  const now = (): number => performance.now();
  const nextOf = (pool: string): Said | undefined => left?.get(pool)?.[0];

  /** `ms` null: until something else is said. */
  function draw(words: Words | null, ms: number | null = null): void {
    if (bubbleTimer !== null) clearTimeout(bubbleTimer);
    bubbleTimer =
      ms === null
        ? null
        : setTimeout(() => {
            draw(null);
          }, ms);
    if (bubble === words) return;
    bubble = words;
    for (const listener of [...listeners]) listener();
  }

  function hush(): void {
    waiting?.withdraw();
    waiting = null;
    out?.close();
    out = null;
    spokenUntil = Math.min(spokenUntil, now());
    draw(null);
  }

  function fetchNext(pools: Iterable<string>): void {
    const keys = [...pools].flatMap((pool) => nextOf(pool)?.line ?? []).map((line): VoiceKey => `${who}-${line}`);
    if (keys.length > 0 && !bartenderQuiet.read()) getAudioEngine().preloadVoices(keys);
  }

  function say(pool: string, said: Said, stays: boolean): boolean {
    left?.get(pool)?.shift();
    const ms = said.ms ?? UNRECORDED_MS;
    out ??= getAudioEngine().scope();
    const heard = out.playVoice(who, said.line, BREATH_MS, FLOOR.bartender);
    spokenUntil = now() + BREATH_MS + ms;
    draw(said.words, stays ? null : Math.max(BREATH_MS + ms + BUBBLE_TRAIL_MS, BUBBLE_MIN_MS));
    fetchNext([pool]);
    return heard;
  }

  /** Has the remark wait its turn: for their own last word first, then for the cards. */
  function ask(remark: Remark): void {
    const pool = remark.pools.find((name) => nextOf(name) !== undefined);
    if (pool === undefined) return;
    waiting?.withdraw();
    const done = (): void => {
      waiting = null;
    };
    const after = Math.max(remark.afterMs ?? 0, spokenUntil - now());
    let withdraw = (): void => {};
    const timer = setTimeout(() => {
      withdraw = floor.ask({
        priority: FLOOR.bartender,
        waitMs: remark.waitMs,
        speak: () => {
          done();
          const said = nextOf(pool);
          return said !== undefined && say(pool, said, remark.stays === true);
        },
        missed: done,
      });
    }, after);
    waiting = {
      remark,
      withdraw: () => {
        clearTimeout(timer);
        withdraw();
      },
    };
  }

  function offer(remark: Remark): boolean {
    if (roll() >= remark.chance) return false;
    if (!remark.pressing) {
      if (waiting?.remark.pressing === true || now() - spokenUntil < CHATTER_GAP_MS) return true;
    } else if (spokenUntil - now() > remark.waitMs) return true;
    ask(remark);
    return true;
  }

  function hear(event: ShopEvent, view: BgView): void {
    if (left === null) {
      if (event.type === "open") missed = { event, view, at: now() };
      return;
    }
    // What they were about to say is of something else by now.
    if (waiting !== null && !waiting.remark.pressing && event.type !== "buy") {
      waiting.withdraw();
      waiting = null;
    }
    const run = event.type === "play" && now() - lastPlay < RUN_OF_PLAYS_MS;
    if (event.type === "play") lastPlay = now();
    if (bartenderQuiet.read()) return;
    const mind = { hasLine: (pool: string) => nextOf(pool) !== undefined, roll };
    const remarks = remarksOn(event, view, told, mind);
    if (run) return;
    remarks.some(offer);
  }

  return {
    begin(book) {
      who = book.who;
      left = new Map([...book.pools].map(([pool, lines]) => [pool, shuffled(lines, roll)]));
      const recorded = [...book.pools.values()].flat().flatMap(({ line, url }): [VoiceKey, string][] => (url === null ? [] : [[`${who}-${line}`, url]]));
      getAudioEngine().addVoices(new Map(recorded));
      fetchNext(FETCHED_AHEAD);
      const early = missed;
      missed = null;
      if (early !== null && now() - early.at < PRESSING_WAIT_MS) hear(early.event, early.view);
    },
    hear,
    see(view, watching = false) {
      const before = place;
      place = watching ? null : (view.seats[view.seat]?.place ?? null);
      // The view with the place comes before the first one watched, so a farewell may have begun.
      if (watching || (place === null && view.phase !== "shop")) hush();
      if (view.phase === "shop") fetchNext(view.own.hand.flatMap(({ id }) => (id === undefined ? [] : [cardPool(id)])));
      // A page opened on a game already over had its farewell.
      if (place === null || before !== null || bartenderQuiet.read()) return;
      hush();
      ask(farewell(place));
    },
    hush,
    saying: () => bubble,
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
