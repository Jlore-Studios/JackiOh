// The sound director (docs/polish/2-sound.md, B22, B24 to B27, R203's hand-over clause). Entries come from
// the real `planEntries` and views from fixtures, so events match by identity as the runner hands them out.

import { DECK_SIZE } from "@jackioh/engine/config";
import type { ActionBody, GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  CARD_EFFECT_DELAY_MS,
  DEATH_VOICE_DELAY_MS,
  FLUSH_GAP_MS,
  FLUSH_MAX_SFX,
  HIDDEN_DEF_ID,
  PAIR_OFFSET_MS,
  RIFFLE_SOUND_DELAY_MS,
  TRIGGER_LINE_CHANCE,
  VOICE_DELAY_MS,
  VOICE_PRIORITY,
} from "./constants.ts";
import { FX_LUNGE_STRIKE_AT } from "../fx/constants.ts";
import { createSoundDirector, type SoundDirector } from "./director.ts";
import { createAudioEngine } from "./engine.ts";
import { resetAudioSettingsForTests, writeAudioSettings } from "./settings.ts";
import { loadSoundTables } from "./soundTablesLoader.ts";
import { FakeClock, FakeFetch, fakeContextFactory, fakeSpeech, settle } from "./test/fakeAudio.ts";
import { answerPrompts, devDeck, handDefId, playOf, realGame, type RealGame } from "./test/realGame.ts";
import type { AudioEngine, CardAudioTable, CardHook, PlayableLineKind, PlaySfxOptions, SfxId, SfxParams, SoundSink } from "./types.ts";
import { newEventsSince, planEntries, sameOccurrence, waveEntries, type AnimationEntry } from "../game/animations.ts";
import { UNIT_CHARGE_MS } from "../game/damageFeel.ts";
import { baseView, emptySide, unit, withEvents } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";

// #4158: the sound tables load lazily; this file reads the shipped ones.
await loadSoundTables();

// Fixtures

const LINES: CardAudioTable = {
  voices: {
    hustler: { say: "Rocko (English (US))", rate: 215, pbas: 50, pmod: 45, web: { pitch: 1, rate: 1.15 } },
    plain: { say: "Eddy (English (US))", rate: 170, pbas: 40, pmod: 0, web: { pitch: 1, rate: 0.9 } },
    guard: { say: "Ralph", rate: 175, pbas: 38, pmod: 20, web: { pitch: 0.8, rate: 0.95 } },
  },
  effects: {},
  cards: {
    "core-001": { kind: "unit", play: { voice: "guard", text: "Stand behind me. Way behind." }, death: { voice: "guard", text: "Defense... offended." } },
    "core-004": { kind: "unit", play: { voice: "hustler", text: "Double or nothing, baby!" }, death: { voice: "hustler", text: "House always wins." } },
    "core-008": { kind: "unit", play: { voice: "plain", text: "Hello. I am very normal." }, death: { voice: "plain", text: "Plain. Simple. Gone." } },
  },
  emotes: {},
};

type Sent =
  | { kind: "sfx"; id: SfxId; params: SfxParams | undefined; delayMs: number; options?: PlaySfxOptions }
  | { kind: "voice"; defId: string; line: PlayableLineKind; delayMs: number; priority?: number }
  | { kind: "effect"; defId: string; hook: CardHook; delayMs: number };

type Recorder = SoundSink & { sent: Sent[] };

function recorder(): Recorder {
  const sent: Sent[] = [];
  return {
    sent,
    playSfx(id, params, delayMs, options) {
      sent.push(
        options === undefined
          ? { kind: "sfx", id, params, delayMs: delayMs ?? 0 }
          : { kind: "sfx", id, params, delayMs: delayMs ?? 0, options },
      );
      return true;
    },
    playVoice(defId, line, delayMs, priority) {
      sent.push(
        priority === undefined
          ? { kind: "voice", defId, line, delayMs: delayMs ?? 0 }
          : { kind: "voice", defId, line, delayMs: delayMs ?? 0, priority },
      );
      return true;
    },
    playEffect(defId, hook, delayMs) {
      sent.push({ kind: "effect", defId, hook, delayMs: delayMs ?? 0 });
      return true;
    },
  };
}

function rig(): { sink: Recorder; director: SoundDirector } {
  const sink = recorder();
  return { sink, director: createSoundDirector(sink, LINES) };
}

function sent(sink: Recorder): string[] {
  return sink.sent.map((s) => {
    if (s.kind === "sfx") return `sfx:${s.id}@${String(s.delayMs)}`;
    if (s.kind === "effect") return `effect:${s.defId}/${s.hook}@${String(s.delayMs)}`;
    return `voice:${s.defId}/${s.line}@${String(s.delayMs)}`;
  });
}

const sfxSent = (sink: Recorder) => sink.sent.filter((s): s is Extract<Sent, { kind: "sfx" }> => s.kind === "sfx");
const voiceSent = (sink: Recorder) => sink.sent.filter((s): s is Extract<Sent, { kind: "voice" }> => s.kind === "voice");
const linesSent = (sink: Recorder) => voiceSent(sink).map((v) => `${v.defId}/${v.line}!${String(v.priority)}`);

const played = (defId: string, instanceId: string, player: PlayerId = "p1"): GameEvent => ({
  type: "cardPlayed",
  player,
  instanceId,
  defId,
  costPaid: 2,
});
const summoned = (defId: string, instanceId: string, player: PlayerId = "p1"): GameEvent => ({
  type: "summoned",
  player,
  instanceId,
  defId,
  row: "units",
  lane: 2,
});
const damage = (amount: number, targetId = "u9"): GameEvent => ({ type: "damage", sourceId: null, targetId, amount, combat: false });
const healed = (amount: number, targetId = "hero-p1"): GameEvent => ({ type: "healed", targetId, amount });
const drawn = (instanceId: string): GameEvent => ({ type: "drawn", player: "p1", instanceId, defId: "core-004" });
const buffed = (instanceId: string): GameEvent => ({ type: "buffed", instanceId, attack: 1, health: 1 });
const locked = (lane: number): GameEvent => ({ type: "locked", player: "p2", row: "backrow", lane });
const burned = (instanceId: string): GameEvent => ({ type: "burned", instanceId, defId: "core-005", owner: "p2" });
const destroyed = (defId: string, instanceId: string, owner: PlayerId = "p1"): GameEvent => ({
  type: "destroyed",
  instanceId,
  defId,
  owner,
  controller: owner,
  attack: 2,
  maxHealth: 2,
  killerId: null,
});
const mana = (player: PlayerId, current: number): GameEvent => ({ type: "manaChanged", player, current, max: 10 });
const over = (winner: PlayerId | "draw"): GameEvent => ({ type: "gameOver", winner, reason: "hero-death" });

/** A copy with the same fields: what the next view's window carries for an event already seen. */
const again = (event: GameEvent): GameEvent => JSON.parse(JSON.stringify(event)) as GameEvent;

/** Viewer p1, both sides at 4 mana (the fixture's), no events: the first view of a game. */
function firstView(patch: Partial<PlayerView> = {}): PlayerView {
  return baseView(patch);
}

function p2View(events: GameEvent[] = []): PlayerView {
  return baseView({
    viewer: "p2",
    active: "p2",
    you: emptySide("p2"),
    opponent: emptySide("p1"),
    events,
  });
}

function begin(director: SoundDirector, events: GameEvent[], first: PlayerView = firstView()): PlayerView {
  director.onView(first);
  const next = withEvents(first, events);
  director.onView(next);
  return next;
}

function entriesOf(view: PlayerView, events: readonly GameEvent[], reducedMotion = false): AnimationEntry[] {
  return planEntries(events, view, reducedMotion);
}

