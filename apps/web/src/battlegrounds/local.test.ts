// The local game: the lobby's host in the browser, on the real module.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { BgAction } from "@jackioh/run";

import { WATCH_ROUND_MS } from "./config.ts";
import { battlegrounds } from "../wasm/index.ts";
import { LOCAL_BOT_STRENGTHS } from "./config.ts";
import { bgConstants, bgContent } from "./content.ts";
import { createLocalGame } from "./local.ts";
import type { BgStore } from "./store.ts";

function game(skip?: number): BgStore {
  let salts = 0;
  const store = createLocalGame({
    seed: "local",
    salt: () => String((salts += 1)),
    names: ["You", "Two", "Three", "Four"],
    skip,
  });
  store.subscribe(() => undefined);
  return store;
}

const view = (store: BgStore) => store.table().view;

/** The first whose power is used, not always on: such a one can change a price. */
function pickHero(store: BgStore): void {
  const id = view(store).own.heroOffer.find((hero) => bgContent().heroes[hero]?.power.passives === undefined);
  store.act({ type: "pickHero", id: id ?? "" });
}

const ready = (store: BgStore): BgAction => ({ type: "ready", round: view(store).round, phase: view(store).phase });

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("the local game", () => {
  it("R9250001 names its bots' strengths as the rules do, from 1 to the strongest", () => {
    const answer = (bot: number): string => battlegrounds({ create: { setup: { seed: "local", seats: [{ name: "You" }, { name: "Two", bot }] } } }).answer;
    const strongest = bgConstants().botStrengths;
    expect([...LOCAL_BOT_STRENGTHS, 1, strongest].map(answer)).not.toContain("refused");
    expect([0, strongest + 1].map(answer)).toEqual(["refused", "refused"]);
  });

  it("opens on four heroes, and the first shop follows the pick", () => {
    const store = game();
    expect(view(store)).toMatchObject({ phase: "hero", round: 0 });
    expect(view(store).own.heroOffer).toHaveLength(4);
    pickHero(store);
    expect(view(store)).toMatchObject({ phase: "shop", round: 1 });
    expect(view(store).own.shop.units.length).toBeGreaterThan(0);
  });

  it("keeps a refusal's words until something is done, and counts the same one twice", () => {
    const store = game();
    pickHero(store);
    const before = view(store);
    store.act({ type: "tierUp", tier: 2 });
    const first = store.table().refusal;
    expect(first?.text).toMatch(/^Not enough gold/u);
    expect(view(store)).toBe(before);
    store.act({ type: "tierUp", tier: 2 });
    expect(store.table().refusal?.count).not.toBe(first?.count);
    store.act({ type: "freeze", on: true });
    expect(store.table().refusal).toBeNull();
    expect(view(store).own.shop.frozen).toBe(true);
  });

  it("fights once the shop is ready, and waits for the person before the next one", () => {
    const store = game();
    pickHero(store);
    store.act(ready(store));
    expect(view(store).phase).toBe("combat");
    expect(store.table()).toMatchObject({ deadline: null, fight: { result: { hash: expect.any(String) as string } } });
    vi.advanceTimersByTime(600_000);
    expect(view(store).phase).toBe("combat");
    store.next();
    expect(view(store)).toMatchObject({ phase: "shop", round: 2 });
  });

  it("ends the shop when its clock runs out", () => {
    const store = game();
    pickHero(store);
    const { seconds } = view(store);
    expect(store.table().deadline).toBe(performance.now() + seconds * 1000);
    vi.advanceTimersByTime(seconds * 1000 - 1);
    expect(view(store).phase).toBe("shop");
    vi.advanceTimersByTime(1);
    expect(view(store).phase).toBe("combat");
  });

  it("waits for the person past the end of its clock, when asked to", () => {
    let salts = 0;
    const store = createLocalGame({ seed: "local", salt: () => String((salts += 1)), names: ["You", "Two"], waits: true });
    store.subscribe(() => undefined);
    pickHero(store);
    expect(store.table().deadline).toBe(performance.now() + view(store).seconds * 1000);
    vi.advanceTimersByTime(600_000);
    expect(view(store)).toMatchObject({ phase: "shop", round: 1 });
    store.act(ready(store));
    expect(view(store).phase).toBe("combat");
  });

  it("runs no clock with no screen to see it", () => {
    let salts = 0;
    const store = createLocalGame({ seed: "local", salt: () => String((salts += 1)), names: ["You", "Two"] });
    const leave = store.subscribe(() => undefined);
    leave();
    vi.advanceTimersByTime(600_000);
    expect(view(store).phase).toBe("hero");
  });

  it("starts at a later shop, the person's to play from there", () => {
    const store = game(5);
    expect(view(store)).toMatchObject({ phase: "shop", round: 5 });
    expect(view(store).own.ready).toBe(false);
    expect(view(store).own.board.some((unit) => unit !== null)).toBe(true);
  });

  it("plays to the person's place", () => {
    const store = game();
    pickHero(store);
    for (let steps = 0; steps < 200 && view(store).seats[0]?.place == null; steps += 1) {
      if (view(store).phase === "combat") store.next();
      else {
        const { offer } = view(store).own;
        if (offer !== null) store.act({ type: "pickAugment", id: offer.options[0] ?? "" });
        store.act(ready(store));
      }
    }
    expect(view(store).seats[0]?.place).toBeGreaterThan(1);
    expect(store.table().deadline).toBeNull();
  });

  it("plays on to the last place once the person is out, a round at a time while a screen is there", () => {
    let salts = 0;
    const store = createLocalGame({ seed: "local", salt: () => String((salts += 1)), names: ["You", "Two", "Three", "Four"] });
    let leave = store.subscribe(() => undefined);
    pickHero(store);
    for (let steps = 0; steps < 200 && view(store).seats[0]?.place == null; steps += 1) {
      if (view(store).phase === "combat") store.next();
      else store.act(ready(store));
    }
    const { round } = view(store);
    expect(view(store).phase).toBe("shop");
    leave();
    vi.advanceTimersByTime(WATCH_ROUND_MS * 10);
    expect(view(store).round).toBe(round);

    leave = store.subscribe(() => undefined);
    vi.advanceTimersByTime(WATCH_ROUND_MS - 1);
    expect(view(store).round).toBe(round);
    vi.advanceTimersByTime(1);
    expect(view(store).phase === "over" ? round + 1 : view(store).round).toBe(round + 1);
    vi.advanceTimersByTime(WATCH_ROUND_MS * 40);
    expect(view(store).phase).toBe("over");
    expect(view(store).seats.map((seat) => seat.place).sort()).toEqual([1, 2, 3, 4]);
    expect(view(store).seats.every((seat) => seat.finish !== undefined)).toBe(true);
    leave();
  });
});
