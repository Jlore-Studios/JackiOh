import { afterEach, describe, expect, it } from "vitest";

import { CROWD_FEEL } from "../game/damageFeel.ts";
import { createCrowdDirector, crowdTick, type CrowdDirector } from "./crowd.ts";
import { createAudioEngine, type MatchFeelAudioEngine } from "./engine.ts";
import { fakeContextFactory, settle, type FakeAudio, type FakeContextFactory, type FakeNode } from "./test/fakeAudio.ts";
import { SCOPE_CLOSE_FADE_S, SFX_RETRIGGER_MS } from "./constants.ts";
import type { AudioEngine } from "./types.ts";
import { must } from "../test/stubServer.ts";

type Scheduled = { ms: number; run: () => void; canceled: boolean };

const engines: AudioEngine[] = [];

afterEach(() => {
  for (const engine of engines.splice(0)) engine.dispose();
});

describe("issue #57 crowd director", () => {
  it("#352 plays no looping bed but keeps the patron murmurs, and resets the quiet period until a staggered damage burst settles", () => {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create });
    engines.push(engine);
    engine.unlock();
    const scheduled: Scheduled[] = [];
    const crowd = createCrowdDirector({
      engine,
      later: (ms, run) => {
        const task = { ms, run, canceled: false };
        scheduled.push(task);
        return () => {
          task.canceled = true;
        };
      },
    });

    crowd.start();
    const audio = factory.last();
    // #352: the ambience bed is gone, so nothing loops. The patrons still murmur between hits.
    expect(audio.nodes.filter((node) => node.kind === "bufferSource")).toHaveLength(0);
    expect(scheduled).toHaveLength(1);
    const firstPatron = scheduled.at(0);
    if (firstPatron === undefined) throw new Error("the crowd must schedule a patron");
    expect(firstPatron.ms).toBeGreaterThanOrEqual(CROWD_FEEL.patronMinMs);
    expect(firstPatron.ms).toBeLessThanOrEqual(CROWD_FEEL.patronMaxMs);
    firstPatron.run();
    const patronPan = audio.nodesOf("stereoPanner").at(-1);
    expect(patronPan).toBeDefined();
    expect(patronPan?.param("pan").settled()).not.toBe(0);
    expect(audio.nodes.filter((node) => node.kind === "bufferSource")).toHaveLength(1);
    const patrons = scheduled.filter((task) => task.ms >= CROWD_FEEL.patronMinMs);
    expect(patrons).toHaveLength(2);
    expect(patrons.at(-1)?.canceled).toBe(false);

    crowd.observeDamage(1);
    crowd.observeDamage(5);
    expect(scheduled.filter((task) => task.ms === CROWD_FEEL.reactionDebounceMs)).toHaveLength(0);
    // Entries 300 ms apart each move the 400 ms quiet period, or the 15 would cheer before the 25 lands.
    crowd.observeDamage(8);
    crowd.observeDamage(15);
    crowd.observeDamage(25);
    const reaction = scheduled.filter((task) => task.ms === CROWD_FEEL.reactionDebounceMs);
    expect(reaction.filter((task) => !task.canceled)).toHaveLength(1);
    reaction.at(-1)?.run();
    expect(audio.nodes.filter((node) => node.kind === "bufferSource")).toHaveLength(2);
    const filters = audio.nodes.filter((node) => node.kind === "biquad");
    expect(filters.at(-1)?.param("frequency").settled()).toBe(270); // 25 is GIGA's roar, not 8's ooh.
    const reactionPan = audio.nodesOf("stereoPanner").at(-1);
    expect(reactionPan).toBeDefined();
    expect(reactionPan?.param("pan").settled()).not.toBe(0);

    const applause = scheduled.find((task) => task.ms === CROWD_FEEL.applauseDelayMs && !task.canceled);
    if (applause === undefined) throw new Error("GIGA roar must schedule an applause tail");
    applause.run();
    expect(audio.nodes.filter((node) => node.kind === "bufferSource")).toHaveLength(3);
    expect(audio.nodes.some((node) => node.kind === "bufferSource" && node.loop)).toBe(false);

    const before = scheduled.length;
    crowd.end();
    // #352: nothing to fade, so ending schedules nothing. It stops the patrons, and a hit after it
    // draws no reaction.
    expect(scheduled).toHaveLength(before);
    expect(scheduled.filter((task) => task.ms >= CROWD_FEEL.patronMinMs).at(-1)?.canceled).toBe(true);
    crowd.observeDamage(25);
    expect(scheduled).toHaveLength(before);
    crowd.dispose();
    expect(audio.violations).toEqual([]);
  });

  it("#352 the engine's crowd output carries the crowd bus and no ambience bus", () => {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create });
    engines.push(engine);
    expect(engine.crowdOutput()).toBeNull();
    engine.unlock();
    const output = engine.crowdOutput();
    if (output === null) throw new Error("unlocked engine must expose its crowd output");
    expect(Object.keys(output).sort()).toEqual(["context", "crowd"]);
  });
});