describe("B24 cues play when the runner starts an entry", () => {
  it("B24 onView sends nothing to the sink, it only owes the fresh events", () => {
    const { sink, director } = rig();
    begin(director, [damage(3), healed(2), played("core-004", "c1")]);

    expect(sink.sent).toEqual([]);
    expect(director.owedCount()).toBe(3);
  });

  it("B24 onEntryStart sends exactly that entry's cues, entry by entry", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(3), healed(2)]);
    const [first, second] = entriesOf(view, view.events);

    director.onEntryStart(must(first, "the damage entry"));
    expect(sent(sink)).toEqual(["sfx:impact@0"]);
    expect(sfxSent(sink)[0]?.params?.amount).toBe(3);
    expect(director.owedCount()).toBe(1);

    director.onEntryStart(must(second, "the heal entry"));
    expect(sent(sink)).toEqual(["sfx:impact@0", "sfx:heal@0"]);
    expect(director.owedCount()).toBe(0);
  });

  it("R2800000 a set-piece bed's steps are sent guarded when they sound, and a plain cue is not", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(3)]);
    const entry = must(entriesOf(view, view.events)[0], "the damage entry");
    director.onEntryStart({ ...entry, setPiece: { key: "eventHorizon", holdMs: 2_000 } });

    const ticks = sfxSent(sink).filter((c) => c.id === "clockTick");
    expect(ticks.map((c) => c.delayMs)).toEqual([300, 1_100]);
    for (const tickCue of ticks) expect(tickCue.options).toEqual({ guardWhenSounding: true });
    const impact = must(sfxSent(sink).find((c) => c.id === "impact"), "the plain impact");
    expect(impact.options).toBeUndefined();
  });

  it("B24 the summoned half of a collapsed cardPlayed + summoned entry is offset by PAIR_OFFSET_MS", () => {
    const { sink, director } = rig();
    const view = begin(director, [played("core-004", "c1"), summoned("core-004", "c1")]);
    const entries = entriesOf(view, view.events);
    expect(entries, "planEntries collapses the pair into one entry").toHaveLength(1);

    director.onEntryStart(must(entries[0], "the pair"));

    expect([...sent(sink)].sort()).toEqual(
      ["sfx:play@0", `voice:core-004/play@${String(VOICE_DELAY_MS)}`, `sfx:summon@${String(PAIR_OFFSET_MS)}`].sort(),
    );
    expect(director.owedCount()).toBe(0);
  });

  it("R10183000 the thud waits for the charge and the whoosh does not", () => {
    const { sink, director } = rig();
    const view = begin(director, [played("core-004", "c1"), summoned("core-004", "c1")]);
    const entries = entriesOf(view, view.events);
    expect(entries, "planEntries collapses the pair into one entry").toHaveLength(1);

    director.onEntryStart({ ...must(entries[0], "the pair"), charge: { ms: UNIT_CHARGE_MS } });

    expect(sent(sink)).toContain("sfx:play@0");
    expect(sent(sink)).toContain(`sfx:summon@${String(PAIR_OFFSET_MS + UNIT_CHARGE_MS)}`);
    expect(sent(sink)).not.toContain(`sfx:summon@${String(PAIR_OFFSET_MS)}`);
  });

  it("B24 a bare summoned (a token, a Recruit) is its own entry, with no offset, speaking at the lowest priority (B56)", () => {
    const { sink, director } = rig();
    const view = begin(director, [summoned("core-004", "t1", "p2")]);

    director.onEntryStart(must(entriesOf(view, view.events)[0], "the summon"));

    expect(sent(sink)).toEqual(["sfx:summon@0", `voice:core-004/play@${String(VOICE_DELAY_MS)}`]);
    expect(linesSent(sink)).toEqual([`core-004/play!${String(VOICE_PRIORITY.summon)}`]);
  });

  it("R10186000 a wave sounds one thud and at most one line", () => {
    const { sink, director } = rig();
    const copies = [1, 2, 3, 4].map((lane): GameEvent => ({ ...(summoned("core-004", `t${String(lane)}`) as Extract<GameEvent, { type: "summoned" }>), lane, sourceId: "maker" }));
    const view = begin(director, copies);
    const entries = waveEntries(entriesOf(view, view.events));
    expect(entries.map((entry) => entry.wave?.count)).toEqual([undefined, 3]);

    director.onEntryStart(must(entries[0], "the first copy"));
    expect(sfxSent(sink).filter((cue) => cue.id === "summon")).toHaveLength(1);
    expect(linesSent(sink)).toHaveLength(1);
    director.onEntryStart(must(entries[1], "the wave"));
    expect(sfxSent(sink).filter((cue) => cue.id === "summon"), "one more thud for the three").toHaveLength(2);
    expect(linesSent(sink), "the wave says nothing more").toHaveLength(1);
    expect(director.owedCount()).toBe(0);
  });

  it("B56 a played unit speaks once: its landing in the same entry, or a later one, adds no second line", () => {
    const { sink, director } = rig();
    const view = begin(director, [played("core-004", "c1"), summoned("core-004", "c1"), summoned("core-008", "t2")]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    expect(linesSent(sink)).toEqual([
      `core-004/play!${String(VOICE_PRIORITY.play)}`,
      `core-008/play!${String(VOICE_PRIORITY.summon)}`,
    ]);
  });

  it("B56 a summon is sized by the unit as the newest view shows it", () => {
    const { sink, director } = rig();
    const first = firstView();
    director.onView(first);
    const big = unit("p1", { instanceId: "c1", defId: "core-004", attack: 6, health: 5, maxHealth: 5 });
    const next = withEvents(
      { ...first, you: emptySide("p1", { units: [big, null, null, null, null] }) },
      [played("core-004", "c1"), summoned("core-004", "c1")],
    );
    director.onView(next);
    director.onEntryStart(must(entriesOf(first, next.events)[0], "the pair"));

    expect(sfxSent(sink).find((c) => c.id === "summon")?.params).toMatchObject({ amount: 11 });
  });

  it("B24 an entry whose events were never owed still sounds, resolved against the last view", () => {
    const { sink, director } = rig();
    const view = firstView();
    director.onView(view);

    director.onEntryStart(must(entriesOf(view, [damage(5)])[0], "a damage entry"));

    expect(sent(sink)).toEqual(["sfx:impact@0"]);
  });
});

