// A fight's lines by themselves (R9967000), with a floor and a clock of the test's own: how often, and when not.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { GameEvent } from "@jackioh/shared";

import { PAIR_OFFSET_MS } from "../../audio/constants.ts";
import { SOUND_TABLES } from "../../audio/soundTables.ts";
import { setSoundTablesForTests } from "../../audio/soundTablesLoader.ts";
import type { SoundSink, VoicePriority } from "../../audio/types.ts";
import { voiceKey } from "../../audio/voiceData.ts";
import { createVoiceFloor, type VoiceFloor } from "../../audio/voiceFloor.ts";
import { bgConstants, bgContent } from "../content.ts";
import { newEventsSince } from "../../game/animations.ts";
import { endsFight, playbackOf } from "../playback.ts";
import { fightWhere } from "../test/fixtures.ts";
import { ATTACK_LINE_CHANCE, FLOOR, LINE_TRAIL_MS } from "./config.ts";
import { createFightLines } from "./fightLines.ts";
import { createLineDice } from "./lineDice.ts";

const BLOW: GameEvent = { type: "attackDeclared", attackerId: "u1", targetId: "u2", forced: false };
const LONG_MS = 60_000;

let speaking = false;
let floor: VoiceFloor;

beforeEach(() => {
  speaking = false;
  setSoundTablesForTests(SOUND_TABLES);
  floor = createVoiceFloor({ speaking: () => speaking, subscribeSpeaking: () => () => undefined });
});

afterEach(() => {
  setSoundTablesForTests(null);
});

const units = (top: boolean): string[] =>
  Object.values(bgContent().units).flatMap((unit) => (unit !== undefined && unit.tier >= bgConstants().tierMax === top ? [unit.def] : []));

const lines = (seed: number) => createFightLines(floor, createLineDice(seed), () => 0);

describe("the lines of a fight", () => {
  it("R9967000 about a quarter of the attacks speak where there is time and nobody talks", () => {
    let attacks = 0;
    let spoken = 0;
    for (let seed = 1; seed <= 12; seed += 1) {
      const fight = lines(seed);
      fight.onView(LONG_MS);
      for (const def of units(false)) {
        attacks += 1;
        if (fight.onAttack(BLOW, def).length > 0) spoken += 1;
      }
    }
    expect(attacks).toBeGreaterThan(1000);
    expect(spoken / attacks).toBeCloseTo(ATTACK_LINE_CHANCE, 1);
  });

  it("R9967000 a Tier 6 Unit's attack always speaks, but not in a step too short for it or over another line", () => {
    const [unit = ""] = units(true);
    const fight = lines(1);
    fight.onView(LONG_MS);
    expect(fight.onAttack(BLOW, unit)).toMatchObject([{ kind: "voice", defId: unit, line: "attack", priority: FLOOR.card }]);
    fight.onView(100);
    expect(fight.onAttack(BLOW, unit)).toEqual([]);
    fight.onView(LONG_MS);
    speaking = true;
    expect(fight.onAttack(BLOW, unit)).toEqual([]);
  });

  it("R9967000 the blow that ends the fight speaks whatever the time, and it alone is told apart", () => {
    const { fight } = fightWhere((one) => one.result.attacks > 3);
    const playback = playbackOf(fight);
    if (playback.kind !== "steps") throw new Error(playback.kind);
    const blows = playback.views.flatMap((view, at) =>
      newEventsSince(playback.views[at - 1]?.events ?? [], view.events).filter((event) => event.type === "attackDeclared"),
    );
    expect(blows.map(endsFight)).toEqual(blows.map((_, at) => at === blows.length - 1));
    const [unit = ""] = units(false);
    const last = blows.at(-1);
    if (last === undefined) throw new Error("no blow");
    const said = lines(1);
    said.onView(0);
    speaking = true;
    expect(said.onAttack(last, unit).at(-1)).toMatchObject({ defId: unit, line: "attack", priority: FLOOR.ending });
  });

  it("R9967001 a line that finds the floor taken waits no longer than its step", () => {
    vi.useFakeTimers();
    const ask = vi.spyOn(floor, "ask");
    const out = { playVoice: vi.fn(() => true) } as unknown as SoundSink;
    const [unit = ""] = units(false);
    const fight = lines(1);
    fight.onView(100);
    fight.speak(out, { defId: unit, line: "death", delayMs: 0, priority: FLOOR.trap });
    expect(ask.mock.calls[0]?.[0]).toMatchObject({ priority: FLOOR.card, waitMs: 0 });
    vi.useRealTimers();
  });

  it("R9967000 an attack's line the board starts too late to end near its step is let go, and the fight's last is not", () => {
    vi.useFakeTimers();
    const [unit = ""] = units(true);
    const long = SOUND_TABLES.voiceManifest.files[voiceKey(unit, "attack")]?.ms ?? 0;
    const playVoice = vi.fn(() => true);
    const out = { playVoice } as unknown as SoundSink;
    const fight = lines(1);
    // Just time for the line as `onAttack` hears of it, and none for the second blow of an entry.
    fight.onView(long - LINE_TRAIL_MS);
    const [cue] = fight.onAttack(BLOW, unit);
    expect(cue).toMatchObject({ kind: "voice", delayMs: 0 });
    const say = (delayMs: number, priority: VoicePriority): void => {
      fight.speak(out, { defId: unit, line: "attack", delayMs, priority });
      vi.runAllTimers();
    };
    say(PAIR_OFFSET_MS, FLOOR.card);
    expect(playVoice).not.toHaveBeenCalled();
    say(0, FLOOR.card);
    expect(playVoice).toHaveBeenCalledTimes(1);
    say(PAIR_OFFSET_MS, FLOOR.ending);
    expect(playVoice).toHaveBeenLastCalledWith(unit, "attack", PAIR_OFFSET_MS, FLOOR.ending);
    vi.useRealTimers();
  });
});
