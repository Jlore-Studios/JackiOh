// Cosmetic QA: R433, R500, R435, R438, R434, R504, R439, R506, R432, R505, R502, R437 and R436.
// Rendered text must have no raw placeholders (B3.4 rule 5) or retired cost and zone terms (R432, R373).

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { CATALOG } from "@jackioh/cards";
import type { CardView, GameEvent, LibraryView, ModifierView, PlayerView, UnitView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { MATCH_CEILING_MS, TURN_CLOCK_STEP_SECONDS } from "@jackioh/server-config";
import { setAudioEngineForTests } from "../audio/engine.ts";
import type { AudioEngine } from "../audio/types.ts";
import { resetAudioSettingsForTests } from "../audio/settings.ts";
import { marksTestid } from "../cards/CardMarks.tsx";
import { SHORT_REMINDERS } from "./faceData.ts";
import { CardDetail } from "../cards/inspect/CardDetail.tsx";
import { INSPECT_GLOSSARY, INSPECT_LIST_CARD, INSPECT_LIST_SHEET } from "../cards/inspect/testids.ts";
import { closeInspect, costPhrase, faceDownLabel } from "../cards/index.ts";
import { MARK_PALETTES, MARK_WORDS } from "../cards/marks.ts";
import { FX_CARD_TABLE } from "../fx/cards/tables.ts";
import { CHAOS_CORE, chaosNames } from "../fx/chaos.ts";
import { FX_SPEED_MAX, FX_SPEED_MIN, FX_SPEED_STEP } from "../fx/constants.ts";
import { HINDERED_ATTR } from "../fx/manaMarks.ts";
import { getFxSettings, resetFxSettingsForTests } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import Clock, { type ClockFrame } from "../game/Clock.tsx";
import { TURN_CLOCK_FINAL_MS } from "../game/clockConstants.ts";
import { testid } from "../game/contract.ts";
import ManaCurve from "../game/deckbuilder/ManaCurve.tsx";
import { poolCardLabel } from "../game/deckbuilder/PoolGrid.tsx";
import Game from "../game/Game.tsx";
import { HAND_EMPTY_TEXT, handEmptyTestid } from "../game/Hand.tsx";
import Log from "../game/Log.tsx";
import { revealTestid } from "../game/reveal.ts";
import CardShowcase from "../game/showcase/CardShowcase.tsx";
import { CAST_ON_DRAW_TEXT, CHAOS_TEXT, showcaseHoldMs, showcaseTestid } from "../game/showcase/constants.ts";
import {
  dequeue,
  enqueue,
  getCollection,
  getDecks,
  getMe,
  getOwnRank,
  getPopulation,
  type DecksResponse,
  type SavedDeck,
} from "../net/api.ts";
import PlayRoute, { MODE_LABEL, playModeTestid, playTestid } from "../routes/play.tsx";
import { SettingsPanel, __resetSettingsForTests, writeSettings } from "../settings/index.ts";
import { DECK_SIZE } from "@jackioh/engine/config";
import { DECK_NAME_MAX_LENGTH, MAX_SAVED_DECKS, MAX_SAVED_TRIOS } from "@jackioh/server-config";
import { renderBoard, withCatalog } from "./board.tsx";
import { baseView, card, emptySide, fullBoardView, withEvents } from "./fixtures.ts";
import { setReducedMotion } from "./setup.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return {
    ...actual,
    getMe: vi.fn(),
    enqueue: vi.fn(),
    dequeue: vi.fn(),
    getDecks: vi.fn(),
    getCollection: vi.fn(),
    getPopulation: vi.fn(),
    getOwnRank: vi.fn(),
  };
});
vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

const HERE = dirname(fileURLToPath(import.meta.url));
const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

const HINDER = "core-021";
const BLOOD = "core-027";
const CUBE = "core-022";

function renderGame(view: PlayerView): void {
  render(withCatalog(<Game view={view} legal={[]} onAction={vi.fn()} />));
}