// B25: the flush
describe("B25 events the runner never started are flushed once, condensed, by onIdle", () => {
  it("B25 a reduced-motion burst: SFX deduped in stream order, at most FLUSH_MAX_SFX, FLUSH_GAP_MS apart, one line, gameOver last", () => {
    const { sink, director } = rig();
    begin(director, [
      played("core-004", "c1"),
      summoned("core-004", "c1"),
      damage(3),
      healed(2),
      drawn("c2"),
      buffed("u2"),
      over("p1"),
    ]);
    // Nothing was started: under reduced motion the runner drains inside enqueue and goes idle.
    director.onIdle();

    const order: SfxId[] = ["play", "summon", "impact", "heal", "draw", "buff"];
    const expected = [...order.slice(0, FLUSH_MAX_SFX - 1), "victory"].map((id, j) => `sfx:${id}@${String(j * FLUSH_GAP_MS)}`);
    expect(sent(sink).filter((s) => s.startsWith("sfx:"))).toEqual(expected);
    expect(voiceSent(sink)).toEqual([
      { kind: "voice", defId: "core-004", line: "play", delayMs: VOICE_DELAY_MS, priority: VOICE_PRIORITY.play },
    ]);
    expect(director.owedCount()).toBe(0);
  });

  it("B25 the flush keeps the first cue of each id, with its own params", () => {
    const { sink, director } = rig();
    begin(director, [damage(1), drawn("c1"), damage(5), drawn("c2"), healed(2)]);
    director.onIdle();

    const expected = ["impact", "draw", "heal"].slice(0, FLUSH_MAX_SFX).map((id, j) => `sfx:${id}@${String(j * FLUSH_GAP_MS)}`);
    expect(sent(sink)).toEqual(expected);
    expect(sfxSent(sink)[0]?.params?.amount).toBe(1);
  });

  it("B25 the flush's one line is the most important of the burst, the first on a tie", () => {
    const { sink, director } = rig();
    begin(director, [played("core-004", "c1"), summoned("core-008", "t2"), destroyed("core-001", "u3"), destroyed("core-008", "u4")]);
    director.onIdle();

    expect(voiceSent(sink)).toEqual([
      { kind: "voice", defId: "core-001", line: "death", delayMs: DEATH_VOICE_DELAY_MS, priority: VOICE_PRIORITY.react },
    ]);
  });

  it("B25 the flush sends at most one voice line, the first, at its own delay", () => {
    const { sink, director } = rig();
    begin(director, [destroyed("core-004", "u1"), destroyed("core-008", "u2"), destroyed("core-001", "u3")]);
    director.onIdle();

    expect(voiceSent(sink)).toEqual([
      { kind: "voice", defId: "core-004", line: "death", delayMs: DEATH_VOICE_DELAY_MS, priority: VOICE_PRIORITY.react },
    ]);
    expect(sent(sink).filter((s) => s.startsWith("sfx:"))).toEqual(["sfx:death@0"]);
  });

  it("B25 a flushed sfx ignores its own delay and takes its slot in the gap sequence", () => {
    const sink = recorder();
    const lines: CardAudioTable = {
      ...LINES,
      cards: { ...LINES.cards, "core-005": { kind: "spell", cast: { voice: "plain", text: "Hoarding is self care." } } },
    };
    const director = createSoundDirector(sink, lines);
    begin(director, [drawn("c1"), played("core-005", "c2")]);
    director.onIdle();

    const delays = sfxSent(sink).map((s) => s.delayMs);
    expect([...delays].sort((a, b) => a - b)).toEqual([0, FLUSH_GAP_MS, 2 * FLUSH_GAP_MS].slice(0, Math.min(3, FLUSH_MAX_SFX)));
    const spell = sfxSent(sink).find((s) => s.id === "spell");
    expect(spell?.delayMs, "the spell shimmer's own 60 ms is not used in a flush").not.toBe(60);
  });

  it("B25 the gameOver cue is present and last even when more SFX than FLUSH_MAX_SFX precede it", () => {
    const { sink, director } = rig();
    begin(director, [damage(2), healed(1), drawn("c1"), buffed("u1"), locked(2), burned("c9"), over("p2")]);
    director.onIdle();

    const sfxIds = sfxSent(sink).map((s) => s.id);
    expect(sfxIds).toHaveLength(FLUSH_MAX_SFX);
    expect(sfxIds.at(-1)).toBe("defeat");
    expect(sfxSent(sink).at(-1)?.delayMs).toBe((FLUSH_MAX_SFX - 1) * FLUSH_GAP_MS);
    expect(sfxIds.slice(0, -1)).toEqual((["impact", "heal", "draw", "buff", "lock", "burn"] as SfxId[]).slice(0, FLUSH_MAX_SFX - 1));
  });

  it("B25 a gameOver early in the stream still plays last", () => {
    const { sink, director } = rig();
    begin(director, [over("draw"), damage(2), drawn("c1")]);
    director.onIdle();

    expect(sent(sink)).toEqual(["sfx:impact@0", `sfx:draw@${String(FLUSH_GAP_MS)}`, `sfx:notify@${String(2 * FLUSH_GAP_MS)}`]);
  });

  it("B25 gameOver's zero-length entry, which the runner skips, is flushed when it goes idle", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(2), over("p1")]);
    const entries = entriesOf(view, view.events).filter((e) => e.durationMs > 0);
    expect(entries.map((e) => e.type)).toEqual(["damage"]);

    director.onEntryStart(must(entries[0], "the damage entry"));
    expect(sent(sink)).toEqual(["sfx:impact@0"]);

    director.onIdle();
    expect(sent(sink)).toEqual(["sfx:impact@0", "sfx:victory@0"]);
  });

  it("R3497000 a flushed burst ending with the seat's turn start still sends the turn-start cue", () => {
    const { sink, director } = rig();
    // More than FLUSH_MAX_SFX sounds, then the viewer's turn: a hidden tab drains it all unstarted.
    begin(director, [
      damage(2),
      healed(1),
      drawn("c1"),
      buffed("u1"),
      locked(2),
      burned("c9"),
      { type: "turnStarted", player: "p1", turn: 4 },
    ]);
    director.onIdle();

    const sfxIds = sfxSent(sink).map((s) => s.id);
    expect(sfxIds).toEqual(["impact", "heal", "draw", "buff", "lock", "turnStart"]);
    expect(sfxSent(sink).find((s) => s.id === "turnStart")?.params).toEqual({ mine: true });
    expect(director.owedCount()).toBe(0);
  });

  it("B25 events skipped ahead of the entry the runner starts are flushed first, then that entry plays", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(2), drawn("c1"), healed(3)]);
    const heal = must(entriesOf(view, view.events).at(-1), "the heal entry");

    director.onEntryStart(heal);

    expect(sent(sink)).toEqual(["sfx:impact@0", `sfx:draw@${String(FLUSH_GAP_MS)}`, "sfx:heal@0"]);
    expect(director.owedCount()).toBe(0);
    director.onIdle();
    expect(sink.sent).toHaveLength(3);
  });

  it("B25 onIdle with nothing owed sends nothing", () => {
    const { sink, director } = rig();
    director.onView(firstView());
    director.onIdle();
    director.onIdle();

    expect(sink.sent).toEqual([]);
  });
});

// B26: nothing is voiced twice
describe("B26 no event is voiced twice", () => {
  it("B26 across overlapping event windows, the events both views carry sound once", () => {
    const { sink, director } = rig();
    const a = damage(2);
    const b = played("core-004", "c1");
    const view1 = begin(director, [a, b]);
    for (const entry of entriesOf(view1, view1.events)) director.onEntryStart(entry);
    const afterFirst = sink.sent.length;

    const c = healed(4);
    director.onView(withEvents(view1, [again(a), again(b), c]));
    expect(director.owedCount()).toBe(1);
    director.onIdle();

    expect(sent(sink).slice(afterFirst)).toEqual(["sfx:heal@0"]);
    expect(voiceSent(sink)).toHaveLength(1);
  });

  it("B26 a sliding window that drops its oldest events still voices only the new one", () => {
    const { sink, director } = rig();
    const a = damage(2);
    const b = drawn("c1");
    const view1 = begin(director, [a, b]);
    director.onIdle();
    const afterFirst = sink.sent.length;

    director.onView(withEvents(view1, [again(b), healed(1)]));
    director.onIdle();

    expect(sent(sink).slice(afterFirst)).toEqual(["sfx:heal@0"]);
  });

  it("B26 the same view fed twice voices nothing more", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(2), played("core-004", "c1")]);
    director.onView(view);
    director.onView({ ...view });
    expect(director.owedCount()).toBe(2);

    director.onIdle();
    expect(voiceSent(sink)).toHaveLength(1);
    expect(sfxSent(sink).filter((s) => s.id === "impact")).toHaveLength(1);
  });

  it("B26 an onIdle after an entry already voiced its event sends nothing", () => {
    const { sink, director } = rig();
    const view = begin(director, [destroyed("core-004", "u1")]);
    director.onEntryStart(must(entriesOf(view, view.events)[0], "the death entry"));
    const afterEntry = sink.sent.length;
    expect(afterEntry).toBe(2);

    director.onIdle();

    expect(sink.sent).toHaveLength(afterEntry);
  });

  it("B26 two onIdle calls in a row flush once", () => {
    const { sink, director } = rig();
    begin(director, [damage(2), destroyed("core-008", "u2")]);

    director.onIdle();
    const once = sink.sent.length;
    expect(once).toBeGreaterThan(0);
    director.onIdle();

    expect(sink.sent).toHaveLength(once);
  });
});

// B27: a fresh view or a new seat voices nothing (R203)

describe("R203: a hand-over plays nothing the arriving seat's view did not produce", () => {
  it("R203 (B27) the first view voices nothing, and its window is dropped", () => {
    const { sink, director } = rig();
    director.onView(firstView({ events: [played("core-004", "c1"), destroyed("core-008", "u2"), over("p1")] }));

    expect(director.owedCount()).toBe(0);
    director.onIdle();
    expect(sink.sent).toEqual([]);
  });

  it("R203 (B27) a view for another seat drops every owed event, so a later onIdle sends nothing", () => {
    const { sink, director } = rig();
    begin(director, [played("core-004", "c1"), destroyed("core-008", "u2")]);
    expect(director.owedCount()).toBe(2);

    director.onView(p2View([played("core-004", "c1"), destroyed("core-008", "u2"), damage(3)]));

    expect(director.owedCount()).toBe(0);
    director.onIdle();
    expect(sink.sent).toEqual([]);
  });

  it("R203 (B27) after the hand-over, the arriving seat's own next events sound as usual", () => {
    const { sink, director } = rig();
    begin(director, [damage(1)]);
    const arrived = p2View([damage(1)]);
    director.onView(arrived);
    director.onIdle();
    expect(sink.sent).toEqual([]);

    director.onView({ ...arrived, events: [again(damage(1)), healed(6, "hero-p2")] });
    director.onIdle();
    expect(sent(sink)).toEqual(["sfx:heal@0"]);
  });

  it("R203 (B27) handing back to the first seat drops again", () => {
    const { sink, director } = rig();
    const view1 = begin(director, [damage(1)]);
    director.onView(p2View([damage(1), drawn("c3")]));
    director.onView(withEvents(view1, [damage(1), drawn("c3"), healed(2)]));

    expect(director.owedCount()).toBe(0);
    director.onIdle();
    expect(sink.sent).toEqual([]);
  });
});

