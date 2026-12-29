// R10019000 against the real engine (WebAssembly) and its `viewFor`: the pop-up of a Heroic card's
// ability, on both seats, one at a time when Mighty. Each seat is fed as Game feeds it: the showcase takes
// the new view, then the runner plays the view's new events against the view before.

import { CATALOG } from "@jackioh/cards";
import type { Action, ActionBody, CardDef, GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { devDeck, realPort } from "../../audio/test/realGame.ts";
import { resetFxSettingsForTests } from "../../fx/settings.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { withCatalog } from "../../test/board.tsx";
import { baseView, unit, withEvents } from "../../test/fixtures.ts";
import { createAnimationQueue, newEventsSince, type AnimationQueue } from "../animations.ts";
import { lookupFromDefs } from "../catalog.ts";
import cardModes from "../cardModes.json";
import CardShowcase from "./CardShowcase.tsx";
import { showcaseTestid as T } from "./constants.ts";
import { heroicCueOf, heroicWordsOf, type HeroicCue } from "./heroic.ts";

const SEATS = ["p1", "p2"] as const;
/** VG #96.1 The Last Hero: a normal play names one option; its Radiant face is always Mighty. */
const LAST_HERO = "vainglorious-096-1";
const MIGHTY_KEY = "mighty";
/** More than the setup's mulligans and prompts, or a play's prompts, ever take. */
const STEPS_MAX = 40;
/** The step a test samples the screen at, and the most steps a play's pop-ups take. */
const SAMPLE_MS = 100;
const SAMPLES_MAX = 600;

const port = realPort();
const lookup = lookupFromDefs(CATALOG);
const modes = cardModes as unknown as Record<string, { base?: string[][]; radiant?: string[][] }>;

type Step = { p1: PlayerView; p2: PlayerView };

/** A sandbox game at p1's main phase, where `card` is put in p1's hand. */
function game(seed: string, defId: string, radiant: boolean) {
  const cheap = devDeck("cheap20");
  let state = port.beginGame(port.createGame({ seed, decks: [cheap, cheap], sandbox: true } as Parameters<typeof port.createGame>[0])).state;
  let nonce = 0;
  const raw = (player: PlayerId, body: ActionBody): void => {
    nonce += 1;
    const result = port.reduce(state, { ...body, playerId: player, nonce: `r10019000-${String(nonce)}` } as Action);
    if (result.error !== undefined) throw new Error(`${player} ${body.type}: ${result.error}`);
    state = result.state;
  };
  const actor = (): PlayerId | undefined => SEATS.find((p) => port.legalActions(state, p).some((a) => a.type !== "concede" && a.type !== "offerDraw"));
  for (let step = 0; step < STEPS_MAX; step += 1) {
    const view = port.viewFor(state, "p1");
    if (view.active === "p1" && view.phase === "main" && view.pending === null) break;
    const who = actor();
    if (who === undefined) break;
    const legal = port.legalActions(state, who);
    const hand = port.viewFor(state, who).you.hand;
    if (legal.some((a) => a.type === "mulligan")) raw(who, { type: "mulligan", keep: Array.isArray(hand) ? hand.map((c) => c.instanceId) : [] });
    else raw(who, legal.find((a) => a.type === "answer") ?? { type: "endTurn" });
  }
  const sandbox = (op: unknown): void => raw("p1", { type: "sandbox", op } as unknown as ActionBody);
  sandbox({ kind: "setMana", player: "p1", current: 10, max: 10 });
  sandbox({ kind: "spawn", player: "p1", defId, to: { zone: "hand" }, ...(radiant ? { radiant: true } : {}) });
  const views = (): Step => ({ p1: port.viewFor(state, "p1"), p2: port.viewFor(state, "p2") });
  const hand = port.viewFor(state, "p1").you.hand;
  const card = Array.isArray(hand) ? hand.find((c) => c.defId === defId) : undefined;
  if (card === undefined) throw new Error(`${defId} is not in hand`);
  const before = views();
  /** The play that names `option` alone (normal) or Mighty, then the first answer to every prompt. */
  const play = (option: string): Step[] => {
    const action = port
      .legalActions(state, "p1")
      .find((a) => a.type === "play" && a.instanceId === card.instanceId && a.modes?.includes(option) === true);
    if (action === undefined) throw new Error(`no play naming ${option}`);
    raw("p1", action);
    const out = [views()];
    for (let step = 0; step < STEPS_MAX && port.viewFor(state, "p1").pending !== null; step += 1) {
      const answer = port.legalActions(state, "p1").find((a) => a.type === "answer");
      if (answer === undefined) break;
      raw("p1", answer);
      out.push(views());
    }
    return out;
  };
  return { id: card.instanceId, before, play };
}

type Seen = { seq: string; option: string; card: string; ability: string; words: string; mighty: boolean; still: boolean };

function onScreen(): Seen[] {
  return screen.queryAllByTestId(T.heroic).map((popup) => ({
    seq: popup.getAttribute("data-seq") ?? "",
    option: popup.getAttribute("data-option") ?? "",
    card: popup.querySelector(`[data-testid="${T.heroicCard}"]`)?.textContent ?? "",
    ability: popup.querySelector(`[data-testid="${T.heroicAbility}"]`)?.textContent ?? "",
    words: popup.querySelector(`[data-testid="${T.heroicWords}"]`)?.textContent ?? "",
    mighty: popup.querySelector(`[data-testid="${T.heroicMighty}"]`) !== null,
    still: popup.getAttribute("data-showcase") === "heroic",
  }));
}

type Watched = {
  popups: Seen[];
  /** What the runner started, in order: a pop-up's option, else the event types of an effect entry. */
  started: string[];
};

/** Feeds one seat its views and samples its screen until the runner and the pop-ups are done. */
function watch(seat: PlayerId, before: PlayerView, steps: readonly PlayerView[], queue: AnimationQueue = createAnimationQueue()): Watched {
  const started: string[] = [];
  queue.subscribeSignals((signal) => {
    if (signal.kind !== "start" && signal.kind !== "still") return;
    const event = signal.entry.events[0];
    started.push(signal.entry.heroic === true && event?.type === "heroicOption" ? `popup:${event.option}` : (event?.type ?? ""));
  });
  const tree = (view: PlayerView) => withCatalog(<CardShowcase view={view} queue={queue} />);
  const utils = render(tree(before));
  let prior = before;
  const popups: Seen[] = [];
  const sample = (): void => {
    const now = onScreen();
    expect(now.length, `${seat} shows one pop-up at a time`).toBeLessThanOrEqual(1);
    const [popup] = now;
    if (popup !== undefined && popups.at(-1)?.seq !== popup.seq) popups.push(popup);
  };
  for (const next of steps) {
    const fresh = newEventsSince(prior.events, next.events);
    utils.rerender(tree(next));
    act(() => queue.enqueue(fresh, prior));
    prior = next;
    for (let i = 0; i < SAMPLES_MAX; i += 1) {
      sample();
      if (queue.idle() && onScreen().length === 0) break;
      act(() => {
        vi.advanceTimersByTime(SAMPLE_MS);
      });
    }
  }
  utils.unmount();
  return { popups, started };
}

beforeEach(() => {
  vi.useFakeTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetFxSettingsForTests();
  resetLocaleForTests();
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("R10019000 the Heroic pop-up", () => {
  const options = (modes[LAST_HERO]?.base?.[0] ?? []).filter((key) => key !== MIGHTY_KEY);

  it("R10019000 a normal play pops up once, with the card, the ability and its words, on both seats", () => {
    const option = options[0] ?? "";
    const played = game("r10019000-normal", LAST_HERO, false);
    const steps = played.play(option);
    const expected = heroicWordsOf(lookup, played.before.p1, { instanceId: played.id, defId: LAST_HERO, player: "p1", option, mighty: false, radiant: false, rotor: false }, "en");
    for (const seat of SEATS) {
      const { popups } = watch(seat, played.before[seat], steps.map((step) => step[seat]));
      expect(popups.map((popup) => popup.option), seat).toEqual([option]);
      expect(popups[0], seat).toMatchObject({
        card: CATALOG[LAST_HERO]?.name,
        ability: expected?.abilityName,
        words: expected?.words,
        mighty: false,
        still: false,
      });
      expect(expected?.words.length).toBeGreaterThan(0);
      cleanup();
    }
  });

  it("R10019000 a Mighty play pops up each ability in order, marked Mighty, each gone before the next", () => {
    const played = game("r10019000-mighty", LAST_HERO, true);
    const steps = played.play(MIGHTY_KEY);
    const radiantOptions = (modes[LAST_HERO]?.radiant?.[0] ?? []).filter((key) => key !== MIGHTY_KEY);
    for (const seat of SEATS) {
      const { popups, started } = watch(seat, played.before[seat], steps.map((step) => step[seat]));
      expect(popups.map((popup) => popup.option), seat).toEqual(radiantOptions);
      expect(popups.every((popup) => popup.mighty), seat).toBe(true);
      expect(new Set(popups.map((popup) => popup.words)).size, seat).toBe(radiantOptions.length);
      // Each pop-up's entry starts before that ability's effects: the cues are in order among the entries.
      expect(started.filter((entry) => entry.startsWith("popup:")), seat).toEqual(radiantOptions.map((key) => `popup:${key}`));
      cleanup();
    }
  });

  it("R10019000 under reduced motion a Mighty play's four pop-ups show one after another", () => {
    writeSettings({ reduceMotion: true });
    const played = game("r10019000-still", LAST_HERO, true);
    const steps = played.play(MIGHTY_KEY);
    const { popups } = watch("p2", played.before.p2, steps.map((step) => step.p2));
    expect(popups.map((popup) => popup.option)).toEqual((modes[LAST_HERO]?.radiant?.[0] ?? []).filter((key) => key !== MIGHTY_KEY));
    expect(popups.every((popup) => popup.still)).toBe(true);
  });

  it("R10019000 a hotseat hand-over shows the arriving seat its unseen pop-ups one at a time", () => {
    const turn: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
    const cue = (option: string): GameEvent => ({ type: "heroicOption", player: "p2", instanceId: "h1", defId: LAST_HERO, option });
    const mine = withEvents(baseView(), [turn]);
    const theirs = withEvents({ ...baseView(), viewer: "p2" }, [turn]);
    const queue = createAnimationQueue();
    const tree = (view: PlayerView) => withCatalog(<CardShowcase view={view} queue={queue} />);
    const utils = render(tree(mine));
    utils.rerender(tree(theirs));
    utils.rerender(tree(withEvents(mine, [turn, cue(options[0] ?? ""), cue(options[1] ?? "")])));
    expect(onScreen().map((popup) => popup.option)).toEqual([options[0]]);
    // A press takes down the one up, and the next follows.
    act(() => {
      window.dispatchEvent(new Event("pointerdown"));
    });
    expect(onScreen().map((popup) => popup.option)).toEqual([options[1]]);
    act(() => {
      vi.advanceTimersByTime(SAMPLE_MS * SAMPLES_MAX);
    });
    expect(onScreen()).toEqual([]);
  });

  it("R10019000 two identical cues pop up twice", () => {
    const cue: GameEvent = { type: "heroicOption", player: "p2", instanceId: "h1", defId: LAST_HERO, option: options[0] ?? "" };
    const before = withEvents(baseView(), []);
    const { popups } = watch("p1", before, [withEvents(baseView(), [cue, { ...cue }])]);
    expect(popups.map((popup) => popup.option)).toEqual([options[0], options[0]]);
  });

  it("R10019000 a granted Activate pops up, a rotated pile as Iron Mandate", () => {
    const holder = unit("p2", { instanceId: "y1", defId: "vainglorious-069", heroic: { options: ["wolfsMaw"] } });
    const view = baseView();
    view.opponent.units[0] = holder;
    const activated = (instanceId: string, defId: string, ability: string): GameEvent => ({ type: "activated", player: "p2", instanceId, defId, ability });
    const granted = watch("p1", withEvents(view, []), [withEvents(view, [activated("y1", "vainglorious-069", "wolfsMaw")])]);
    expect(granted.popups.map((popup) => [popup.card, popup.ability, popup.mighty])).toEqual([["Yates", "Wolf's Maw", false]]);
    cleanup();
    const rotor = unit("p2", { instanceId: "r1", defId: "core-004" });
    const piled = baseView();
    piled.opponent.units[0] = rotor;
    const rotated = watch("p1", withEvents(piled, []), [withEvents(piled, [activated("r1", "core-004", "rotatePile")])]);
    expect(rotated.popups.map((popup) => [popup.card, popup.ability])).toEqual([[CATALOG["core-004"]?.name, "Iron Mandate"]]);
  });

  it("R10019000 a cast Heroic card and a Fused one name their ability, and a hidden card shows nothing", () => {
    const view = baseView();
    const cue = (instanceId: string, defId: string): HeroicCue | null =>
      heroicCueOf({ type: "heroicOption", player: "p2", instanceId, defId, option: options[0] ?? "" }, view, view);
    // A cast card is nowhere on the board when its cue plays: its face is its definition's.
    const cast = cue("gone", LAST_HERO);
    expect(cast).not.toBeNull();
    expect(cast === null ? null : heroicWordsOf(lookup, view, cast, "en")?.words.length).toBeGreaterThan(0);
    // A Fused card: the option is one of its ingredients'.
    const host = CATALOG["core-004"] as CardDef;
    const fused: CardDef = { ...host, id: "fused-x", name: "Fused", ingredients: [{ defId: "core-004" }, { defId: LAST_HERO }] };
    const fusedView = { ...view, defs: { "fused-x": fused } };
    const fusedCue = heroicCueOf({ type: "heroicOption", player: "p2", instanceId: "f1", defId: "fused-x", option: options[0] ?? "" }, fusedView, fusedView);
    expect(fusedCue === null ? null : heroicWordsOf(lookup, fusedView, fusedCue, "en")).toMatchObject({ cardName: "Fused" });
    expect(cue("hidden", "hidden")).toBeNull();
    const unknown = cue("g1", "core-004");
    expect(unknown === null ? null : heroicWordsOf(lookup, view, unknown, "en"), "no raw key").toBeNull();
  });

  it("R10019000 every Heroic card's every option has a name and words, base and Radiant", async () => {
    const heroes = Object.values(CATALOG).filter((def) => def.base.text.split("\n").some((line) => line.startsWith("Heroic: ")));
    expect(heroes.length).toBeGreaterThan(0);
    const view = baseView();
    for (const locale of ["en", "zh-CN"] as const) {
      if (locale === "zh-CN") await setLocale(locale);
      for (const def of heroes) {
        for (const radiant of [false, true]) {
          const keys = (modes[def.id]?.[radiant ? "radiant" : "base"]?.[0] ?? []).filter((key) => key !== MIGHTY_KEY);
          expect(keys.length, `${def.id} has options`).toBeGreaterThan(0);
          for (const option of keys) {
            const said = heroicWordsOf(lookup, view, { instanceId: "x", defId: def.id, player: "p1", option, mighty: false, radiant, rotor: false }, locale);
            const at = `${def.id} ${radiant ? "radiant" : "base"} ${option} ${locale}`;
            expect(said?.cardName, at).toBeTruthy();
            expect(said?.abilityName, at).toBeTruthy();
            expect(said?.words, at).toBeTruthy();
            expect(`${said?.cardName ?? ""}${said?.abilityName ?? ""}${said?.words ?? ""}`, at).not.toContain("{");
          }
        }
      }
    }
  });
});