describe("background: the page hides mid-game and comes back (issue #2034)", () => {
  type Task = Scheduled & { ran: boolean };

  function rig(): { factory: FakeContextFactory; engine: MatchFeelAudioEngine; crowd: CrowdDirector; tasks: Task[] } {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create, lifecycle: null, speech: null });
    engines.push(engine);
    engine.unlock();
    const tasks: Task[] = [];
    const crowd = createCrowdDirector({
      engine,
      later: (ms, run) => {
        const task = { ms, run, canceled: false, ran: false };
        tasks.push(task);
        return () => {
          task.canceled = true;
        };
      },
    });
    crowd.start();
    return { factory, engine, crowd, tasks };
  }

  /** Fires every timer now due (the ones it schedules wait for the next call). */
  function due(tasks: Task[]): void {
    for (const task of tasks.filter((t) => !t.canceled && !t.ran)) {
      task.ran = true;
      task.run();
    }
  }

  function heard(audio: FakeAudio, crowdBus: FakeNode): FakeNode[] {
    return audio.startedSources().filter((n) => audio.reaches(n, crowdBus));
  }

  function crowdBusOf(engine: MatchFeelAudioEngine, audio: FakeAudio): FakeNode {
    const output = engine.crowdOutput();
    if (output === null) throw new Error("an unlocked engine exposes its crowd output");
    return audio.nodeOf(output.crowd);
  }

  it("background: patrons and reactions that come due on a suspended or interrupted context are dropped, never saved up for the resume", async () => {
    const r = rig();
    const audio = r.factory.last();
    const bus = crowdBusOf(r.engine, audio);
    // A GIGA hit lands, then the page hides and the OS stops the context inside its quiet period.
    r.crowd.observeDamage(25);
    for (const state of ["suspended", "interrupted"] as const) {
      audio.state = state;
      // The patron and the roar come due on the stopped clock and are dropped …
      due(r.tasks);
      // … and a hit asked for now draws nothing, not even a quiet period.
      const before = r.tasks.length;
      r.crowd.observeDamage(25);
      expect(r.tasks).toHaveLength(before);
    }
    expect(heard(audio, bus)).toEqual([]);
    // The murmurs keep their rhythm for when sound comes back.
    expect(r.tasks.filter((t) => t.ms >= CROWD_FEEL.patronMinMs && !t.canceled && !t.ran)).toHaveLength(1);

    // The next tap resumes the context: nothing held back plays as a burst …
    r.engine.unlock();
    await settle();
    expect(r.engine.state()).toBe("running");
    due(r.tasks);
    // … only the one patron now due murmurs.
    expect(heard(audio, bus)).toHaveLength(1);
    expect(audio.violations).toEqual([]);
  });

  it("R4512000 the crowd stays quiet while the page is hidden and murmurs again on return", () => {
    let visibility: DocumentVisibilityState = "visible";
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({
      createContext: factory.create,
      lifecycle: null,
      speech: null,
      visibility: () => visibility,
    });
    engines.push(engine);
    engine.unlock();
    const tasks: Task[] = [];
    const crowd = createCrowdDirector({
      engine,
      later: (ms, run) => {
        const task = { ms, run, canceled: false, ran: false };
        tasks.push(task);
        return () => {
          task.canceled = true;
        };
      },
    });
    crowd.start();
    const audio = factory.last();
    const bus = crowdBusOf(engine, audio);
    // A GIGA hit, then the tab hides with the context still running.
    crowd.observeDamage(25);
    visibility = "hidden";
    // The patron and the roar come due on the hidden page and are dropped …
    due(tasks);
    // … and a hit asked for now draws nothing, not even a quiet period.
    const before = tasks.length;
    crowd.observeDamage(25);
    expect(tasks).toHaveLength(before);
    expect(heard(audio, bus)).toEqual([]);
    // The murmur loop keeps its rhythm for when the page shows again.
    expect(tasks.filter((t) => t.ms >= CROWD_FEEL.patronMinMs && !t.canceled && !t.ran)).toHaveLength(1);

    // The tab shows again: nothing held back plays as a burst …
    visibility = "visible";
    due(tasks);
    // … only the one patron now due murmurs.
    expect(heard(audio, bus)).toHaveLength(1);
    expect(audio.violations).toEqual([]);
  });

  it("background: after the OS closed the context and the tap rebuilt it, the crowd plays on the new context", async () => {
    const r = rig();
    const closed = r.factory.last();
    const oldBus = crowdBusOf(r.engine, closed);
    closed.state = "closed";
    due(r.tasks);

    r.engine.unlock();
    await settle();
    const audio = r.factory.last();
    expect(audio).not.toBe(closed);
    const bus = crowdBusOf(r.engine, audio);
    due(r.tasks);
    expect(heard(audio, bus)).toHaveLength(1);
    r.crowd.observeDamage(25);
    due(r.tasks);
    expect(heard(audio, bus)).toHaveLength(3);
    expect(heard(closed, oldBus)).toEqual([]);
    expect(audio.violations).toEqual([]);
    expect(closed.violations).toEqual([]);
  });
});