describe("B22 the mana baseline", () => {
  it("B22 starts at the planned view's mana.current for that player", () => {
    const { sink, director } = rig();
    // Both fixture sides hold 4 mana: 6 is a gain of 2 for p1, and 3 is no gain for p2.
    const view = begin(director, [mana("p1", 6), mana("p2", 3)]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    const cues = sfxSent(sink);
    expect(cues.map((c) => c.id)).toEqual(["mana"]);
    expect(cues[0]?.params?.amount).toBe(2);
    expect(cues[0]?.params?.mine).toBe(true);
  });

  it("B22 then follows each resolved manaChanged, not the view", () => {
    const { sink, director } = rig();
    // 4 → 1 (silent), then 1 → 3: a gain of 2 from the tracked 1, not a loss from 4.
    const view = begin(director, [mana("p1", 1), mana("p1", 3)]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    const cues = sfxSent(sink);
    expect(cues.map((c) => c.id)).toEqual(["mana"]);
    expect(cues[0]?.params?.amount).toBe(2);
  });

  it("B22 reads the opponent's baseline from the opponent's side, and it is not mine", () => {
    const { sink, director } = rig();
    const first = firstView({ opponent: emptySide("p2", { mana: { current: 1, max: 5 }, hand: { count: 3 } }) });
    const view = begin(director, [mana("p2", 5)], first);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    const cues = sfxSent(sink);
    expect(cues.map((c) => c.id)).toEqual(["mana"]);
    expect(cues[0]?.params?.amount).toBe(4);
    expect(cues[0]?.params?.mine ?? false).toBe(false);
  });

  it("B22 the tracked baseline carries across views and through a flush", () => {
    const { sink, director } = rig();
    const view1 = begin(director, [mana("p1", 0)]);
    director.onIdle();
    expect(sink.sent).toEqual([]);

    // The next view is planned against a view that still says 4; the tracked value is 0.
    director.onView(withEvents(view1, [again(mana("p1", 0)), mana("p1", 2)]));
    director.onIdle();

    const cues = sfxSent(sink);
    expect(cues.map((c) => c.id)).toEqual(["mana"]);
    expect(cues[0]?.params?.amount).toBe(2);
  });

  it("B22 a new seat forgets the tracked baseline and reads the new view", () => {
    const { sink, director } = rig();
    begin(director, [mana("p1", 1)]);
    director.onIdle();

    // On p2's seat p1 shows 4: a manaChanged to 3 is no gain there.
    const arrived = p2View();
    director.onView(arrived);
    director.onView({ ...arrived, events: [mana("p1", 3)] });
    director.onIdle();

    expect(sink.sent).toEqual([]);
  });
});

// B55: a window R97 has un-redacted is not new

/** Every entry the Game would enqueue for `next` (the runner's `newEventsSince`), started in order, then idle. */
function playLikeGame(director: SoundDirector, prev: PlayerView, next: PlayerView): void {
  director.onView(next);
  for (const entry of planEntries(newEventsSince(prev.events, next.events), prev, false)) director.onEntryStart(entry);
  director.onIdle();
}

/** A runner handed `next`'s whole window, as an exact matcher would after an R97 rewrite. */
function replayWholeWindow(director: SoundDirector, prev: PlayerView, next: PlayerView): void {
  director.onView(next);
  for (const entry of planEntries(next.events, prev, false)) director.onEntryStart(entry);
  director.onIdle();
}

/** Whether R97 rewrote an event the two windows share: its copies differ byte for byte. */
function rewritesWindow(before: PlayerView, after: PlayerView, produced: number): boolean {
  const shared = Math.min(before.events.length, after.events.length - produced);
  const tail = before.events.slice(before.events.length - shared);
  return tail.some((event, i) => JSON.stringify(event) !== JSON.stringify(after.events[i]));
}

describe("B55 an event the last window carried is old news, even once R97 names its card", () => {
  const hiddenDraw: GameEvent = { type: "drawn", player: "p2", instanceId: HIDDEN_DEF_ID, defId: HIDDEN_DEF_ID };
  const namedDraw: GameEvent = { type: "drawn", player: "p2", instanceId: "c26", defId: "core-004" };

  it("B55 sameOccurrence lets the sentinel match the value it later reveals, in either direction, and nothing else", () => {
    expect(sameOccurrence(hiddenDraw, namedDraw)).toBe(true);
    expect(sameOccurrence(namedDraw, hiddenDraw)).toBe(true);
    expect(sameOccurrence(namedDraw, { ...namedDraw, player: "p1" })).toBe(false);
    expect(sameOccurrence(damage(2), damage(3))).toBe(false);
    expect(sameOccurrence(hiddenDraw, { type: "addedToHand", player: "p2", instanceId: "c26", defId: "core-004" })).toBe(false);
    expect(
      sameOccurrence(
        { type: "fused", instanceIds: [HIDDEN_DEF_ID, "u2"], resultInstanceId: "u9", defId: "core-004" },
        { type: "fused", instanceIds: ["u1", "u2"], resultInstanceId: "u9", defId: "core-004" },
      ),
    ).toBe(true);
  });

  it("B55 the overlap survives an un-redacted draw, so only the new action's events are owed", () => {
    const old = [turn2(), mana("p2", 5), hiddenDraw];
    const fresh = [played("core-004", "c26", "p2"), summoned("core-004", "c26", "p2")];
    expect(newEventsSince(old, [again(turn2()), again(mana("p2", 5)), namedDraw, ...fresh])).toEqual(fresh);
  });

  it("B55 should the runner replay the whole window, only the new action sounds", () => {
    const { sink, director } = rig();
    const first = firstView();
    // A draw lands in the hand (`addedToHand`), as every draw but a cast on draw does (R502, R506).
    const hiddenAdded: GameEvent = { type: "addedToHand", player: "p2", instanceId: HIDDEN_DEF_ID, defId: HIDDEN_DEF_ID };
    const namedAdded: GameEvent = { type: "addedToHand", player: "p2", instanceId: "c26", defId: "core-004" };
    const view1 = withEvents(first, [turn2(), mana("p2", 5), hiddenDraw, hiddenAdded]);
    director.onView(first);
    playLikeGame(director, first, view1);
    const before = sink.sent.length;

    const view2 = withEvents(view1, [again(turn2()), again(mana("p2", 5)), namedDraw, namedAdded, played("core-004", "c26", "p2")]);
    replayWholeWindow(director, view1, view2);

    expect(sent(sink).slice(before)).toEqual(["sfx:play@0", `voice:core-004/play@${String(VOICE_DELAY_MS)}`]);
  });

  it("B55 with real engine views: the opponent draws, then plays that card, and the watcher hears only the play", () => {
    const found = drawThenPlay();
    expect(found, "a seed where p2 plays the card it drew, un-redacting its draw in p1's window").not.toBeNull();
    const { before, after, produced } = must(found ?? undefined, "the scenario");
    expect(rewritesWindow(before, after, produced), "R97 named the drawn card in the window the two views share").toBe(true);
    expect(newEventsSince(before.events, after.events), "the runner is handed the play alone").toEqual(
      after.events.slice(after.events.length - produced),
    );

    const heard = rig();
    heard.director.onView(before);
    playLikeGame(heard.director, before, after);

    // The control: the same new events after a window that matches byte for byte.
    const control = rig();
    control.director.onView(before);
    const tail = after.events.slice(after.events.length - produced);
    const clean = { ...after, events: [...before.events, ...tail] };
    playLikeGame(control.director, before, clean);

    expect(sent(heard.sink)).toEqual(sent(control.sink));
    expect(sent(heard.sink).some((c) => c.startsWith("sfx:turnStart")), "no stale turn-start stinger").toBe(false);
    expect(voiceSent(heard.sink).length, "at most the played card's own line").toBeLessThanOrEqual(1);
  });
});

function turn2(): GameEvent {
  return { type: "turnStarted", player: "p2", turn: 2 };
}

/** A real game until p2 plays a card drawn earlier in p1's window, so p1's `drawn` un-redacts (R97). */
function drawThenPlay(): { before: PlayerView; after: PlayerView; produced: number } | null {
  for (let seed = 1; seed <= 40; seed += 1) {
    const game = realGame(`audio-redraw-${String(seed)}`, [devDeck("cheap20"), devDeck("cheap20")]);
    for (let step = 0; step < 12; step += 1) {
      answerPrompts(game);
      const who = game.actor();
      if (who === null) break;
      if (who === "p2") {
        const drawn = [...game.view("p2").events].reverse().find((e) => e.type === "drawn" && e.player === "p2");
        const play = drawn === undefined || drawn.type !== "drawn" ? undefined : playOf(game, "p2", drawn.instanceId);
        const before = game.view("p1");
        if (play !== undefined) {
          const produced = game.act("p2", play).length;
          const after = game.view("p1");
          if (rewritesWindow(before, after, produced)) return { before, after, produced };
          break;
        }
      }
      game.act(who, { type: "endTurn" });
    }
  }
  return null;
}

// R203 against the engine's own redaction

type Seats = { p1: Recorder; p2: Recorder };

type Heard = { seats: Seats; events: GameEvent[]; after: { p1: PlayerView; p2: PlayerView } };

/** Both seats' directors, fed `before` then `after` the way Game feeds them; returns what each heard. */
function hearAction(game: RealGame, player: PlayerId, body: ActionBody): Heard {
  const seats: Seats = { p1: recorder(), p2: recorder() };
  const before = { p1: game.view("p1"), p2: game.view("p2") };
  const directors = { p1: createSoundDirector(seats.p1), p2: createSoundDirector(seats.p2) };
  directors.p1.onView(before.p1);
  directors.p2.onView(before.p2);
  const events = game.act(player, body);
  const after = { p1: game.view("p1"), p2: game.view("p2") };
  playLikeGame(directors.p1, before.p1, after.p1);
  playLikeGame(directors.p2, before.p2, after.p2);
  return { seats, events, after };
}

const SHEEPISH = "core-041";

/** A real game where p1 sets #41 Sheepish and p2 then plays a unit into it. */
function sheepishGame(): { set: Heard; fire: Heard } | null {
  const cheap = devDeck("cheap20");
  const p1Deck = [SHEEPISH, ...cheap.filter((id) => id !== SHEEPISH)].slice(0, DECK_SIZE);
  const p2Deck = cheap.filter((id) => id !== SHEEPISH);
  for (let seed = 1; seed <= 40; seed += 1) {
    const game = realGame(`audio-sheepish-${String(seed)}`, [p1Deck, p2Deck.slice(0, DECK_SIZE)]);
    let set: Heard | null = null;
    for (let step = 0; step < 16; step += 1) {
      answerPrompts(game);
      const who = game.actor();
      if (who === null) break;
      if (who === "p1" && set === null) {
        const hand = game.view("p1").you.hand;
        const trap = Array.isArray(hand) ? hand.find((c) => c.defId === SHEEPISH) : undefined;
        const play = trap === undefined ? undefined : playOf(game, "p1", trap.instanceId);
        if (play !== undefined) {
          set = hearAction(game, "p1", play);
          continue;
        }
      }
      if (who === "p2" && set !== null) {
        const unitPlay = game
          .legal("p2")
          .find((a) => a.type === "play" && game.catalog[handDefId(game, "p2", a.instanceId) ?? ""]?.type === "Unit");
        if (unitPlay !== undefined) {
          const fire = hearAction(game, "p2", unitPlay);
          if (fire.events.some((e) => e.type === "trapFired")) return { set, fire };
          break;
        }
      }
      game.act(who, { type: "endTurn" });
    }
  }
  return null;
}

describe("R203 R2734000 against real viewFor redaction: a fired trap names itself to both seats", () => {
  const scenario = sheepishGame();

  it("R203 a real Sheepish is set and then fires on a real unit play", () => {
    expect(scenario, "a seed where p1 sets Sheepish and p2 plays a unit into it").not.toBeNull();
  });

  it("R203 setting it: its owner hears the set sound, the other seat the plain play, and neither a line", () => {
    const { set } = must(scenario ?? undefined, "the scenario");
    expect(sent(set.seats.p1)).toContain("sfx:trapSet@0");
    expect(voiceSent(set.seats.p1)).toEqual([]);
    expect(sent(set.seats.p2)).toContain("sfx:play@0");
    expect(sent(set.seats.p2)).not.toContain("sfx:trapSet@0");
    expect(voiceSent(set.seats.p2)).toEqual([]);
  });

  it("R203 R2734000 firing it: both seats hear the sting and Sheepish's line, which outranks the play it answers (R204)", () => {
    const { fire } = must(scenario ?? undefined, "the scenario");
    for (const seat of [fire.seats.p1, fire.seats.p2]) {
      expect(sent(seat)).toContain("sfx:trapSting@0");
      expect(linesSent(seat)).toContain(`${SHEEPISH}/cast!${String(VOICE_PRIORITY.react)}`);
      expect(voiceSent(seat).map((v) => v.defId)).not.toContain(HIDDEN_DEF_ID);
    }
    const unitLine = voiceSent(fire.seats.p1).find((v) => v.line === "play");
    expect(unitLine?.priority, "the unit's own play line, which the trap's line cuts in on").toBe(VOICE_PRIORITY.play);
  });

  it("R203 R2734000 viewFor names the fired trap to both seats, and the set to the other seat as the client's sentinel", () => {
    const { set, fire } = must(scenario ?? undefined, "the scenario");
    const fired = (view: PlayerView) => view.events.find((e) => e.type === "trapFired");
    expect(fired(fire.after.p1)).toMatchObject({ defId: SHEEPISH, controller: "p1" });
    expect(fired(fire.after.p2)).toEqual(fired(fire.after.p1));
    // Face-down in the backrow after its set, the trap is the sentinel to the other seat (§10.8).
    const setPlay = set.after.p2.events.filter((e) => e.type === "cardPlayed" && e.player === "p1").at(-1);
    expect(setPlay).toMatchObject({ defId: HIDDEN_DEF_ID, instanceId: HIDDEN_DEF_ID });
  });
});

// B47 end to end: the director into the real engine
describe("B47 a trap that answers a play is heard over that play's line", () => {
  let engine: AudioEngine | null = null;

  beforeEach(() => {
    vi.useFakeTimers();
    localStorage.clear();
    resetAudioSettingsForTests();
    writeAudioSettings({ muted: false, voiceOn: true });
  });

  afterEach(() => {
    engine?.dispose();
    engine = null;
    resetAudioSettingsForTests();
    localStorage.clear();
    vi.useRealTimers();
  });

  it("B47 Tempo Timmy into Sheepish: on the controller's seat the Timmy line starts, then Sheepish cuts in and is heard", async () => {
    const factory = fakeContextFactory({ state: "suspended", resumeMode: "run", decodedSeconds: 2 });
    const clock = new FakeClock(5_000);
    const fetch = new FakeFetch();
    engine = createAudioEngine({ createContext: factory.create, speech: fakeSpeech().port, fetchBytes: fetch.fetchBytes, now: clock.now });
    engine.unlock();
    const audio = factory.last();
    const director = createSoundDirector(engine);
    const elapse = async (ms: number): Promise<void> => {
      clock.advance(ms);
      audio.advance(ms / 1000);
      await vi.advanceTimersByTimeAsync(ms);
      await settle();
    };

    // p2's seat: p1 plays #11 Tempo Timmy, and p2's face-down #41 Sheepish answers it (R17).
    const seat = p2View();
    director.onView(seat);
    const next = withEvents(seat, [
      played("core-011", "c11", "p1"),
      summoned("core-011", "c11", "p1"),
      { type: "trapFired", instanceId: "b41", defId: SHEEPISH, controller: "p2", row: "backrow", lane: 2 },
    ]);
    director.onView(next);
    const [pair, trap] = planEntries(next.events, seat, false);
    director.onEntryStart(must(pair, "the play"));
    await settle();
    await elapse(400);
    director.onEntryStart(must(trap, "the trap"));
    await settle();
    await elapse(3_000);

    const lines = engine.log().flatMap((c) => (c.kind === "voice" ? [`${c.defId}-${c.line}:${c.outcome}`] : []));
    expect(lines).toEqual(["core-011-play:file", `${SHEEPISH}-cast:file`]);
    // Decoded lines are 2 s; the noise buffer 1 s; the unlock frame one sample.
    const sources = audio.nodesOf("bufferSource").filter((n) => n.buffer !== null && Math.abs(n.buffer.duration - 2) < 1e-9);
    expect(sources, "two lines started").toHaveLength(2);
    expect(sources[0]?.stopTime, "Timmy's line was stopped early").not.toBeNull();
    expect(sources[1]?.stopTime, "Sheepish's line played out").toBeNull();
  });
});

describe("issue #124 a sweep or a whole-pile impact is voiced condensed", () => {
  function sweptView(): PlayerView {
    return baseView({
      you: emptySide("p1"),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), unit("p2", { instanceId: "e2" }), null, null, null] }),
    });
  }

  it("R8519002 sends one of each sfx for a merged run", () => {
    const { sink, director } = rig();
    const first = sweptView();
    const events: GameEvent[] = ["e1", "e2"].map((targetId) => ({ type: "damage", sourceId: null, targetId, amount: 2, combat: false }));
    director.onView(first);
    const next = withEvents(first, events);
    director.onView(next);
    const { sweep: _sweep, ...entry } = must(entriesOf(next, next.events)[0], "both hits");
    director.onEntryStart({ ...entry, merged: { count: 2, amount: 2, tone: "damage" } });

    const ids = sfxSent(sink).map((cue) => cue.id);
    expect(ids.length, "the run voices something").toBeGreaterThan(0);
    expect(new Set(ids).size, "each sfx id is sent once").toBe(ids.length);
    expect(director.owedCount()).toBe(0);
  });

  it("sends one of each sfx for a sweep entry instead of one per hit", () => {
    const { sink, director } = rig();
    const first = sweptView();
    const events: GameEvent[] = [
      { type: "damage", sourceId: null, targetId: "e1", amount: 2, combat: false },
      { type: "damage", sourceId: null, targetId: "e2", amount: 2, combat: false },
    ];
    director.onView(first);
    const next = withEvents(first, events);
    director.onView(next);
    const entries = entriesOf(next, next.events);
    expect(entries, "both hits play as one sweep").toHaveLength(1);
    expect(entries[0]?.sweep).toBeDefined();

    director.onEntryStart(must(entries[0], "the sweep"));

    const ids = sfxSent(sink).map((cue) => cue.id);
    expect(ids.length, "the sweep voices something").toBeGreaterThan(0);
    expect(new Set(ids).size, "each sfx id is sent once").toBe(ids.length);
    expect(director.owedCount()).toBe(0);
  });

  it("sends one of each sfx for a whole-pile impact entry", () => {
    const { sink, director } = rig();
    const first = baseView({ you: emptySide("p1", { graveyard: [{ instanceId: "g1", defId: "core-003", radiant: false, cost: 2 }, { instanceId: "g2", defId: "core-003", radiant: false, cost: 2 }] }) });
    const degraded = (instanceId: string): GameEvent => ({ type: "degraded", instanceId, defId: "core-003", change: { kind: "cost", delta: -1 } });
    const events: GameEvent[] = [degraded("g1"), degraded("g2")];
    director.onView(first);
    const next = withEvents(first, events);
    director.onView(next);
    const entries = entriesOf(next, next.events);
    expect(entries, "both hits play as one zone impact").toHaveLength(1);
    expect(entries[0]?.zone).toBeDefined();

    director.onEntryStart(must(entries[0], "the zone impact"));

    const ids = sfxSent(sink).map((cue) => cue.id);
    expect(new Set(ids).size, "each sfx id is sent once").toBe(ids.length);
    expect(director.owedCount()).toBe(0);
  });
});