const PLACEHOLDER = /\{[A-Za-z][\w|]*\}/;

const OLD_COST: readonly RegExp[] = [/\bCost \(/, /\bcost(s|ing)? \d/i, /\b\d+-cost\b/i, /\b\d+ mana (Unit|Spell|Trap|Field|card)/i];

const OLD_WORDS = /\b(librar(y|ies)|sacrific\w*)\b/i;

function readableTexts(root: ParentNode): string[] {
  const texts = [root instanceof HTMLElement ? root.innerText || (root.textContent ?? "") : ""];
  if (root instanceof Node) texts.push(root.textContent ?? "");
  for (const element of Array.from(root.querySelectorAll("[aria-label], [title], [aria-valuetext], [placeholder]"))) {
    for (const name of ["aria-label", "title", "aria-valuetext", "placeholder"]) {
      const value = element.getAttribute(name);
      if (value !== null) texts.push(value);
    }
  }
  return texts;
}

function expectReadable(root: ParentNode = document.body): void {
  for (const text of readableTexts(root)) {
    expect(text, "a raw placeholder reached the screen").not.toMatch(PLACEHOLDER);
    expect(text, "R373: Deck and Tribute").not.toMatch(OLD_WORDS);
    for (const pattern of OLD_COST) expect(text, `R432: ${String(pattern)}`).not.toMatch(pattern);
  }
}

beforeEach(() => {
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
  __resetSettingsForTests();
  resetFxSettingsForTests();
  resetAudioSettingsForTests();
});

afterEach(() => {
  // Whatever the test drew is read as a player reads it before it goes.
  try {
    expectReadable();
  } finally {
    act(() => {
      closeInspect();
    });
    cleanup();
    vi.useRealTimers();
    setReducedMotion(false);
    setAudioEngineForTests(null);
    __resetSettingsForTests();
    resetFxSettingsForTests();
    resetAudioSettingsForTests();
    try {
      window.localStorage.clear();
    } catch {
      // Storage is optional.
    }
  }
});

describe("QA v0.2.0, Global Cosmetic", () => {
  it("item 1: a dealt deck lists the cards its owner has seen and one back for the rest, which names and opens nothing (R433)", () => {
    const library: LibraryView = { cards: [{ defId: "core-010", radiant: false, count: 1 }], unknown: 19 };
    renderBoard(baseView({ you: emptySide("p1", { libraryCount: 20, ownLibrary: library }) }));
    fireEvent.click(screen.getByTestId("library-you"));
    const sheet = screen.getByTestId(INSPECT_LIST_SHEET);
    const tiles = within(sheet).getAllByTestId(INSPECT_LIST_CARD);
    expect(tiles.map((tile) => tile.getAttribute("data-def-name"))).toEqual([nameOf("core-010"), ""]);
    const back = tiles[1];
    expect(back).toHaveAttribute("data-unknown", "true");
    expect(back).toHaveAccessibleName("19 × Unknown card");
    expect(back?.tagName).not.toBe("BUTTON");
    expect(back?.querySelector(".cf")).toBeNull();
  });

  it("item 2: the inspect glossary prints Cry and Tribute as one short line each (R500)", () => {
    const def = CATALOG[CUBE];
    if (def === undefined) throw new Error(`${CUBE} is missing`);
    render(withCatalog(<CardDetail def={def} onClose={() => undefined} />));
    const glossary = screen.getAllByTestId(INSPECT_GLOSSARY)[0];
    if (glossary === undefined) throw new Error("no glossary");
    for (const term of ["Cry", "Tribute"] as const) {
      const row = glossary.querySelector(`[data-glossary-term="${term}"]`);
      expect(row, term).not.toBeNull();
      const rule = row?.querySelector(".inspect-glossary-rule")?.textContent ?? "";
      expect(rule).toBe(SHORT_REMINDERS[term]);
      expect(rule.split(/\s+/).length, term).toBeLessThanOrEqual(16);
      expect(rule, term).not.toContain("\n");
    }
  });

  it("item 3: the effects speed is a slider from 0.25x to 3x that the runner's durations follow (R435)", () => {
    render(<SettingsPanel onClose={() => undefined} />);
    const range = screen.getByTestId("setting-fxSpeed") as HTMLInputElement;
    expect(range.type).toBe("range");
    expect([Number(range.min), Number(range.max), Number(range.step)]).toEqual([FX_SPEED_MIN, FX_SPEED_MAX, FX_SPEED_STEP]);
    expect([FX_SPEED_MIN, FX_SPEED_MAX]).toEqual([0.25, 3]);
    fireEvent.change(range, { target: { value: String(FX_SPEED_MAX) } });
    expect(getFxSettings().speed).toBe(FX_SPEED_MAX);
    expect(screen.getByTestId("setting-fxSpeed-value")).toHaveTextContent("3×");
    fireEvent.change(range, { target: { value: String(FX_SPEED_MIN) } });
    expect(screen.getByTestId("setting-fxSpeed-value")).toHaveTextContent("0.25×");
    const entryMs = 1200;
    expect(scaleForSpeed(entryMs, FX_SPEED_MAX)).toBe(entryMs / FX_SPEED_MAX);
    expect(scaleForSpeed(entryMs, FX_SPEED_MIN)).toBe(entryMs / FX_SPEED_MIN);
    expect(showcaseHoldMs(FX_SPEED_MIN)).toBeGreaterThan(showcaseHoldMs(FX_SPEED_MAX));
  });

  it("item 4: Taunt and Divine Shield, and the other keywords, are drawn on both seats' board units (R438)", () => {
    const view = fullBoardView();
    const root = renderBoard(view);
    const at = (u: UnitView | null | undefined): Element | null =>
      u === null || u === undefined ? null : root.querySelector(`[data-testid="${testid.card(u.instanceId)}"]`);
    const taunt = at(view.you.units[0]);
    expect(taunt?.querySelector('[data-keyword-fx="Taunt"]')).not.toBeNull();
    const shielded = at(view.opponent.units[0]);
    expect(shielded?.querySelector('.shield-icon[data-keyword-fx="Divine Shield"]')).not.toBeNull();
    const trample = at(view.opponent.units[4]);
    expect(trample?.querySelector('[data-keyword-fx="Trample"]')).not.toBeNull();
    // Motion treats only two keywords; chips name the rest.
    const everything = at(view.you.units[1]);
    expect(everything?.querySelectorAll("[data-keyword-fx]").length).toBeGreaterThan(5);
    expect(everything?.querySelectorAll("[data-kw-motion='on']").length).toBeLessThanOrEqual(2);
    expect(at(view.you.units[2])?.querySelector("[data-keyword-fx]")).toBeNull();
  });

  it("item 5: at the game's end the opponent's hand turns face up on the board and is listed on the result; never before (R434)", () => {
    vi.useFakeTimers();
    const theirs: CardView[] = ["core-002", "core-019"].map((defId, index) => card({ instanceId: `t${String(index)}`, defId }));
    const running = baseView({ opponent: emptySide("p2", { hand: { count: theirs.length } }) });
    renderGame(running);
    const backs = screen.getByTestId("hand-opponent");
    expect(backs).not.toHaveAttribute("data-revealed");
    expect(backs.querySelectorAll('[data-testid^="revealed-hand-card-"]')).toHaveLength(0);
    expect(backs.textContent).not.toContain(nameOf("core-002"));
    expect(screen.queryByTestId(revealTestid.theirHand)).toBeNull();
    cleanup();

    renderGame(baseView({ phase: "over", result: { winner: "p1", reason: "hero-death" }, opponent: emptySide("p2", { hand: theirs }) }));
    const row = screen.getByTestId("hand-opponent");
    expect(row).toHaveAttribute("data-revealed", "true");
    for (const own of theirs) expect(within(row).getByTestId(revealTestid.handCard(own.instanceId))).toBeInTheDocument();
    const section = screen.getByTestId(revealTestid.theirHand);
    expect(section).toHaveAttribute("data-count", String(theirs.length));
    expect(within(section).getByTestId(revealTestid.theirHandCard("t0"))).toHaveAttribute("data-def-name", nameOf("core-002"));
  });

  it("item 6: an empty hand keeps a card-sized outline on both seats instead of collapsing (R504)", () => {
    renderBoard(baseView({ you: emptySide("p1", { hand: [] }), opponent: emptySide("p2", { hand: { count: 0 } }) }));
    for (const side of ["you", "opponent"] as const) {
      const hand = screen.getByTestId(`hand-${side}`);
      expect(hand).toHaveAttribute("data-empty", "true");
      const outline = within(hand).getByTestId(handEmptyTestid(side));
      expect(outline).toHaveTextContent(HAND_EMPTY_TEXT);
      expect(outline).toHaveClass("hand-empty");
      expect(hand.querySelector(".card")).toBeNull();
    }
  });

  it("item 7: the viewer's own last 30 seconds are the urgent readout, the fuse and a beat each second; the opponent's are quieter and silent (R439, R506)", () => {
    vi.useFakeTimers();
    const beats: string[] = [];
    const engine = {
      state: () => "running",
      playSfx: (id: string) => {
        beats.push(id);
        return true;
      },
    } as unknown as AudioEngine;
    setAudioEngineForTests(engine);
    const NOW = 1_700_000_000_000;
    const left = 12_300;
    const frame: ClockFrame = {
      now: NOW,
      clocks: { turnDeadline: NOW + left, promptDeadline: null, graceDeadline: { p1: null, p2: null }, ceilingAt: NOW + MATCH_CEILING_MS },
    };
    const at = { ms: 0 };
    const clock = (active: "p1" | "p2"): ReactElement => (
      <Clock youMs={null} opponentMs={null} turn={1} viewer="p1" activePlayer={active} frame={frame} monotonic={() => at.ms} />
    );
    const { rerender } = render(clock("p1"));
    const root = document.querySelector(".clock");
    expect(root).toHaveAttribute("data-clock-urgency", "final");
    expect(root).toHaveAttribute("data-clock-side", "you");
    expect(screen.getByTestId("clock-you")).toHaveAccessibleName("Your turn ends in 13 seconds");
    expect(screen.getByTestId("turn-clock-fuse")).toBeInTheDocument();
    for (const ms of [200, 400, 1000]) {
      at.ms = ms;
      rerender(clock("p1"));
    }
    expect(beats).toEqual(["heartbeat", "heartbeat"]);
    expect(TURN_CLOCK_FINAL_MS).toBeLessThan((TURN_CLOCK_STEP_SECONDS[0] ?? 0) * 1000);
    cleanup();

    beats.length = 0;
    at.ms = 0;
    const theirs = render(clock("p2"));
    expect(screen.getByTestId("clock-opponent")).toHaveTextContent("Opponent's turn");
    expect(screen.queryByTestId("turn-clock-fuse")).toBeNull();
    for (const ms of [200, 400, 1000]) {
      at.ms = ms;
      theirs.rerender(clock("p2"));
    }
    expect(beats).toEqual([]);
    cleanup();

    writeSettings({ reduceMotion: true });
    at.ms = 0;
    render(clock("p1"));
    expect(document.querySelector(".clock")).toHaveAttribute("data-motion", "reduced");
    expect(screen.getByTestId("clock-you")).toHaveAttribute("data-urgency", "final");
    expect(screen.queryByTestId("turn-clock-fuse")).toBeNull();
  });

  it("item 8: a cost is \"(N) Cost\" as a noun and \"costs (N)\" as a verb wherever the client writes one (R432)", () => {
    const speciesist = CATALOG["core-002"];
    if (speciesist === undefined) throw new Error("core-002 is missing");
    expect(poolCardLabel(speciesist, null, true)).toBe(`${speciesist.name}, Unit, (${String(speciesist.cost)}) Cost, ${speciesist.rarity}. Show details`);
    expect(faceDownLabel(2)).toBe("Face-down Trap, (2) Cost");
    expect(costPhrase(0)).toBe("(0) Cost");

    render(<ManaCurve cardIds={["core-001", "core-019"]} catalog={{ version: "v", cards: CATALOG }} />);
    const curve = screen.getByRole("img", { name: /^Mana curve/ });
    expect(curve.getAttribute("aria-label")).toContain("(2) Cost: 1");
    expect(curve.getAttribute("aria-label")).toContain("(3) Cost: 1");

    const held = card({ instanceId: "h1", defId: "core-002" });
    const changed: GameEvent = { type: "costChanged", instanceId: "h1", cost: 1 };
    render(withCatalog(<Log view={withEvents(baseView({ you: emptySide("p1", { hand: [held] }) }), [changed])} revealed />));
    expect(document.body).toHaveTextContent(`${nameOf("core-002")} now costs (1)`);
  });

  it("item 9: the Find a match box repeats none of the queue's readout; the mode's details and the games line carry it (R505, R640002, R9987000)", async () => {
    const ids = Array.from({ length: DECK_SIZE }, (_, i) => `core-${String(i + 1).padStart(3, "0")}`);
    const deck: SavedDeck = { id: "d1", name: "Aggro", cards: ids, catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 };
    const decks: DecksResponse = {
      catalogVersion: "v1",
      decks: [deck],
      trios: [],
      limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
    };
    vi.mocked(getMe).mockResolvedValue({
      profile: { id: "p1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      currentSeriesId: null,
      email: "player1@example.com",
    });
    vi.mocked(getDecks).mockResolvedValue(decks);
    vi.mocked(getCollection).mockResolvedValue({ catalogVersion: "v1", entries: ids.map((cardId) => ({ cardId, quantity: 1 })) });
    vi.mocked(getPopulation).mockResolvedValue({ gamesLastHour: 97, expectedWaitSeconds: { bo1: 50, bo3: null, random: null, jlards: null } });
    vi.mocked(getOwnRank).mockRejectedValue(new Error("the rank is not this spec's subject"));
    vi.mocked(enqueue).mockResolvedValue({ ticketId: "tk", status: "open", matchId: null, seriesId: null, mode: "bo1" });
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true });

    render(<PlayRoute token="token" />);
    // R3729000: the mode's card opens its panel, which holds Find a match.
    await screen.findByTestId(playTestid.hub);
    fireEvent.click(screen.getByTestId(playModeTestid("bo1")));
    await screen.findByTestId(playTestid.deckSelect);
    await waitFor(() => {
      expect(screen.getByTestId(playTestid.detail)).toHaveTextContent("Usually under 50 s");
    });
    expect(screen.getByTestId(playTestid.recentGames)).toHaveTextContent("97 games played in the last hour");
    const box = screen.getByTestId(playTestid.queuePanel);
    const COUNTS = /Usually under|games played|\b(97|50)\b/;
    expect(box).not.toHaveTextContent(COUNTS);
    fireEvent.click(within(box).getByTestId(playTestid.queue));
    const status = await screen.findByTestId(playTestid.status);
    // R10049001: the wait says how it ends, and the banner above it names the mode.
    expect(status).toHaveTextContent("We'll take you to your game from any screen.");
    expect(status).not.toHaveTextContent(COUNTS);
    const searching = screen.getByRole("region", { name: "Find a match" });
    expect(within(searching).getByTestId(playTestid.searching)).toHaveTextContent(`Looking for a ${MODE_LABEL.bo1} opponent`);
    expect(searching).not.toHaveTextContent(COUNTS);
    vi.mocked(getMe).mockReset();

    const lobbyCss = readFileSync(join(HERE, "../routes/lobby.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    const still = /\{\s*animation: none;\s*opacity: 0\.6;\s*\}/;
    expect(lobbyCss).toMatch(new RegExp(`@media \\(prefers-reduced-motion: reduce\\) \\{\\s*\\.tavern\\.play-screen \\.play-search__ring \\s*${still.source}`));
    expect(lobbyCss).toMatch(new RegExp(`:root\\[data-reduce-motion="true"\\] \\.tavern\\.play-screen \\.play-search__ring \\s*${still.source}`));
  });
});

describe("QA v0.2.0, Card Cosmetic", () => {
  const TURN: GameEvent = { type: "turnStarted", player: "p2", turn: 4 };
  const drawn = (player: "p1" | "p2", instanceId: string, defId: string): GameEvent => ({ type: "drawn", player, instanceId, defId });
  const cast = (player: "p1" | "p2", instanceId: string, defId: string): GameEvent => ({ type: "cardPlayed", player, instanceId, defId, costPaid: 0 });

  function showcase(events: GameEvent[], view: PlayerView = baseView()): void {
    const utils = render(withCatalog(<CardShowcase view={withEvents(view, [TURN])} />));
    utils.rerender(withCatalog(<CardShowcase view={withEvents(view, [TURN, ...events])} />));
  }

  const rider = (lower: number): ModifierView => ({ id: "nextTurnMana", label: `Next refresh −${String(lower)} mana` });

  it("item 10: the opponent's Hinder and Blood Ridden Glowy Jelly Bean are held up under a 'Cast on draw!' ribbon, and a hidden one names nothing (R502)", () => {
    vi.useFakeTimers();
    for (const defId of [HINDER, BLOOD]) {
      showcase([drawn("p2", `c-${defId}`, defId), cast("p2", `c-${defId}`, defId)]);
      const root = screen.getByTestId(showcaseTestid.root);
      expect(root, defId).toHaveAttribute("data-showcase", "cast");
      expect(root, defId).toHaveAttribute("data-showcase-def", defId);
      expect(screen.getByTestId(showcaseTestid.ribbon)).toHaveTextContent(CAST_ON_DRAW_TEXT.ribbon);
      expect(screen.getByTestId(showcaseTestid.caption)).toHaveTextContent(CAST_ON_DRAW_TEXT.opponent);
      expect(screen.getByTestId(showcaseTestid.face)).toHaveTextContent(nameOf(defId));
      expect(screen.getByTestId(showcaseTestid.live)).toHaveTextContent(`${CAST_ON_DRAW_TEXT.opponent} ${nameOf(defId)}: ${CAST_ON_DRAW_TEXT.said}`);
      cleanup();
    }
    expect(FX_CARD_TABLE.get(HINDER)).toEqual({ kind: "bespoke", key: "manaCrack" });
    expect(FX_CARD_TABLE.get(BLOOD)).toEqual({ kind: "bespoke", key: "bloodDrain" });

    showcase([drawn("p2", "hidden", "hidden"), cast("p2", "hidden", "hidden")]);
    expect(screen.getByTestId(showcaseTestid.back)).toContainElement(screen.getByTestId(showcaseTestid.ribbon));
    expect(screen.getByTestId(showcaseTestid.caption)).toHaveTextContent(CAST_ON_DRAW_TEXT.hidden);
    expect(document.body.innerHTML).not.toMatch(/core-\d{3}/);
  });

  it("item 10: Hinder's victim's crystals crack, on the victim's tray in both seats' views, even under reduced motion (R502)", () => {
    vi.useFakeTimers();
    setReducedMotion(true);
    const mana = { current: 1, max: 3 };
    renderGame(baseView({ you: emptySide("p1", { mana, modifiers: [rider(1)] }) }));
    expect(document.querySelectorAll(`[data-testid="mana-you"] .mana-crystal[${HINDERED_ATTR}]`)).toHaveLength(1);
    expect(screen.getByTestId("mana-you")).toHaveAttribute(HINDERED_ATTR, "1");
    expect(document.querySelectorAll(`[data-testid="mana-opponent"] .mana-crystal[${HINDERED_ATTR}]`)).toHaveLength(0);
    cleanup();
    renderGame(baseView({ opponent: emptySide("p2", { hand: { count: 3 }, mana, modifiers: [rider(2)] }) }));
    expect(document.querySelectorAll(`[data-testid="mana-opponent"] .mana-crystal[${HINDERED_ATTR}]`)).toHaveLength(2);
  });

  it("item 11: K-Pop Fanatic's pending steal is a purple corruption mark on its target in both seats' views, and the mark takes any color (R437)", () => {
    const view = fullBoardView();
    const mine = view.you.units[0] as UnitView;
    const theirs = view.opponent.units[0] as UnitView;
    const marked: PlayerView = {
      ...view,
      you: { ...view.you, units: view.you.units.map((u) => (u === mine ? { ...u, marks: [{ mark: "steal", color: "green" }] } : u)) },
      opponent: {
        ...view.opponent,
        units: view.opponent.units.map((u) => (u === theirs ? { ...u, marks: [{ mark: "steal", color: "purple" }] } : u)),
      },
    };
    const root = renderBoard(marked);
    const purple = root.querySelector(`[data-testid="${marksTestid(theirs.instanceId)}"]`) as HTMLElement | null;
    expect(purple).not.toBeNull();
    expect(root.querySelector(`[data-testid="${testid.card(theirs.instanceId)}"]`)?.contains(purple)).toBe(true);
    expect(purple).toHaveAttribute("data-mark-color", "purple");
    expect(purple?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.purple.rim);
    expect(purple?.querySelector(".card-marks__aura")).toHaveAttribute("aria-hidden", "true");
    expect(purple?.querySelector(".card-mark-badge")).toHaveAttribute("title", MARK_WORDS.steal?.text);
    const green = root.querySelector(`[data-testid="${marksTestid(mine.instanceId)}"]`) as HTMLElement | null;
    expect(green).toHaveAttribute("data-mark-color", "green");
    expect(green?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.green.rim);
    cleanup();

    const events: GameEvent[] = [
      { type: "marked", instanceId: theirs.instanceId, mark: "steal", color: "purple", added: true },
      { type: "marked", instanceId: "facedown-elsewhere", mark: "doom", color: "ultraviolet", added: true },
      { type: "marked", instanceId: theirs.instanceId, mark: "steal", color: "purple", added: false },
    ];
    render(withCatalog(<Log view={withEvents(marked, events)} revealed />));
    const lines = Array.from(document.querySelectorAll(".log li")).map((line) => line.textContent ?? "");
    expect(lines).toContain(`${nameOf(theirs.defId)} was marked (${MARK_WORDS.steal?.name ?? ""})`);
    expect(lines).toContain("A card was marked (Mark)");
    expect(lines.join("\n")).not.toMatch(/\((steal|doom)\)/);
  });

  it("item 12: Call to Chaos names what it rolled on both seats, and shows it still where the effects draw nothing (R436)", () => {
    vi.useFakeTimers();
    const effects = ["Summon 3 random (3) Cost Units", "Summon a Chaos Golem", "Cast a random Call to Chaos"];
    const names = chaosNames({ player: "p2", instanceId: "c95", defId: CHAOS_CORE, effects });
    expect(names).toEqual(["Summon 3 random (3) Cost Units", "Summon a Chaos Golem", "Cast a random Call to Chaos"]);
    for (const player of ["p2", "p1"] as const) {
      const rolled: GameEvent = { type: "chaosRolled", player, instanceId: "c95", defId: CHAOS_CORE, effects };
      showcase([rolled]);
      expect(screen.getByTestId(showcaseTestid.chaosLive)).toHaveTextContent(`${CHAOS_TEXT.said}: ${names.join(", ")}`);
      // Full motion uses the effects layer instead of the static banner.
      expect(screen.queryByTestId(showcaseTestid.chaos)).toBeNull();
      cleanup();
    }
    const logged: GameEvent[] = [
      { type: "chaosRolled", player: "p2", instanceId: "c95", defId: CHAOS_CORE, effects },
      { type: "chaosRolled", player: "p2", instanceId: "hidden", defId: "hidden", effects: ["Heal your hero 35"] },
    ];
    render(withCatalog(<Log view={withEvents(baseView(), logged)} revealed />));
    const lines = Array.from(document.querySelectorAll(".log li")).map((line) => line.textContent ?? "");
    expect(lines).toContain(`${nameOf(CHAOS_CORE)} rolled: ${names.join("; ")}`);
    expect(lines).toContain(`${CHAOS_TEXT.title} rolled: Heal the caster's hero 35`);
    cleanup();

    writeSettings({ reduceMotion: true });
    showcase([{ type: "chaosRolled", player: "p2", instanceId: "hidden", defId: "hidden", effects }]);
    const banner = screen.getByTestId(showcaseTestid.chaos);
    expect(banner).toHaveTextContent(CHAOS_TEXT.title);
    // A hidden card's roll is still named: the roll is public (R97 redacts the card, never the roll).
    expect(within(banner).getAllByTestId(showcaseTestid.chaosLine).map((line) => line.textContent)).toEqual([
      "Summon 3 random (3) Cost Units",
      "Summon a Chaos Golem",
      "Cast a random Call to Chaos",
    ]);
  });

  it("R2652001 a roll is stated in words in the log and the live region", () => {
    vi.useFakeTimers();
    const GARY = "core-004";
    const coin = (heads: boolean): { faces: number[]; kept: number } => ({ faces: [heads ? 1 : 2], kept: 0 });
    const seven: GameEvent = {
      type: "rolled",
      player: "p2",
      instanceId: "c4",
      defId: GARY,
      kind: "coin",
      sides: 2,
      rolls: [true, false, true, true, false, true, false].map(coin),
    };
    showcase([seven]);
    expect(screen.getByTestId(showcaseTestid.rollLive)).toHaveTextContent(`${nameOf(GARY)} flipped 7 coins: 4 heads, 3 tails`);
    cleanup();

    const logged: GameEvent[] = [
      seven,
      { type: "rolled", player: "p2", instanceId: "c4", defId: GARY, kind: "coin", sides: 2, rolls: [{ faces: [2, 1], kept: 1 }] },
      { type: "rolled", player: "p1", instanceId: "c9", defId: "stinkyscape-154", kind: "die", sides: 80, rolls: [{ faces: [12], kept: 0 }, { faces: [67], kept: 0 }] },
      { type: "rolled", player: "p2", instanceId: "hidden", defId: "hidden", kind: "die", sides: 100, rolls: [{ faces: [41], kept: 0 }] },
    ];
    render(withCatalog(<Log view={withEvents(baseView(), logged)} revealed />));
    const lines = Array.from(document.querySelectorAll(".log li")).map((line) => line.textContent ?? "");
    expect(lines).toContain(`${nameOf(GARY)} flipped 7 coins: 4 heads, 3 tails`);
    expect(lines).toContain(`${nameOf(GARY)} flipped a coin: heads (Lucky rolled 1 more)`);
    expect(lines).toContain(`${nameOf("stinkyscape-154")} rolled 2 80-sided dice: 12; 67`);
    expect(lines).toContain("A hidden card rolled a 100-sided die: 41");
  });
});

describe("QA v0.2.0, the reader", () => {
  it("expectReadable catches a raw placeholder, the old cost words and the old zone words", () => {
    const probe = (text: string): boolean => {
      const element = document.createElement("div");
      element.textContent = text;
      try {
        expectReadable(element);
        return true;
      } catch {
        return false;
      }
    };
    expect(probe("Deal {amount} damage")).toBe(false);
    expect(probe("Discover a Cost (2) card")).toBe(false);
    expect(probe("It costs 3")).toBe(false);
    expect(probe("Speciesist, 2 mana Unit")).toBe(false);
    expect(probe("Your library")).toBe(false);
    expect(probe("Discover a (2) Cost card. It costs (1) less. Gain 2 mana.")).toBe(true);
  });
});