describe("R5633000 a board that leaves cuts the crowd it started", () => {
  type Chain = { source: FakeNode; gain: FakeNode };
  /** The engine and director as useGameAudio makes them; `roar()` lands a GIGA hit, runs its quiet period and returns the new roar's nodes. */
  function crowdRig(): { audio: FakeAudio; crowd: CrowdDirector; roar: () => Chain } {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create, lifecycle: null, speech: null });
    engines.push(engine);
    engine.unlock();
    const tasks: Scheduled[] = [];
    const crowd = createCrowdDirector({
      engine,
      later: (ms, run) => {
        const task = { ms, run, canceled: false };
        tasks.push(task);
        return () => {
          task.canceled = true;
        };
      },
    });
    crowd.start();
    const audio = factory.last();
    const roar = (): Chain => {
      crowd.observeDamage(25);
      must(tasks.filter((t) => t.ms === CROWD_FEEL.reactionDebounceMs && !t.canceled).at(-1), "the quiet period").run();
      const filter = must(audio.nodesOf("biquad").filter((n) => n.param("frequency").settled() === 270).at(-1), "the roar's filter");
      const gain = must(filter.connections.find((c): c is FakeNode => "kind" in c && c.kind === "gain"), "the roar's gain");
      const source = must(audio.nodesOf("bufferSource").find((n) => n.connections.includes(filter)), "the roar's source");
      return { source, gain };
    };
    return { audio, crowd, roar };
  }

  it("R5633000 a crowd reaction still sounding when the director is disposed ramps to silence and stops; one already over is left alone", () => {
    const r = crowdRig();
    const over = r.roar();
    r.audio.advance(CROWD_FEEL.reactionMs.roar / 1000);
    expect(over.source.ended).toBe(true);

    const live = r.roar();
    r.audio.advance(0.1);
    const t = r.audio.currentTime;
    r.crowd.dispose();
    expect(live.gain.param("gain").targets().at(-1)).toMatchObject({ value: 0, timeConstant: SCOPE_CLOSE_FADE_S / 3 });
    expect(live.source.stopTime).toBeCloseTo(t + SCOPE_CLOSE_FADE_S);
    expect(over.gain.param("gain").targets()).toEqual([]);
    expect(r.audio.violations).toEqual([]);
  });

  it("R5633000 a crowd reaction sounding at end() plays on, and is cut when the board then leaves", () => {
    const r = crowdRig();
    const start = r.audio.currentTime;
    const roar = r.roar();
    r.crowd.end();
    expect(roar.gain.param("gain").targets()).toEqual([]);
    expect(roar.source.stopTime).toBeCloseTo(start + CROWD_FEEL.reactionMs.roar / 1000);

    r.audio.advance(0.1);
    r.crowd.dispose();
    expect(roar.gain.param("gain").targets().at(-1)).toMatchObject({ value: 0, timeConstant: SCOPE_CLOSE_FADE_S / 3 });
    expect(r.audio.violations).toEqual([]);
  });
});