// R655: card effects ride the same path as the lines
describe("R655 a card's effect is sent on its hook's moment, through the director", () => {
  /** #66 The Rock: effect and line on play, effect on death; #5: a cast that is only an effect. */
  const FX_LINES: CardAudioTable = {
    voices: LINES.voices,
    effects: {
      thud: { sfx: "impact", pitch: 0.6, gain: 1 },
      crumble: { sfx: "death", pitch: 1.3, gain: 0.7 },
      zap: { sfx: "castOnDraw", pitch: 1.3, gain: 1 },
    },
    cards: {
      ...LINES.cards,
      "core-066": { kind: "unit", play: { voice: "guard", text: "Rock solid.", effect: "thud" }, death: { effect: "crumble" } },
      "core-005": { kind: "spell", cast: { effect: "zap" } },
    },
    emotes: {},
  };

  function fxRig(): { sink: Recorder; director: SoundDirector } {
    const sink = recorder();
    return { sink, director: createSoundDirector(sink, FX_LINES) };
  }

  it("R655 the runner starting a play sends the effect at the line's moment, and the line CARD_EFFECT_DELAY_MS after it", () => {
    const { sink, director } = fxRig();
    const view = begin(director, [played("core-066", "c1"), summoned("core-066", "c1")]);
    director.onEntryStart(must(entriesOf(view, view.events)[0], "the pair"));

    expect([...sent(sink)].sort()).toEqual(
      [
        "sfx:play@0",
        `effect:core-066/play@${String(VOICE_DELAY_MS)}`,
        `voice:core-066/play@${String(VOICE_DELAY_MS + CARD_EFFECT_DELAY_MS)}`,
        `sfx:summon@${String(PAIR_OFFSET_MS)}`,
      ].sort(),
    );
  });

  it("R655 a hook that is only an effect sends the effect and no line", () => {
    const { sink, director } = fxRig();
    const view = begin(director, [destroyed("core-066", "c1"), played("core-005", "c2")]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    const cards = sent(sink).filter((cue) => !cue.startsWith("sfx:"));
    expect(cards).toEqual([`effect:core-066/death@${String(DEATH_VOICE_DELAY_MS)}`, `effect:core-005/cast@${String(VOICE_DELAY_MS)}`]);
  });

  it("R655 a flushed burst sends one card effect, its most important, beside its one line", () => {
    const { sink, director } = fxRig();
    begin(director, [played("core-066", "c1"), summoned("core-066", "c1"), destroyed("core-066", "c3", "p2"), played("core-005", "c2")]);
    director.onIdle();

    const effects = sink.sent.filter((cue) => cue.kind === "effect");
    // The death answers what just happened (VOICE_PRIORITY.react), so it outranks the play and the cast.
    expect(effects).toEqual([{ kind: "effect", defId: "core-066", hook: "death", delayMs: DEATH_VOICE_DELAY_MS }]);
    expect(linesSent(sink)).toEqual([`core-066/play!${String(VOICE_PRIORITY.play)}`]);
  });

  it("R655 the sentinel sends no effect, even from a table that has one under that name", () => {
    const sink = recorder();
    const poisoned: CardAudioTable = {
      ...FX_LINES,
      cards: { ...FX_LINES.cards, [HIDDEN_DEF_ID]: { kind: "unit", play: { effect: "thud" }, death: { effect: "crumble" } } },
    };
    const director = createSoundDirector(sink, poisoned);
    const view = begin(director, [played(HIDDEN_DEF_ID, HIDDEN_DEF_ID, "p2"), destroyed(HIDDEN_DEF_ID, "c9", "p2")]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    expect(sink.sent.filter((cue) => cue.kind !== "sfx")).toEqual([]);
  });
});

describe("R5188000 a recurring hook's effect every time, its line the first time and then by chance once a turn", () => {
  /** #91 with recurring hooks, each a line and an effect; #5 a Spell whose damage hits. */
  const HOOKED = "core-091";
  const REC_LINES: CardAudioTable = {
    voices: LINES.voices,
    effects: { puff: { sfx: "poof", pitch: 0.7, gain: 1 }, tick: { sfx: "clockTick", pitch: 1, gain: 1 } },
    cards: {
      ...LINES.cards,
      [HOOKED]: {
        kind: "unit",
        whenever: { voice: "guard", text: "Again.", effect: "puff" },
        activate: { voice: "guard", text: "On it.", effect: "tick" },
        hurt: { voice: "guard", text: "Ow.", effect: "puff" },
        hit: { voice: "guard", text: "Take that.", effect: "tick" },
      },
      "core-005": { kind: "spell", cast: { effect: "tick" }, hit: { voice: "plain", text: "Burn.", effect: "tick" } },
    },
    emotes: {},
  };
  const marker = (hook: "whenever" | "activate", sourceId = "ua"): GameEvent => ({
    type: "hookResolving",
    sourceId,
    defId: HOOKED,
    controller: "p1",
    hook,
  });
  const hit = (sourceId: string | null, targetId: string, amount = 1): GameEvent => ({ type: "damage", sourceId, targetId, amount, combat: false });
  const turn = (player: PlayerId, n: number): GameEvent => ({ type: "turnStarted", player, turn: n });
  /** Your #91 (`ua`) and the other seat's (`ub`). */
  const boardView = (units: { ua?: boolean; ub?: boolean } = { ua: true, ub: true }): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [units.ua === true ? unit("p1", { instanceId: "ua", defId: HOOKED }) : null, null, null, null, null] }),
      opponent: emptySide("p2", {
        hand: { count: 4 },
        units: [units.ub === true ? unit("p2", { instanceId: "ub", defId: HOOKED }) : null, null, null, null, null],
      }),
    });

  /** A director over REC_LINES with an rng handing out `draws` (then 0.99), counted. */
  function recRig(draws: number[] = []): { sink: Recorder; director: SoundDirector; drawn: () => number } {
    const sink = recorder();
    let count = 0;
    const rng = (): number => {
      count += 1;
      return draws.shift() ?? 0.99;
    };
    return { sink, director: createSoundDirector(sink, REC_LINES, undefined, undefined, rng), drawn: () => count };
  }

  /** Feeds one action's view (its events after a distinct marker of its own) and flushes it at idle. */
  function step(director: SoundDirector, n: number, events: GameEvent[], view: PlayerView = boardView()): void {
    director.onView(withEvents(view, [mana("p2", n), ...events]));
    director.onIdle();
  }

  it("R5188000 a recurring line speaks the first time, then at most once a turn per card by TRIGGER_LINE_CHANCE; its effect every time", () => {
    // 0.9 >= TRIGGER_LINE_CHANCE stays silent; 0.1 < it speaks.
    expect(0.9).toBeGreaterThanOrEqual(TRIGGER_LINE_CHANCE);
    expect(0.1).toBeLessThan(TRIGGER_LINE_CHANCE);
    const { sink, director, drawn } = recRig([0.9, 0.1]);
    director.onView(boardView());
    const effects = (): number => sink.sent.filter((c) => c.kind === "effect" && c.hook === "whenever").length;
    const said = (): string[] => linesSent(sink).filter((line) => line.startsWith(HOOKED));

    // The first time in the game: it speaks, drawing nothing.
    step(director, 1, [marker("whenever")]);
    expect(said()).toEqual([`${HOOKED}/whenever!${String(VOICE_PRIORITY.recurring)}`]);
    expect([effects(), drawn()]).toEqual([1, 0]);

    // Again this turn: the card has spoken, so its effect plays alone, drawing nothing.
    step(director, 2, [marker("whenever")]);
    expect(said()).toHaveLength(1);
    expect([effects(), drawn()]).toEqual([2, 0]);

    // A new turn: a draw at or over the chance is silent, one under speaks, then the turn is spent.
    step(director, 3, [turn("p2", 4), marker("whenever")]);
    expect(said()).toHaveLength(1);
    expect([effects(), drawn()]).toEqual([3, 1]);
    step(director, 4, [marker("whenever")]);
    expect(said()).toHaveLength(2);
    expect([effects(), drawn()]).toEqual([4, 2]);
    step(director, 5, [marker("whenever")]);
    expect(said()).toHaveLength(2);
    expect([effects(), drawn()]).toEqual([5, 2]);

    // Another hook's first fire speaks even after the card spoke this turn.
    step(director, 6, [marker("activate")]);
    expect(said().at(-1)).toBe(`${HOOKED}/activate!${String(VOICE_PRIORITY.recurring)}`);
    expect(drawn()).toBe(2);
    // The other seat's copy is its own card: its first Whenever speaks too.
    step(director, 7, [marker("whenever", "ub")]);
    expect(said()).toHaveLength(4);
  });

  it("R5188000 a damaged unit gone from its action's view plays no hurt", () => {
    const { sink, director } = recRig();
    director.onView(boardView());
    // It dies of the hit: the view the action ends in holds it no more.
    step(director, 1, [hit(null, "ua", 9), destroyed(HOOKED, "ua")], boardView({ ub: true }));
    expect(sink.sent.filter((c) => c.kind !== "sfx" && (("hook" in c && c.hook === "hurt") || ("line" in c && c.line === "hurt")))).toEqual([]);
    // Its twin takes a hit it survives: it hurts, effect and line.
    step(director, 2, [hit(null, "ub", 1)], boardView({ ub: true }));
    expect(sent(sink).filter((cue) => cue.includes("/hurt"))).toEqual([
      `effect:${HOOKED}/hurt@0`,
      `voice:${HOOKED}/hurt@${String(CARD_EFFECT_DELAY_MS)}`,
    ]);
  });

  it("R5188000 an entry sends one effect per card and hook", () => {
    const { sink, director } = recRig();
    const first = boardView();
    director.onView(first);
    const d1 = hit("ub", "ua");
    const d2 = hit("ua", "ub");
    const view = withEvents(first, [d1, d2]);
    director.onView(view);
    const entry = must(entriesOf(view, [d1])[0], "a damage entry");
    // One entry that animates both hits, as a cleave's or a swing's both sides are.
    director.onEntryStart({ ...entry, events: [d1, d2] });
    const effects = sink.sent.filter((c) => c.kind === "effect").map((c) => `${c.defId}/${"hook" in c ? c.hook : ""}`);
    expect(effects).toEqual([`${HOOKED}/hurt`, `${HOOKED}/hit`]);
    // Each first hurt and hit still speak; only the effect is held to one per entry.
    expect(linesSent(sink).filter((line) => line.startsWith(HOOKED))).toHaveLength(4);
  });

  it("R5188000 a Spell no view holds hits as its own cardPlayed named it, and the sentinel's never", () => {
    const { sink, director } = recRig();
    const first = boardView();
    director.onView(first);
    /** Each entry the runner plans for `events`, started in turn. */
    const animate = (events: GameEvent[], n: number): void => {
      const view = withEvents(first, [mana("p2", n), ...events]);
      director.onView(view);
      for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);
    };
    animate([played("core-005", "s1"), hit("s1", "hero-p2", 3)], 1);
    expect(sent(sink).filter((cue) => cue.includes("core-005/hit"))).toEqual([
      "effect:core-005/hit@0",
      `voice:core-005/hit@${String(CARD_EFFECT_DELAY_MS)}`,
    ]);
    // The other seat's hidden card names nothing, even one this seat's events once named.
    const before = sink.sent.length;
    animate([played(HIDDEN_DEF_ID, "s1", "p2"), hit("s1", "hero-p1", 3)], 2);
    expect(sink.sent.slice(before).filter((c) => c.kind === "effect" && c.hook === "hit")).toEqual([]);
    // A new turn forgets what this one's events named.
    animate([played("core-005", "s2"), turn("p2", 4), hit("s2", "hero-p1", 3)], 3);
    expect(sink.sent.slice(before).filter((c) => c.kind === "effect" && c.hook === "hit")).toEqual([]);
  });
});

describe("R5189001 an attack's own hooks sound for both seats as the attack happens, by the recurring rule", () => {
  /** #91 with "When this attacks" and "After this attacks", each a line and an effect. */
  const HOOKED = "core-091";
  const ATTACK_LINES: CardAudioTable = {
    voices: LINES.voices,
    effects: { puff: { sfx: "poof", pitch: 0.7, gain: 1 }, tick: { sfx: "clockTick", pitch: 1, gain: 1 } },
    cards: {
      ...LINES.cards,
      [HOOKED]: {
        kind: "unit",
        attack: { voice: "guard", text: "Charge." },
        whenAttacks: { voice: "guard", text: "Here I come.", effect: "puff" },
        afterAttack: { voice: "guard", text: "Done.", effect: "tick" },
      },
    },
    emotes: {},
  };
  const marker = (hook: "whenAttacks" | "afterAttack"): GameEvent => ({ type: "hookResolving", sourceId: "ub", defId: HOOKED, controller: "p2", hook });
  const declared: GameEvent = { type: "attackDeclared", attackerId: "ub", targetId: "hero-p1", forced: false };
  const struck: GameEvent = { type: "damage", sourceId: "ub", targetId: "hero-p1", amount: 2, combat: true };
  /** The other seat's #91 (`ub`), which attacks this seat's hero. */
  const boardView = (): PlayerView =>
    baseView({
      you: emptySide("p1", {}),
      opponent: emptySide("p2", { hand: { count: 4 }, units: [unit("p2", { instanceId: "ub", defId: HOOKED }), null, null, null, null] }),
    });

  /** A director over ATTACK_LINES with an rng of 0.99 (silent), counting draws. */
  function recRig(): { sink: Recorder; director: SoundDirector; drawn: () => number } {
    const sink = recorder();
    let count = 0;
    const rng = (): number => {
      count += 1;
      return 0.99;
    };
    return { sink, director: createSoundDirector(sink, ATTACK_LINES, undefined, undefined, rng), drawn: () => count };
  }

  /** Feeds one action's view (its events after a distinct marker of its own) and flushes it at idle. */
  function step(director: SoundDirector, n: number, events: GameEvent[]): void {
    director.onView(withEvents(boardView(), [mana("p2", n), ...events]));
    director.onIdle();
  }

  it("R5189001 an attack's whenAttacks and afterAttack sound for the seat watching the other's card, effect every time, line by the recurring rule", () => {
    const { sink, director, drawn } = recRig();
    director.onView(boardView());
    const effects = (hook: string): number => sink.sent.filter((c) => c.kind === "effect" && c.hook === hook).length;
    const said = (): string[] => linesSent(sink).filter((line) => line.startsWith(HOOKED));
    const recurring = String(VOICE_PRIORITY.recurring);

    // The attack is declared and its "When this attacks" begins: its first time, so it speaks.
    step(director, 1, [declared, marker("whenAttacks")]);
    expect(said()).toEqual([`${HOOKED}/whenAttacks!${recurring}`]);
    expect([effects("whenAttacks"), drawn()]).toEqual([1, 0]);
    // The combat lands and its "After this attacks" begins: that hook's first time speaks too.
    step(director, 2, [struck, marker("afterAttack")]);
    expect(said()).toEqual([`${HOOKED}/whenAttacks!${recurring}`, `${HOOKED}/afterAttack!${recurring}`]);
    expect([effects("afterAttack"), drawn()]).toEqual([1, 0]);
    // Its next attack this turn: the effect plays alone, drawing nothing.
    step(director, 3, [declared, marker("whenAttacks")]);
    expect(said()).toHaveLength(2);
    expect([effects("whenAttacks"), drawn()]).toEqual([2, 0]);
    // The attack hook is the viewer's own pick-up (R655): the other seat's attack never plays it.
    expect(sink.sent.filter((c) => (c.kind === "voice" && c.line === "attack") || (c.kind === "effect" && c.hook === "attack"))).toEqual([]);
  });
});