describe("R8890000 the crowd ends once the board has shown the result", () => {
  function rig(): { crowd: CrowdDirector; run: (ms: number) => void; heard: () => number[] } {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create, lifecycle: null, speech: null });
    engines.push(engine);
    engine.unlock();
    const tasks: Scheduled[] = [];
    const crowd = createCrowdDirector({
      engine,
      later: (ms, run) => {
        const task = { ms, run, canceled: false };
        tasks.push(task);
        return () => {
          task.canceled = true;
        };
      },
    });
    crowd.start();
    const audio = factory.last();
    return {
      crowd,
      /** Fires the newest waiting timer of `ms`, if one still waits. */
      run: (ms) => {
        const task = tasks.filter((t) => t.ms === ms && !t.canceled).at(-1);
        if (task === undefined) return;
        task.canceled = true;
        task.run();
      },
      heard: () => audio.nodesOf("biquad").map((n) => n.param("frequency").settled()),
    };
  }

  it("R8890000 a reaction waiting at end() still plays, with its applause", () => {
    const waiting = rig();
    waiting.crowd.observeDamage(25);
    waiting.crowd.end();
    waiting.run(CROWD_FEEL.reactionDebounceMs);
    waiting.run(CROWD_FEEL.applauseDelayMs);
    expect(waiting.heard()).toEqual([270, 360]);

    const roaring = rig();
    roaring.crowd.observeDamage(25);
    roaring.run(CROWD_FEEL.reactionDebounceMs);
    roaring.crowd.end();
    roaring.run(CROWD_FEEL.applauseDelayMs);
    expect(roaring.heard()).toEqual([270, 360]);
  });

  it("R8890000 a reaction or tail waiting when the board leaves never plays, before or after end()", () => {
    for (const ended of [false, true]) {
      const waiting = rig();
      waiting.crowd.observeDamage(25);
      if (ended) waiting.crowd.end();
      waiting.crowd.dispose();
      waiting.run(CROWD_FEEL.reactionDebounceMs);
      expect(waiting.heard()).toEqual([]);

      const roaring = rig();
      roaring.crowd.observeDamage(25);
      roaring.run(CROWD_FEEL.reactionDebounceMs);
      if (ended) roaring.crowd.end();
      roaring.crowd.dispose();
      roaring.run(CROWD_FEEL.applauseDelayMs);
      expect(roaring.heard()).toEqual([270]);
    }
  });
});

describe("B54 the crowd slider's tick", () => {
  function running(options: { visibility?: () => DocumentVisibilityState } = {}): { engine: MatchFeelAudioEngine; factory: FakeContextFactory } {
    const factory = fakeContextFactory({ state: "running" });
    const engine = createAudioEngine({ createContext: factory.create, ...options });
    engines.push(engine);
    engine.unlock();
    return { engine, factory };
  }

  const sources = (audio: FakeAudio): FakeNode[] => audio.nodes.filter((node) => node.kind === "bufferSource");

  it("B54 connects one murmur to the crowd output it is given", () => {
    const { engine, factory } = running();
    expect(crowdTick(engine, 0)).toBe(true);
    const audio = factory.last();
    expect(sources(audio)).toHaveLength(1);
    const crowd = must(engine.crowdOutput(), "the crowd output").crowd;
    const panner = must(audio.nodesOf("stereoPanner").at(-1), "the murmur's panner");
    expect(panner.connections.some((target) => (target as FakeNode).proxy === crowd)).toBe(true);
    expect(panner.param("pan").settled()).toBe(0);
  });

  it("B54 R4512000 plays nothing when crowdOutput is null, the page is hidden, or the engine has no crowd bus", () => {
    const hidden = running({ visibility: () => "hidden" });
    expect(crowdTick(hidden.engine, 0)).toBe(false);
    expect(sources(hidden.factory.last())).toHaveLength(0);

    const stub = { crowdOutput: () => null } as unknown as AudioEngine;
    expect(crowdTick(stub, 0)).toBe(false);
    expect(crowdTick({} as AudioEngine, 0)).toBe(false);
  });

  it("B54 plays nothing on a context that is not running", () => {
    const factory = fakeContextFactory({ state: "suspended", resumeMode: "stay" });
    const engine = createAudioEngine({ createContext: factory.create });
    engines.push(engine);
    engine.unlock();
    const before = sources(factory.last()).length; // the unlock's own silent buffer, if any
    expect(crowdTick(engine, 0)).toBe(false);
    expect(sources(factory.last())).toHaveLength(before);
  });

  it("B54 two ticks inside SFX_RETRIGGER_MS play one sound", () => {
    const { engine, factory } = running();
    expect(crowdTick(engine, 0)).toBe(true);
    expect(crowdTick(engine, SFX_RETRIGGER_MS - 1)).toBe(false);
    expect(sources(factory.last())).toHaveLength(1);
    expect(crowdTick(engine, SFX_RETRIGGER_MS)).toBe(true);
    expect(sources(factory.last())).toHaveLength(2);
  });

  it("B54 disconnects every node it made when the murmur ends", () => {
    const { engine, factory } = running();
    crowdTick(engine, 0);
    const audio = factory.last();
    const made = audio.nodes.filter((node) => ["bufferSource", "biquad", "gain", "stereoPanner"].includes(node.kind) && node.index > 0);
    const murmur = made.filter((node) => node.connections.length > 0 || node.kind === "bufferSource");
    const before = new Map(murmur.map((node) => [node, node.disconnects]));
    audio.advance(1);
    const mine = murmur.filter((node) => node.disconnects > (before.get(node) ?? 0));
    expect(mine.map((node) => node.kind).sort()).toEqual(["biquad", "bufferSource", "gain", "stereoPanner"].sort());
  });
});