// #3347: a deck riffles once per action, however many cards went in
describe("#3347 one riffle sounds per action", () => {
  const shuffled = (n: number, player: PlayerId = "p1"): GameEvent => ({
    type: "shuffledIn",
    player,
    instanceId: `s${String(n)}`,
    defId: "core-070",
    position: n,
  });
  const riffles = (sink: Recorder) => sfxSent(sink).filter((cue) => cue.id === "riffle");

  it("#3347 three shuffledIn in one action sound exactly one riffle, after the shuffle's own motion", () => {
    const { sink, director } = rig();
    const view = begin(director, [shuffled(1), shuffled(2), shuffled(3)]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    expect(riffles(sink)).toHaveLength(1);
    expect(riffles(sink)[0]?.delayMs).toBe(RIFFLE_SOUND_DELAY_MS);
  });

  it("#3347 a Trade's traded, shuffledIn and drawn sound one riffle", () => {
    const { sink, director } = rig();
    const view = begin(director, [
      { type: "traded", player: "p1" },
      shuffled(1),
      { type: "drawn", player: "p1", instanceId: "cY", defId: "core-055" },
    ]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    expect(riffles(sink)).toHaveLength(1);
  });

  it("#3347 two actions sound a riffle each", () => {
    const { sink, director } = rig();
    const first = begin(director, [shuffled(1), shuffled(2)]);
    for (const entry of entriesOf(first, first.events)) director.onEntryStart(entry);
    const third = shuffled(3);
    const second = withEvents(first, [...first.events, third]);
    director.onView(second);
    for (const entry of entriesOf(second, [third])) director.onEntryStart(entry);

    expect(riffles(sink)).toHaveLength(2);
  });

  it("#3347 a burst the runner never starts (reduced motion) still sounds its one riffle, from the flush", () => {
    const { sink, director } = rig();
    begin(director, [shuffled(1), shuffled(2), shuffled(3)]);
    director.onIdle();

    expect(riffles(sink)).toHaveLength(1);
  });

  it("#3347 an action that shuffles nothing sounds no riffle", () => {
    const { sink, director } = rig();
    const view = begin(director, [damage(3), healed(2)]);
    for (const entry of entriesOf(view, view.events)) director.onEntryStart(entry);

    expect(riffles(sink)).toEqual([]);
  });
});

describe("R3346000 a collapsed play and summon: the cost impact and the stats thud", () => {
  /** The viewer's Unit `c1` with `attack`/`health`; the catalog names every card a Unit. */
  function pair(costPaid: number, attack: number, health: number): Recorder {
    const sink = recorder();
    const director = createSoundDirector(sink, LINES, () => ({ type: "Unit", tags: [] }));
    const landed = unit("p1", { instanceId: "c1", attack, health, maxHealth: health });
    const board = firstView({ you: emptySide("p1", { units: [null, null, landed, null, null] }) });
    const view = begin(director, [{ ...played("core-004", "c1"), costPaid } as GameEvent, summoned("core-004", "c1")], board);
    const entries = entriesOf(view, view.events);
    expect(entries, "planEntries collapses the pair into one entry").toHaveLength(1);
    director.onEntryStart(must(entries[0], "the pair"));
    return sink;
  }
  const cueOf = (sink: Recorder, id: SfxId) => sfxSent(sink).find((s) => s.id === id);

  it("R3346000 a 1-mana 20/20 gets a light impact and a massive thud, the thud PAIR_OFFSET_MS after the impact", () => {
    const sink = pair(1, 20, 20);
    expect(cueOf(sink, "playImpact")).toMatchObject({ params: { playTier: "light", playType: "unit" }, delayMs: 0 });
    expect(cueOf(sink, "summon")).toMatchObject({ params: { slamTier: "massive" }, delayMs: PAIR_OFFSET_MS });
    expect(cueOf(sink, "impact")).toMatchObject({ params: { impactTier: "giga" }, delayMs: PAIR_OFFSET_MS });
    const impact = cueOf(sink, "playImpact");
    const thud = cueOf(sink, "summon");
    expect((thud?.delayMs ?? 0) - (impact?.delayMs ?? 0)).toBe(PAIR_OFFSET_MS);
  });

  it("R3346000 a 10-mana 1/1 gets a massive impact and a tiny thud with no slam impact under it", () => {
    const sink = pair(10, 1, 1);
    expect(cueOf(sink, "playImpact")).toMatchObject({ params: { playTier: "massive", playType: "unit" }, delayMs: 0 });
    expect(cueOf(sink, "summon")).toMatchObject({ params: { slamTier: "tiny" }, delayMs: PAIR_OFFSET_MS });
    expect(cueOf(sink, "impact")).toBeUndefined();
  });
});

describe("R10182000 the swing", () => {
  const attack: GameEvent = { type: "attackDeclared", attackerId: "u1", targetId: "u6", forced: false };

  it("R10182000 the swing sounds with the strike, and at once when no entry plays", () => {
    const played = rig();
    const view = begin(played.director, [attack]);
    const entry = must(entriesOf(view, view.events)[0], "the lunge");
    played.director.onEntryStart(entry);
    expect(sfxSent(played.sink).find((c) => c.id === "attack")?.delayMs).toBe(Math.round(FX_LUNGE_STRIKE_AT * entry.durationMs));

    const still = rig();
    begin(still.director, [attack]);
    still.director.onIdle();
    expect(sfxSent(still.sink).find((c) => c.id === "attack")?.delayMs).toBe(0);
  });
});
