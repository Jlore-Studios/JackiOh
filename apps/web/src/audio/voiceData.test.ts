// docs/polish/2-sound.md B41 to B43, R655: `voiceData.ts`'s lookups (B41, B43), the `card-audio.json5`
// parser (B42) and its layout; word limits and coverage are B33, B34's. `withVoiceText` joins in
// `voice-text.json`'s words (from card-text.yaml, #2498).

import { readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import type { PlayerView } from "@jackioh/shared";
import JSON5 from "json5";
import { beforeEach, describe, expect, it } from "vitest";

import { HIDDEN_DEF_ID } from "./constants.ts";
import type { CardAudioTable } from "./types.ts";
import {
  CARD_AUDIO,
  SOUND_TABLES,
  type CatalogTypes,
  parseCardAudio,
  withVoiceText,
} from "./soundTables.ts";
import { parseCardAudioText } from "./test/cardAudioText.ts";
import {
  effectsFor,
  emoteLineFor,
  emoteVoiceDef,
  entryFor,
  hookFor,
  hookLines,
  lineFor,
  pickLine,
  shownCardsOfView,
  unseenLines,
  voiceKey,
  voiceKeysForView,
  voiceUrl,
} from "./voiceData.ts";
import { baseView, card, emptySide, faceDownBackrow, faceUpBackrow, resetIds, unit } from "../test/fixtures.ts";

const here = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(here, "../../../..");
const AUDIO_PATH = resolve(here, "card-audio.json5");
const VOICE_TEXT_PATH = resolve(here, "voice-text.json");
const CATALOG_PATH = resolve(REPO, "crates/cards/catalog.json");

const SHIPPED_CATALOG = JSON.parse(readFileSync(CATALOG_PATH, "utf8")) as Record<string, { type: string; lookOf?: string }>;
/** The cards the file voices. R9249053: a Battlegrounds rewrite has its original's entry and none of its own. */
const VOICED_IDS = Object.keys(SHIPPED_CATALOG).filter((id) => SHIPPED_CATALOG[id]?.lookOf === undefined);
/** The shipped lines' words, as crates/tools/tests/export_card_text.rs writes them. */
const VOICE_TEXT = JSON.parse(readFileSync(VOICE_TEXT_PATH, "utf8")) as unknown;

function shippedText(): string {
  return readFileSync(AUDIO_PATH, "utf8");
}

type RawTable = {
  voices: Record<string, Record<string, unknown>>;
  effects: Record<string, Record<string, unknown>>;
  cards: Record<string, Record<string, unknown>>;
};

/** A fresh copy of the shipped file, as raw JSON5 data. */
function shippedRaw(): RawTable {
  return JSON5.parse<RawTable>(shippedText());
}

/** A tiny catalog: one card of each type the parser maps, by the type the shipped one gives it. */
const CATALOG: CatalogTypes = {
  "core-004": { type: "Unit" },
  "core-005": { type: "Spell" },
  "core-006": { type: "Field Spell" },
  "core-018": { type: "Field Trap" },
  "core-041": { type: "Trap" },
};

const SAY = { say: "Rocko (English (US))", rate: 215, pbas: 50, pmod: 45, web: { pitch: 1, rate: 1.15 }, gain: 1.22 };
const CRONE = { say: "Grandma (English (US))", rate: 170, pbas: 50, pmod: 40, web: { pitch: 1.1, rate: 0.9 } };

/** A small file for one malformed edit at a time. */
function fixture(): RawTable {
  return {
    voices: { hustler: { ...SAY }, crone: { ...CRONE } },
    effects: {
      thud: { sfx: "impact", pitch: 0.6, params: { amount: 8 } },
      zip: { sfx: "whoosh" },
    },
    cards: {
      "core-004": {
        play: { voice: "hustler", text: "Double or nothing, baby!" },
        attack: { effect: "zip" },
        death: { voice: "hustler", text: "House always wins.", effect: "thud" },
      },
      "core-005": { cast: { voice: "crone", text: "Hoarding is self care." } },
      "core-018": { cast: { effect: "thud" } },
    },
  };
}

function parseError(raw: unknown, catalog: CatalogTypes = CATALOG): string {
  try {
    parseCardAudio(raw, catalog);
  } catch (error) {
    return (error as Error).message;
  }
  return "(no error)";
}

function textError(source: string): string {
  try {
    parseCardAudioText(source, CATALOG);
  } catch (error) {
    return (error as Error).message;
  }
  return "(no error)";
}

beforeEach(() => {
  resetIds();
});

describe("B41 voiceKey, voiceUrl and lineFor", () => {
  it("B41 voiceKey joins a defId and a line, including a defId that has dashes of its own", () => {
    expect(voiceKey("core-004", "play")).toBe("core-004-play");
    expect(voiceKey("core-051-1", "cast")).toBe("core-051-1-cast");
    expect(voiceKey("core-t-sheep", "death")).toBe("core-t-sheep-death");
    expect(voiceKey("core-012", "attack")).toBe("core-012-attack");
  });

  it("B41 voiceUrl serves a key from audio/voice/ with its manifest hash under the app's base URL (#4393)", () => {
    expect(voiceUrl("core-004-play", "0123456789abcdef")).toBe(
      `${import.meta.env.BASE_URL}audio/voice/core-004-play.m4a?v=0123456789abcdef`,
    );
    expect(voiceUrl("core-051-1-cast", "0123456789abcdef")).toBe(
      "/audio/voice/core-051-1-cast.m4a?v=0123456789abcdef",
    );
  });

  it("#4393 no source outside voiceData.ts and musicData.ts builds an audio/voice/ or audio/music/ path", () => {
    function findSourceFiles(dir: string): string[] {
      return readdirSync(dir).flatMap((name) => {
        const full = join(dir, name);
        if (statSync(full).isDirectory()) {
          if (name === "test" || name === "__tests__" || name === "fixtures") return [];
          return findSourceFiles(full);
        }
        if (!name.endsWith(".ts") && !name.endsWith(".tsx")) return [];
        if (name.includes(".test.") || name.includes(".spec.")) return [];
        if (name === "voiceData.ts" || name === "musicData.ts") return [];
        return [full];
      });
    }

    const srcDir = resolve(here, "..");
    const files = findSourceFiles(srcDir);
    expect(files.length).toBeGreaterThan(10);
    const offending: string[] = [];
    for (const file of files) {
      const content = readFileSync(file, "utf8");
      if (content.includes("audio/voice/") || content.includes("audio/music/")) {
        offending.push(file);
      }
    }
    expect(offending).toEqual([]);
  });

  it("B41 lineFor gives a unit's play and death text in the voice each hook names", () => {
    const entry = CARD_AUDIO.cards["core-004"];
    if (
      entry?.kind !== "unit" ||
      entry.play?.voice === undefined ||
      entry.death?.voice === undefined ||
      !("text" in entry.play) ||
      !("text" in entry.death)
    ) {
      throw new Error("core-004 should be a unit with a play and a death line in the shipped file");
    }

    expect(lineFor(CARD_AUDIO, "core-004", "play")).toEqual({ text: entry.play.text, persona: CARD_AUDIO.voices[entry.play.voice] });
    expect(lineFor(CARD_AUDIO, "core-004", "death")).toEqual({ text: entry.death.text, persona: CARD_AUDIO.voices[entry.death.voice] });
  });

  it("B41 R5526000 lineFor speaks core-016 in a voice of its own, hustler-hitman: the hustler's lead pack, slower and lower", () => {
    // Personas: core-016 is `hustler-hitman` (R655); since R5526000 both are Kokoro blends.
    const entry = CARD_AUDIO.cards["core-016"];
    if (entry?.kind !== "spell" || entry.cast?.voice === undefined || !("text" in entry.cast)) {
      throw new Error("core-016 should be a spell with a cast line");
    }
    const hustler = CARD_AUDIO.voices.hustler;
    const hitman = CARD_AUDIO.voices["hustler-hitman"];
    if (hustler?.backend !== "kokoro" || hitman?.backend !== "kokoro") throw new Error("hustler and hustler-hitman should be Kokoro voices");

    const spoken = lineFor(CARD_AUDIO, "core-016", "cast");

    expect(entry.cast.voice).toBe("hustler-hitman");
    expect(spoken?.text).toBe(entry.cast.text);
    expect(spoken?.persona).toEqual(hitman);
    expect(Object.keys(hitman.blend)[0]).toBe(Object.keys(hustler.blend)[0]);
    expect(hitman.speed).toBeLessThan(hustler.speed);
    expect(hitman.semitones).toBeLessThan(hustler.semitones);
  });

  it("B41 lineFor returns the named voice whole, gain included, on a table of its own", () => {
    const table = parseCardAudio(fixture(), CATALOG);

    expect(lineFor(table, "core-004", "death")).toEqual({ text: "House always wins.", persona: SAY });
    expect(lineFor(table, "core-005", "cast")).toEqual({ text: "Hoarding is self care.", persona: CRONE });
  });

  it("B41 lineFor is null for the sentinel, an unknown id, a hook the card's kind does not have, and an effect alone", () => {
    expect(lineFor(CARD_AUDIO, HIDDEN_DEF_ID, "play")).toBeNull();
    expect(lineFor(CARD_AUDIO, HIDDEN_DEF_ID, "cast")).toBeNull();
    expect(lineFor(CARD_AUDIO, "core-999", "play")).toBeNull();
    expect(lineFor(CARD_AUDIO, "toString", "play")).toBeNull();
    // A unit has no cast line; a spell and a trap have neither a play nor a death line.
    expect(lineFor(CARD_AUDIO, "core-004", "cast")).toBeNull();
    expect(lineFor(CARD_AUDIO, "core-005", "play")).toBeNull();
    expect(lineFor(CARD_AUDIO, "core-005", "death")).toBeNull();
    expect(lineFor(CARD_AUDIO, "core-041", "death")).toBeNull();
    expect(lineFor(CARD_AUDIO, "core-041", "cast")).not.toBeNull();
    // An effect-only attack hook has no line; every shipped unit's has one (#103).
    const table = parseCardAudio(fixture(), CATALOG);
    expect(hookFor(table, "core-004", "attack")).toEqual({ effect: "zip" });
    expect(lineFor(table, "core-004", "attack")).toBeNull();
  });

  it("R1088 parses a trigger list; lineFor reads trigger2", () => {
    const raw = fixture();
    raw.cards["core-006"] = {
      cast: { voice: "crone", text: "Drink up, dearie." },
      trigger: { voice: "crone", lines: ["First.", "Second.", "Third."] },
    };
    const table = parseCardAudio(raw, CATALOG);

    expect(hookFor(table, "core-006", "trigger")).toEqual({
      voice: "crone",
      lines: ["First.", "Second.", "Third."],
    });
    expect(lineFor(table, "core-006", "trigger2")).toEqual({ text: "Second.", persona: CRONE });
    expect(lineFor(table, "core-006", "trigger4")).toBeNull();
    expect(lineFor(table, "core-006", "trigger")).toBeNull();
    expect(lineFor(table, "core-005", "trigger1")).toBeNull();
    expect(parseError(raw)).toBe("(no error)");
  });
});

describe("B42 parseCardAudio", () => {
  it("B42 accepts the shipped card-audio.json5, adding only each card's kind and each effect's default pitch and gain", () => {
    const raw = withVoiceText(shippedRaw(), VOICE_TEXT) as RawTable;
    const parsed = parseCardAudioText(shippedText(), SHIPPED_CATALOG, VOICE_TEXT);
    const kindOf = (type: string): string => (type === "Unit" ? "unit" : type.endsWith("Spell") ? "spell" : "trap");

    expect(parsed.voices).toEqual(raw.voices);
    expect(parsed.effects).toEqual(
      Object.fromEntries(Object.entries(raw.effects).map(([name, effect]) => [name, { pitch: 1, gain: 1, ...effect }])),
    );
    expect(parsed.cards).toEqual(
      Object.fromEntries(
        Object.entries(raw.cards).map(([id, entry]) => [id, { kind: kindOf(SHIPPED_CATALOG[id]?.type ?? ""), ...entry }]),
      ),
    );
    expect(parseCardAudio(raw, SHIPPED_CATALOG)).toEqual(parsed);
  });

  it("B42 names the path and the problem of a malformed table", () => {
    expect(parseError([])).toBe("card-audio.json5: (root): must be an object");

    // A version key, and a personas section, are a layout error.
    const versioned = { version: 1, ...fixture() };
    expect(parseError(versioned)).toBe(
      "card-audio.json5: (root): must hold voices, effects, cards, in that order (found version, voices, effects, cards)",
    );

    const unknownVoice = fixture();
    unknownVoice.cards["core-004"] = { ...unknownVoice.cards["core-004"], play: { voice: "nobody", text: "Hi." } };
    expect(parseError(unknownVoice)).toBe('card-audio.json5: cards.core-004.play.voice: unknown voice "nobody"');

    const spellWithPlay = fixture();
    spellWithPlay.cards["core-005"] = { ...spellWithPlay.cards["core-005"], play: { voice: "crone", text: "Hi." } };
    expect(parseError(spellWithPlay)).toBe("card-audio.json5: cards.core-005.play: a spell has no play hook");

    // A per-card kind is no hook.
    const kinded = fixture();
    kinded.cards["core-004"] = { kind: "unit", ...kinded.cards["core-004"] };
    expect(parseError(kinded)).toBe(
      "card-audio.json5: cards.core-004.kind: unknown hook (expected one of play, attack, death, cast, trigger, startOfTurn, endOfTurn, whenever, activate, hurt, hit, onPlayHook, whenAttacks, afterAttack, afterAttacked, allyAttacked, allyAttack, startOfGame, entersHand, delayed)",
    );

    const slow = fixture();
    slow.voices.hustler = { ...SAY, rate: 12 };
    expect(parseError(slow)).toBe("card-audio.json5: voices.hustler.rate: must be a number from 90 to 360");

    const loud = fixture();
    loud.voices.hustler = { ...SAY, web: { pitch: 3, rate: 1 } };
    expect(parseError(loud)).toBe("card-audio.json5: voices.hustler.web.pitch: must be a number from 0 to 2");

    const sentinel = fixture();
    sentinel.cards[HIDDEN_DEF_ID] = { cast: { voice: "crone", text: "Guess who." } };
    expect(parseError(sentinel)).toBe(`card-audio.json5: cards.${HIDDEN_DEF_ID}: the hidden sentinel cannot have sounds`);
  });

  it("B42 leaves word limits and the lines each card must have to the content test", () => {
    const wordy = fixture();
    const long = "one two three four five six seven eight nine ten eleven twelve";
    wordy.cards["core-005"] = { cast: { voice: "crone", text: long } };
    // A unit with no death line, and a catalog card with no entry at all (core-041).
    wordy.cards["core-004"] = { play: { voice: "hustler", text: "Hi." } };

    const table = parseCardAudio(wordy, CATALOG);
    expect(table.cards["core-005"]).toEqual({ kind: "spell", cast: { voice: "crone", text: long } });
    expect(table.cards["core-004"]).toEqual({ kind: "unit", play: { voice: "hustler", text: "Hi." } });
    expect(table.cards["core-041"]).toBeUndefined();
  });
});

describe("R501 SAPI voices", () => {
  const sapi = {
    backend: "sapi",
    voice: "Microsoft Zira Desktop",
    rate: 10,
    semitones: -3,
    filter: "lowpass=f=3500",
    web: { pitch: 0.8, rate: 1.1 },
  };

  function tableWithSapi(): RawTable {
    const table = fixture();
    table.voices["test-sapi"] = { ...sapi };
    table.cards["core-005"] = { cast: { voice: "test-sapi", text: "A voice from another machine." } };
    return table;
  }

  it("R501 parses a SAPI voice and speaks its line with it, as written", () => {
    const table = parseCardAudio(tableWithSapi(), CATALOG);
    expect(table.voices["test-sapi"]).toEqual(sapi);
    expect(lineFor(table, "core-005", "cast")).toEqual({ text: "A voice from another machine.", persona: sapi });
  });

  it("R501 names the path and the problem of a malformed SAPI voice, a `say` field on one included", () => {
    const noVoice = tableWithSapi();
    noVoice.voices["test-sapi"] = { ...sapi, voice: "" };
    expect(parseError(noVoice)).toBe("card-audio.json5: voices.test-sapi.voice: must be a non-empty string");

    const tooHigh = tableWithSapi();
    tooHigh.voices["test-sapi"] = { ...sapi, semitones: 13 };
    expect(parseError(tooHigh)).toBe("card-audio.json5: voices.test-sapi.semitones: must be a number from -12 to 12");

    const noFilter = tableWithSapi();
    noFilter.voices["test-sapi"] = { ...sapi, filter: 3 };
    expect(parseError(noFilter)).toBe("card-audio.json5: voices.test-sapi.filter: must be a string");

    const unknownBackend = tableWithSapi();
    unknownBackend.voices["test-sapi"] = { ...sapi, backend: "espeak" };
    expect(parseError(unknownBackend)).toBe('card-audio.json5: voices.test-sapi.backend: must be "say", "sapi" or "kokoro"');

    // A SAPI voice may not carry a `say` voice's pitch fields: they would never reach the render.
    for (const field of ["say", "pbas", "pmod"]) {
      const sayField = tableWithSapi();
      sayField.voices["test-sapi"] = { ...sapi, [field]: field === "say" ? "Fred" : 40 };
      expect(parseError(sayField)).toBe(
        `card-audio.json5: voices.test-sapi.${field}: unknown field (expected backend, voice, rate, semitones, filter, web, gain)`,
      );
    }
  });
});

describe("R5526000 Kokoro voices", () => {
  const kokoro = {
    backend: "kokoro",
    blend: { am_onyx: 60, bm_george: 40 },
    accent: "uk",
    speed: 0.9,
    semitones: -3,
    filter: "lowpass=f=3500",
    web: { pitch: 0.8, rate: 0.9 },
  };

  function tableWith(voice: Record<string, unknown>): RawTable {
    const table = fixture();
    table.voices["test-kokoro"] = voice;
    table.cards["core-005"] = { cast: { voice: "test-kokoro", text: "A blend of two voices." } };
    return table;
  }

  it("R5526000 parses a Kokoro voice, its blend as written, and speaks its line with it", () => {
    const table = parseCardAudio(tableWith({ ...kokoro }), CATALOG);
    expect(table.voices["test-kokoro"]).toEqual(kokoro);
    expect(lineFor(table, "core-005", "cast")).toEqual({ text: "A blend of two voices.", persona: kokoro });
  });

  it("R5526000 refuses a voice of one pack, an excluded pack, an unknown pack and weights that are not whole or do not sum to 100", () => {
    const at = "card-audio.json5: voices.test-kokoro";
    expect(parseError(tableWith({ ...kokoro, blend: { am_onyx: 100 } }))).toBe(`${at}.blend: must blend at least 2 voice packs`);
    expect(parseError(tableWith({ ...kokoro, blend: { af_sky: 50, af_heart: 50 } }))).toBe(`${at}.blend.af_sky: is excluded`);
    expect(parseError(tableWith({ ...kokoro, blend: { zz_robot: 50, af_heart: 50 } }))).toBe(
      `${at}.blend.zz_robot: is not one of Kokoro's English voice packs`,
    );
    expect(parseError(tableWith({ ...kokoro, blend: { am_onyx: 50.5, af_heart: 49.5 } }))).toBe(`${at}.blend.am_onyx: must be a whole number from 1`);
    expect(parseError(tableWith({ ...kokoro, blend: { am_onyx: 60, af_heart: 60 } }))).toBe(`${at}.blend: weights must sum to 100 (found 120)`);
  });

  it("R5526000 names the path of a Kokoro voice's bad accent, speed or field", () => {
    const at = "card-audio.json5: voices.test-kokoro";
    expect(parseError(tableWith({ ...kokoro, accent: "au" }))).toBe(`${at}.accent: must be "us" or "uk"`);
    expect(parseError(tableWith({ ...kokoro, speed: 3 }))).toBe(`${at}.speed: must be a number from 0.5 to 2`);
    expect(parseError(tableWith({ ...kokoro, rate: 10 }))).toBe(
      `${at}.rate: unknown field (expected backend, blend, accent, speed, semitones, filter, web, gain)`,
    );
  });
});

describe("R655 parseCardAudio's shape errors", () => {
  /** Expect `edit` of a fresh fixture to throw exactly `card-audio.json5: <message>`. */
  function expectError(edit: (table: RawTable) => void, message: string): void {
    const table = fixture();
    edit(table);
    expect(parseError(table)).toBe(`card-audio.json5: ${message}`);
  }

  it("R655 accepts the fixture as written", () => {
    expect(parseError(fixture())).toBe("(no error)");
  });

  it("#5190 accepts an element a recipe knows", () => {
    const table = fixture();
    table.effects.thud = { sfx: "elementBolt", params: { element: "fire" } };
    expect(parseError(table)).toBe("(no error)");
  });

  it("R655 names a voice the bank does not hold", () => {
    expectError((t) => {
      t.cards["core-004"] = { play: { voice: "x", text: "Hi." } };
    }, 'cards.core-004.play.voice: unknown voice "x"');
  });

  it("R655 names an effect the bank does not hold", () => {
    expectError((t) => {
      t.cards["core-004"] = { attack: { effect: "bang" } };
    }, 'cards.core-004.attack.effect: unknown effect "bang"');
  });

  it("R655 names an unknown hook", () => {
    expectError((t) => {
      t.cards["core-004"] = { jump: { effect: "zip" } };
    }, "cards.core-004.jump: unknown hook (expected one of play, attack, death, cast, trigger, startOfTurn, endOfTurn, whenever, activate, hurt, hit, onPlayHook, whenAttacks, afterAttack, afterAttacked, allyAttacked, allyAttack, startOfGame, entersHand, delayed)");
  });

  it("R5188000 parses a pool on any voiced hook and an effect list, naming a bad one's path", () => {
    const table = fixture();
    table.cards["core-004"] = {
      play: { voice: "hustler", lines: ["One.", "Two.", "Three."] },
      attack: { voice: "hustler", lines: ["Go."], effect: ["zip", "thud"] },
      startOfTurn: { effect: "thud" },
      hurt: { voice: "hustler", text: "Ow.", effect: ["thud"] },
      hit: { voice: "hustler", lines: ["Take that."] },
    };
    table.cards["core-005"] = { cast: { voice: "crone", lines: ["A.", "B."] }, endOfTurn: { effect: "zip" }, whenever: { effect: "zip" } };
    table.cards["core-018"] = { activate: { effect: ["zip", "zip"] }, hit: { effect: "thud" } };
    const parsed = parseCardAudio(table, CATALOG);
    expect(parsed.cards["core-004"]?.play).toEqual({ voice: "hustler", lines: ["One.", "Two.", "Three."] });
    expect(parsed.cards["core-004"]?.attack).toEqual({ voice: "hustler", lines: ["Go."], effect: ["zip", "thud"] });
    expect(parsed.cards["core-004"]?.hurt).toEqual({ voice: "hustler", text: "Ow.", effect: ["thud"] });
    expect(parsed.cards["core-005"]?.cast).toEqual({ voice: "crone", lines: ["A.", "B."] });
    expect(parsed.cards["core-018"]?.activate).toEqual({ effect: ["zip", "zip"] });

    expectError((t) => {
      t.cards["core-004"] = { play: { effect: [] } };
    }, "cards.core-004.play.effect: must be an effect or a non-empty list of effects");
    expectError((t) => {
      t.cards["core-004"] = { play: { effect: 3 } };
    }, "cards.core-004.play.effect: must be an effect or a non-empty list of effects");
    expectError((t) => {
      t.cards["core-004"] = { play: { effect: ["zip", 3] } };
    }, "cards.core-004.play.effect: must be an effect or a non-empty list of effects");
    expectError((t) => {
      t.cards["core-004"] = { play: { effect: ["zip", "bang"] } };
    }, 'cards.core-004.play.effect[1]: unknown effect "bang"');
    expectError((t) => {
      t.cards["core-004"] = { death: { voice: "hustler", lines: [] } };
    }, "cards.core-004.death.lines: must be a non-empty list of strings");
    expectError((t) => {
      t.cards["core-004"] = { death: { voice: "hustler", lines: ["Bye.", " "] } };
    }, "cards.core-004.death.lines[1]: must be a non-empty string");
    expectError((t) => {
      t.cards["core-004"] = { death: { voice: "hustler", text: "Bye.", lines: ["Bye."] } };
    }, "cards.core-004.death.text: a hook with a pool lists its lines instead");
    // A Unit's hurt is its own: no other kind takes one.
    expectError((t) => {
      t.cards["core-005"] = { hurt: { effect: "zip" } };
    }, "cards.core-005.hurt: a spell has no hurt hook");
  });

  it("R655 names a hook the card's kind may not carry", () => {
    expectError((t) => {
      t.cards["core-004"] = { cast: { effect: "zip" } };
    }, "cards.core-004.cast: a unit has no cast hook");
    expectError((t) => {
      t.cards["core-005"] = { attack: { effect: "zip" } };
    }, "cards.core-005.attack: a spell has no attack hook");
    expectError((t) => {
      t.cards["core-018"] = { death: { effect: "zip" } };
    }, "cards.core-018.death: a trap has no death hook");
  });

  it("R655 names a voice with no text, a text with no voice, and a hook with neither a line nor an effect", () => {
    expectError((t) => {
      t.cards["core-004"] = { play: { voice: "hustler" } };
    }, "cards.core-004.play.text: must be a non-empty string");
    expectError((t) => {
      t.cards["core-004"] = { play: { voice: "hustler", text: "  " } };
    }, "cards.core-004.play.text: must be a non-empty string");
    expectError((t) => {
      t.cards["core-004"] = { play: { text: "Hi." } };
    }, "cards.core-004.play.voice: a text needs the voice that speaks it");
    expectError((t) => {
      t.cards["core-004"] = { play: { text: "Hi.", effect: "zip" } };
    }, "cards.core-004.play.voice: a text needs the voice that speaks it");
    expectError((t) => {
      t.cards["core-004"] = { play: {} };
    }, "cards.core-004.play: needs a voice and a text, an effect, or both");
  });

  it("R655 names a card id the catalog does not hold, and a catalog type with no hooks", () => {
    expectError((t) => {
      t.cards["core-999"] = { cast: { effect: "zip" } };
    }, "cards.core-999: not a card in the catalog");
    expectError((t) => {
      t.cards = { ...t.cards, toString: { cast: { effect: "zip" } } };
    }, "cards.toString: not a card in the catalog");
    const odd = fixture();
    odd.cards = { "x-1": { play: { effect: "zip" } } };
    expect(parseError(odd, { "x-1": { type: "Hero" } })).toBe('card-audio.json5: cards.x-1: the catalog type "Hero" has no hooks');
  });

  it("R655 names an effect whose sfx is not a recipe, and a pitch or gain out of range", () => {
    expectError((t) => {
      t.effects.thud = { sfx: "boom" };
    }, 'effects.thud.sfx: unknown recipe "boom" (expected one of sfx.ts SFX_IDS)');
    expectError((t) => {
      t.effects.thud = { sfx: "impact", pitch: 5 };
    }, "effects.thud.pitch: must be a number from 0.25 to 4");
    expectError((t) => {
      t.effects.thud = { sfx: "impact", pitch: 0.2 };
    }, "effects.thud.pitch: must be a number from 0.25 to 4");
    expectError((t) => {
      t.effects.thud = { sfx: "impact", gain: 3 };
    }, "effects.thud.gain: must be a number from 0 to 2");
    expectError((t) => {
      t.effects.thud = { sfx: "summon", params: { timbre: "robot" } };
    }, 'effects.thud.params.timbre: unknown timbre "robot" (expected one of human, felinor, ky, cn, fruit, chaos, quickdraw, token, field, book, pancake, ai)');
    expectError((t) => {
      t.effects.thud = { sfx: "elementBolt", params: { element: "lava" } };
    }, 'effects.thud.params.element: unknown element "lava" (expected one of fire, frost, lightning, arcane, shadow, poison, holy, physical)');
  });

  it("R655 names a field no part of the file allows", () => {
    expectError((t) => {
      t.cards["core-004"] = { play: { voice: "hustler", text: "Hi.", rate: 200 } };
    }, "cards.core-004.play.rate: unknown field (expected voice, text, lines, effect)");
    expectError((t) => {
      t.effects.thud = { sfx: "impact", volume: 1 };
    }, "effects.thud.volume: unknown field (expected sfx, pitch, gain, params)");
    expectError((t) => {
      t.effects.thud = { sfx: "impact", params: { loud: true } };
    }, "effects.thud.params.loud: unknown field (expected amount, mine, timbre, element, mythic, urgent, release)");
    expectError((t) => {
      t.voices.hustler = { ...SAY, semitones: 2 };
    }, "voices.hustler.semitones: unknown field (expected backend, say, rate, pbas, pmod, web, gain)");
  });

  it("R655 names the sections when they are out of order, missing or joined by another", () => {
    const { voices, effects, cards } = fixture();
    expect(parseError({ cards, voices, effects })).toBe(
      "card-audio.json5: (root): must hold voices, effects, cards, in that order (found cards, voices, effects)",
    );
    expect(parseError({ voices, cards })).toBe(
      "card-audio.json5: (root): must hold voices, effects, cards, in that order (found voices, cards)",
    );
    expect(parseError({ personas: voices, effects, cards })).toBe(
      "card-audio.json5: (root): must hold voices, effects, cards, in that order (found personas, effects, cards)",
    );
    expect(parseError({})).toBe("card-audio.json5: (root): must hold voices, effects, cards, in that order (found nothing)");
  });

  it("R655 reports a JSON5 syntax error with its line and column", () => {
    expect(textError("{ voices: {")).toBe("card-audio.json5: (syntax): JSON5: invalid end of input at 1:12");
    expect(textError("{\n  voices: {},\n  effects: {}\n  cards: {},\n}\n")).toBe(
      "card-audio.json5: (syntax): JSON5: invalid character 'c' at 4:3",
    );
  });

  it("R655 refuses a key written twice in one object, which JSON5 alone would let the last of win, naming its path", () => {
    const source = (cards: string, voices = 'crone: { say: "Grandma (English (US))", rate: 170, pbas: 50, pmod: 40, web: { pitch: 1.1, rate: 0.9 } },'): string =>
      `{\n  voices: { ${voices} },\n  effects: { zip: { sfx: "whoosh" } },\n  cards: {\n${cards}\n  },\n}\n`;
    const stockpile = '    "core-005": { // Stockpile\n      cast: { voice: "crone", text: "Hoarding is self care." },\n    },';
    expect(textError(source(stockpile)), "the file once").toBe("(no error)");

    expect(textError(source(`${stockpile}\n${stockpile}`))).toBe(
      "card-audio.json5: cards.core-005: written twice in one object (only the last would count)",
    );
    expect(textError(source('    "core-005": { cast: { effect: "zip" }, "cast": { effect: "zip" } },'))).toBe(
      "card-audio.json5: cards.core-005.cast: written twice in one object (only the last would count)",
    );
    expect(textError(source(stockpile, `crone: { say: "Albert", rate: 170, pbas: 40, pmod: 30, web: { pitch: 1, rate: 1 } }, 'crone': { say: "Albert", rate: 170, pbas: 40, pmod: 30, web: { pitch: 1, rate: 1 } },`))).toBe(
      "card-audio.json5: voices.crone: written twice in one object (only the last would count)",
    );
    // The same key in two different objects, in a string, or in a comment is no duplicate.
    const twoObjects = '    "core-005": { // cast: { "core-005": 1 }\n      cast: { voice: "crone", text: "cast: core-005: crone" },\n    },\n    "core-018": { cast: { effect: "zip" } },';
    expect(textError(source(twoObjects))).toBe("(no error)");
  });

  it("R655 parses JSON5's comments, unquoted keys and trailing commas", () => {
    const source = [
      "// A header comment.",
      "{",
      "  voices: { crone: { say: \"Grandma (English (US))\", rate: 170, pbas: 50, pmod: 40, web: { pitch: 1.1, rate: 0.9 }, }, },",
      "  effects: {",
      "    /* a block comment */ zip: { sfx: \"whoosh\", },",
      "  },",
      "  cards: {",
      "    \"core-005\": { // Stockpile",
      "      cast: { voice: \"crone\", text: \"Hoarding is self care.\", effect: \"zip\", },",
      "    },",
      "  },",
      "}",
      "",
    ].join("\n");

    expect(parseCardAudioText(source, CATALOG)).toEqual({
      voices: { crone: CRONE },
      effects: { zip: { sfx: "whoosh", pitch: 1, gain: 1 } },
      cards: { "core-005": { kind: "spell", cast: { voice: "crone", text: "Hoarding is self care.", effect: "zip" } } },
      emotes: {},
    });
  });

  it("R644 reads the portraits' emote lines through the voices bank, and fails naming the path of a bad one", () => {
    const table = parseCardAudio(
      {
        voices: { hustler: SAY },
        effects: {},
        cards: {},
        emotes: {
          gary: {
            persona: "hustler",
            greetings: "Hey there, friend!",
            wellPlayed: "Well played.",
            oops: "Oops.",
            thanks: "Thanks!",
            threaten: "Double or nothing.",
          },
        },
      },
      {},
    );
    expect(emoteLineFor(table, "gary", "thanks")).toEqual({ text: "Thanks!", persona: SAY });
    expect(emoteLineFor(table, "emote-gary", "thanks")?.text).toBe("Thanks!");
    expect(lineFor(table, "emote-gary", "thanks")?.text).toBe("Thanks!");
    expect(emoteVoiceDef("gary")).toBe("emote-gary");

    const unknownVoice = fixture();
    (unknownVoice as unknown as Record<string, Record<string, unknown>>).emotes = {
      gary: { persona: "nobody", greetings: "Hi.", wellPlayed: "Wp.", oops: "Oops.", thanks: "Thanks.", threaten: "Boo." },
    };
    expect(parseError(unknownVoice)).toBe('card-audio.json5: emotes.gary.persona: unknown voice "nobody"');

    const missingLine = fixture();
    (missingLine as unknown as Record<string, Record<string, unknown>>).emotes = {
      gary: { persona: "hustler", greetings: "Hi.", wellPlayed: "Wp.", oops: "Oops.", threaten: "Boo." },
    };
    expect(parseError(missingLine)).toBe("card-audio.json5: emotes.gary.thanks: must be a non-empty string");

    const misplaced = fixture();
    const { voices, effects, cards } = misplaced;
    const emotes = { gary: {} };
    expect(parseError({ voices, effects, emotes, cards })).toBe(
      "card-audio.json5: (root): must hold voices, effects, cards, in that order (found voices, effects, emotes, cards)",
    );
  });

  it("R655 derives each card's kind from its catalog type: Unit a unit, Spell and Field Spell a spell, Trap and Field Trap a trap", () => {
    const table = parseCardAudio(
      {
        voices: { crone: CRONE },
        effects: { zip: { sfx: "whoosh" } },
        cards: {
          "core-004": { attack: { effect: "zip" } },
          "core-005": { cast: { effect: "zip" } },
          "core-006": { cast: { effect: "zip" } },
          "core-018": { cast: { effect: "zip" } },
          "core-041": { cast: { effect: "zip" } },
        },
      },
      CATALOG,
    );
    expect(Object.fromEntries(Object.entries(table.cards).map(([id, entry]) => [id, entry.kind]))).toEqual({
      "core-004": "unit",
      "core-005": "spell",
      "core-006": "spell",
      "core-018": "trap",
      "core-041": "trap",
    });
  });

  it("R655 gives an effect pitch 1 and gain 1 unless it says otherwise, and keeps its params", () => {
    const table = parseCardAudio(fixture(), CATALOG);
    expect(table.effects).toEqual({
      thud: { sfx: "impact", pitch: 0.6, gain: 1, params: { amount: 8 } },
      zip: { sfx: "whoosh", pitch: 1, gain: 1 },
    });
  });
});

describe("R655 hookFor, lineFor and effectsFor", () => {
  const table = parseCardAudio(fixture(), CATALOG);

  it("R655 reads a hook that is a line alone", () => {
    expect(hookFor(table, "core-004", "play")).toEqual({ voice: "hustler", text: "Double or nothing, baby!" });
    expect(lineFor(table, "core-004", "play")).toEqual({ text: "Double or nothing, baby!", persona: SAY });
    expect(effectsFor(table, "core-004", "play")).toEqual([]);
  });

  it("R655 reads a hook that is an effect alone", () => {
    expect(hookFor(table, "core-004", "attack")).toEqual({ effect: "zip" });
    expect(lineFor(table, "core-004", "attack")).toBeNull();
    expect(effectsFor(table, "core-004", "attack")).toEqual([
      { name: "zip", effect: { sfx: "whoosh", pitch: 1, gain: 1 } },
    ]);
    expect(effectsFor(table, "core-018", "cast")).toEqual([
      { name: "thud", effect: { sfx: "impact", pitch: 0.6, gain: 1, params: { amount: 8 } } },
    ]);
  });

  it("R655 reads a hook that is both a line and an effect", () => {
    expect(hookFor(table, "core-004", "death")).toEqual({ voice: "hustler", text: "House always wins.", effect: "thud" });
    expect(lineFor(table, "core-004", "death")).toEqual({ text: "House always wins.", persona: SAY });
    expect(effectsFor(table, "core-004", "death").map(({ name }) => name)).toEqual(["thud"]);
  });

  it("R655 reads nothing for the sentinel, an unknown id or a hook the card does not carry", () => {
    for (const hook of ["play", "attack", "death", "cast"] as const) {
      for (const defId of [HIDDEN_DEF_ID, "core-999", "toString", "constructor"]) {
        expect(hookFor(table, defId, hook), `${defId} ${hook}`).toBeNull();
        expect(lineFor(table, defId, hook), `${defId} ${hook}`).toBeNull();
        expect(effectsFor(table, defId, hook), `${defId} ${hook}`).toEqual([]);
      }
    }
    expect(entryFor(table, HIDDEN_DEF_ID)).toBeNull();
    expect(hookFor(table, "core-005", "attack")).toBeNull();
    expect(effectsFor(table, "core-005", "cast")).toEqual([]);
    // A card the catalog holds but the file has no entry for.
    expect(entryFor(table, "core-041")).toBeNull();
  });

  /** A unit with a play pool, single lines, an effect list and a trigger. */
  function pooled(): CardAudioTable {
    const raw = fixture();
    raw.cards["core-004"] = {
      play: { voice: "hustler", lines: ["One.", "Two.", "Three."] },
      attack: { voice: "hustler", text: "Go.", effect: ["zip", "thud"] },
      death: { voice: "hustler", text: "Bye." },
      startOfTurn: { voice: "hustler", lines: ["Morning.", "Again."] },
      hurt: { voice: "hustler", text: "Ow." },
      trigger: { voice: "hustler", lines: ["Rise.", "Up."] },
    };
    return parseCardAudio(raw, CATALOG);
  }

  it("R5188000 lineFor reads play, play2, play3 and startOfTurn2, and null for play1 or a missing index", () => {
    const t = pooled();
    expect(lineFor(t, "core-004", "play")).toEqual({ text: "One.", persona: SAY });
    expect(lineFor(t, "core-004", "play2")).toEqual({ text: "Two.", persona: SAY });
    expect(lineFor(t, "core-004", "play3")).toEqual({ text: "Three.", persona: SAY });
    expect(lineFor(t, "core-004", "startOfTurn")).toEqual({ text: "Morning.", persona: SAY });
    expect(lineFor(t, "core-004", "startOfTurn2")).toEqual({ text: "Again.", persona: SAY });
    expect(lineFor(t, "core-004", "hurt")).toEqual({ text: "Ow.", persona: SAY });
    // A pool's first line is the bare hook's: `play1` names nothing, nor does a line past its end.
    expect(lineFor(t, "core-004", "play1")).toBeNull();
    expect(lineFor(t, "core-004", "play0")).toBeNull();
    expect(lineFor(t, "core-004", "play4")).toBeNull();
    expect(lineFor(t, "core-004", "startOfTurn3")).toBeNull();
    // A single line has no numbered lines.
    expect(lineFor(t, "core-004", "hurt2")).toBeNull();
    expect(lineFor(t, "core-004", "attack2")).toBeNull();
    // R1088's trigger keeps its own numbering: only `trigger<n>`, from 1.
    expect(lineFor(t, "core-004", "trigger")).toBeNull();
    expect(lineFor(t, "core-004", "trigger1")).toEqual({ text: "Rise.", persona: SAY });
    expect(lineFor(t, "core-004", "trigger2")).toEqual({ text: "Up.", persona: SAY });
    expect(lineFor(t, "core-004", "trigger3")).toBeNull();
    // A hook the card does not carry, and the sentinel, read nothing.
    expect(lineFor(t, "core-004", "hit")).toBeNull();
    expect(lineFor(t, HIDDEN_DEF_ID, "play2")).toBeNull();
  });

  it("R5188000 hookLines and pickLine read a pool, a single line and a trigger, drawing only to choose", () => {
    const t = pooled();
    expect(hookLines(t, "core-004", "play")).toEqual(["play", "play2", "play3"]);
    expect(hookLines(t, "core-004", "hurt")).toEqual(["hurt"]);
    expect(hookLines(t, "core-004", "trigger")).toEqual(["trigger1", "trigger2"]);
    expect(hookLines(t, "core-004", "hit")).toEqual([]);
    expect(hookLines(t, HIDDEN_DEF_ID, "play")).toEqual([]);
    let draws = 0;
    const at = (value: number) => (): number => {
      draws += 1;
      return value;
    };
    expect(pickLine(t, "core-004", "play", at(0))).toBe("play");
    expect(pickLine(t, "core-004", "play", at(0.5))).toBe("play2");
    expect(pickLine(t, "core-004", "play", at(0.99))).toBe("play3");
    // A random of exactly 1 (out of its range) still picks the last line.
    expect(pickLine(t, "core-004", "play", at(1))).toBe("play3");
    expect(draws).toBe(4);
    expect(pickLine(t, "core-004", "hurt", at(0.9))).toBe("hurt");
    expect(pickLine(t, "core-004", "hit", at(0.9))).toBeNull();
    expect(draws, "a single line, or none, draws nothing").toBe(4);
  });

  it("R5188000 effectsFor lists a hook's effects in order", () => {
    const t = pooled();
    expect(effectsFor(t, "core-004", "attack").map(({ name }) => name)).toEqual(["zip", "thud"]);
    expect(effectsFor(t, "core-004", "play")).toEqual([]);
    expect(effectsFor(table, "core-004", "death")).toEqual([
      { name: "thud", effect: { sfx: "impact", pitch: 0.6, gain: 1, params: { amount: 8 } } },
    ]);
    expect(effectsFor(t, HIDDEN_DEF_ID, "attack")).toEqual([]);
  });

  // #9418: the page gets the file as data the build parsed; the expected side reads the file with JSON5 itself.
  it("R655 CARD_AUDIO is the shipped card-audio.json5 with its words, parsed against the shipped catalog", () => {
    const parsed = parseCardAudio(withVoiceText(shippedRaw(), VOICE_TEXT), SHIPPED_CATALOG);
    expect({ ...CARD_AUDIO, cards: Object.fromEntries(VOICED_IDS.map((id) => [id, CARD_AUDIO.cards[id]])) }).toEqual(parsed);
    expect(Object.keys(CARD_AUDIO.cards)).toEqual(Object.keys(SHIPPED_CATALOG));
    expect(effectsFor(CARD_AUDIO, "core-066", "attack")[0]?.name).toBe("rumble");
  });

  /** A table that writes no words, and the words for it, as voice-text.json holds them. */
  function wordless(): Record<string, Record<string, unknown>> {
    return {
      voices: { hustler: { ...SAY }, crone: { ...CRONE } },
      effects: { zip: { sfx: "whoosh" } },
      cards: {
        "core-004": { play: { voice: "hustler" }, attack: { effect: "zip" }, death: { voice: "hustler", effect: "zip" } },
        "core-006": { cast: { voice: "crone" }, trigger: { voice: "crone" } },
      },
      emotes: { gary: { persona: "hustler" } },
    };
  }
  const GARY = { greetings: "Hey there!", wellPlayed: "Well played.", oops: "Oops.", thanks: "Thanks!", threaten: "All in." };
  function words(): { "//": string; cards: Record<string, Record<string, unknown>>; emotes: Record<string, unknown> } {
    return {
      "//": "generated",
      cards: {
        "core-004": { play: "Double or nothing, baby!", death: "House always wins." },
        "core-006": { cast: "Drink up, dearie.", trigger: ["First.", "Second."] },
      },
      emotes: { gary: { ...GARY } },
    };
  }

  it("R655 withVoiceText fills each voiced hook's text, a trigger's lines and each portrait's five lines", () => {
    const raw = wordless();
    const filled = withVoiceText(raw, words()) as Record<string, Record<string, Record<string, unknown>>>;

    expect(filled).toEqual({
      voices: raw.voices,
      effects: raw.effects,
      cards: {
        "core-004": {
          play: { voice: "hustler", text: "Double or nothing, baby!" },
          attack: { effect: "zip" },
          death: { voice: "hustler", text: "House always wins.", effect: "zip" },
        },
        "core-006": { cast: { voice: "crone", text: "Drink up, dearie." }, trigger: { voice: "crone", lines: ["First.", "Second."] } },
      },
      emotes: { gary: { persona: "hustler", ...GARY } },
    });
    expect(Object.keys(filled), "the sections keep their order").toEqual(["voices", "effects", "cards", "emotes"]);
    expect(Object.keys(filled.cards?.["core-004"]?.death ?? {}), "a hook's fields keep theirs").toEqual(["voice", "text", "effect"]);
    expect(raw.cards?.["core-004"], "the table itself is untouched").toEqual(wordless().cards?.["core-004"]);

    const table = parseCardAudio(filled, CATALOG);
    expect(lineFor(table, "core-004", "play")).toEqual({ text: "Double or nothing, baby!", persona: SAY });
    expect(lineFor(table, "core-006", "trigger2")).toEqual({ text: "Second.", persona: CRONE });
    expect(emoteLineFor(table, "gary", "thanks")).toEqual({ text: "Thanks!", persona: SAY });
  });

  it("R5188000 withVoiceText fills a pool as lines", () => {
    const raw = wordless();
    (raw.cards?.["core-004"] as Record<string, unknown>).hurt = { voice: "hustler" };
    const text = words();
    text.cards["core-004"] = { play: ["One.", "Two."], death: "House always wins.", hurt: ["Ow."] };
    const filled = withVoiceText(raw, text) as Record<string, Record<string, Record<string, unknown>>>;
    expect(filled.cards?.["core-004"]).toEqual({
      play: { voice: "hustler", lines: ["One.", "Two."] },
      attack: { effect: "zip" },
      death: { voice: "hustler", text: "House always wins.", effect: "zip" },
      hurt: { voice: "hustler", lines: ["Ow."] },
    });
    const table = parseCardAudio(filled, CATALOG);
    expect(lineFor(table, "core-004", "play")).toEqual({ text: "One.", persona: SAY });
    expect(lineFor(table, "core-004", "play2")).toEqual({ text: "Two.", persona: SAY });
    expect(lineFor(table, "core-004", "hurt")).toEqual({ text: "Ow.", persona: SAY });
  });

  it("R655 withVoiceText refuses a line written in card-audio.json5, a line no voice speaks and a voice with nothing to speak", () => {
    const joinError = (edit: (raw: Record<string, Record<string, unknown>>, text: ReturnType<typeof words>) => void): string => {
      const raw = wordless();
      const text = words();
      edit(raw, text);
      try {
        withVoiceText(raw, text);
      } catch (error) {
        return (error as Error).message;
      }
      return "(no error)";
    };
    const hooksOf = (raw: Record<string, Record<string, unknown>>, id: string): Record<string, Record<string, unknown>> =>
      raw.cards?.[id] as Record<string, Record<string, unknown>>;

    expect(joinError(() => undefined)).toBe("(no error)");
    expect(
      joinError((raw) => {
        hooksOf(raw, "core-004").play = { voice: "hustler", text: "Double or nothing, baby!" };
      }),
    ).toBe("card-audio.json5: cards.core-004.play.text: a line belongs in card-text.yaml");
    expect(
      joinError((raw) => {
        hooksOf(raw, "core-006").trigger = { voice: "crone", lines: ["First."] };
      }),
    ).toBe("card-audio.json5: cards.core-006.trigger.lines: a line belongs in card-text.yaml");
    expect(
      joinError((raw) => {
        (raw.emotes as Record<string, unknown>).gary = { persona: "hustler", oops: "Oops." };
      }),
    ).toBe("card-audio.json5: emotes.gary.oops: a line belongs in card-text.yaml");
    expect(
      joinError((_raw, text) => {
        (text.cards["core-004"] as Record<string, unknown>).attack = "All in!";
      }),
    ).toBe("card-text.yaml: core-004.voice.attack: no voice in card-audio.json5 speaks it");
    expect(
      joinError((_raw, text) => {
        text.cards["core-005"] = { cast: "Hoarding is self care." };
      }),
    ).toBe("card-text.yaml: core-005.voice.cast: no voice in card-audio.json5 speaks it");
    expect(
      joinError((_raw, text) => {
        text.emotes.timmy = { ...GARY };
      }),
    ).toBe("card-text.yaml: emotes.timmy: card-audio.json5 has no such portrait");
    expect(
      joinError((_raw, text) => {
        delete text.cards["core-004"]?.death;
      }),
    ).toBe("card-text.yaml: core-004.voice.death: missing (card-audio.json5 gives the hook a voice)");
    expect(
      joinError((_raw, text) => {
        delete text.emotes.gary;
      }),
    ).toBe("card-text.yaml: emotes.gary: missing (card-audio.json5 gives the portrait a voice)");
  });

  it("R655 the shipped card-audio.json5 parses only with its words: it writes none itself", () => {
    expect(() => parseCardAudioText(shippedText(), SHIPPED_CATALOG)).toThrow(/^card-audio\.json5: cards\.core-001\.play\.text: /);
  });
});

describe("B43 voiceKeysForView", () => {
  function viewWith(): PlayerView {
    return baseView({
      you: emptySide("p1", {
        hand: [
          card({ defId: "core-004" }), // unit: play
          card({ defId: "core-005" }), // spell: cast
          card({ defId: "core-018" }), // Field Trap: nothing, a set never speaks (R203)
          card({ defId: "core-004" }), // a second copy: deduped
          card({ defId: "core-006" }), // Field Spell: cast
        ],
        units: [unit("p1", { defId: "core-012" }), null, unit("p1", { defId: "core-t-sheep" }), null, null],
        backrow: [
          faceUpBackrow("p1", { defId: "core-041", type: "Trap" }), // own face-up trap: cast
          faceUpBackrow("p1", { defId: "core-006", type: "Field Spell" }), // not a trap: nothing more
          faceDownBackrow, // cannot be named
          faceUpBackrow("p1", { defId: "core-071", type: "Field Trap" }), // own face-up trap: cast
          null,
        ],
      }),
      opponent: emptySide("p2", {
        hand: { count: 5 },
        units: [unit("p2", { defId: "core-004" }), unit("p2", { defId: HIDDEN_DEF_ID }), unit("p2", { defId: "core-012" }), null, null],
        backrow: [faceUpBackrow("p2", { defId: "core-060", type: "Trap" }), faceDownBackrow, null, null, null],
      }),
    });
  }

  it("B43 R655 R1448 lists the hand, every unit's death line, the viewer's own units' attack lines, then their face-up traps, each key once", () => {
    // #103: every shipped unit has an attack line; core-012's is spoken over its catChirp.
    expect(hookFor(CARD_AUDIO, "core-012", "attack")).toMatchObject({ voice: "cat", effect: "catChirp" });
    expect(voiceKeysForView(viewWith(), CARD_AUDIO)).toEqual([
      "core-004-play",
      "core-005-cast",
      "core-006-cast",
      "core-012-death",
      "core-t-sheep-death",
      "core-004-death",
      "core-012-attack",
      "core-t-sheep-attack",
      "core-041-cast",
      "core-071-cast",
    ]);
  });

  it("B43 an empty board and hand want nothing preloaded", () => {
    expect(voiceKeysForView(baseView(), CARD_AUDIO)).toEqual([]);
  });

  it("B43 reads only the table it is given", () => {
    const table: CardAudioTable = { voices: CARD_AUDIO.voices, effects: CARD_AUDIO.effects, cards: {}, emotes: {} };
    expect(voiceKeysForView(viewWith(), table)).toEqual([]);
  });

  it("R655 adds the viewer's own units' attack lines after the death lines and before the traps, and skips a hook with no line", () => {
    const catalog: CatalogTypes = {
      "x-unit": { type: "Unit" },
      "x-mute": { type: "Unit" },
      "x-spell": { type: "Spell" },
      "x-trap": { type: "Trap" },
    };
    const table = parseCardAudio(
      {
        voices: { hustler: SAY },
        effects: { zip: { sfx: "whoosh" } },
        cards: {
          // Lines on every hook, the attack one with an effect too.
          "x-unit": {
            play: { voice: "hustler", text: "In." },
            attack: { voice: "hustler", text: "Get him!", effect: "zip" },
            death: { voice: "hustler", text: "Out." },
          },
          // Effects alone: no file to preload.
          "x-mute": { play: { effect: "zip" }, attack: { effect: "zip" }, death: { effect: "zip" } },
          "x-spell": { cast: { effect: "zip" } },
          "x-trap": { cast: { voice: "hustler", text: "Gotcha." } },
        },
      },
      catalog,
    );
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ defId: "x-mute" }), card({ defId: "x-spell" }), card({ defId: "x-unit" })],
        units: [unit("p1", { defId: "x-mute" }), unit("p1", { defId: "x-unit" }), null, null, null],
        backrow: [faceUpBackrow("p1", { defId: "x-trap", type: "Trap" }), null, null, null, null],
      }),
      opponent: emptySide("p2", {
        hand: { count: 2 },
        // The other seat's unit dies in view, but the viewer never picks it up.
        units: [unit("p2", { defId: "x-unit" }), null, null, null, null],
      }),
    });

    expect(voiceKeysForView(view, table)).toEqual(["x-unit-play", "x-unit-death", "x-unit-attack", "x-trap-cast"]);
  });

  it("R5188000 preloads every line of a pool, in its order", () => {
    const catalog: CatalogTypes = { "x-unit": { type: "Unit" } };
    const table = parseCardAudio(
      {
        voices: { hustler: SAY },
        effects: {},
        cards: { "x-unit": { play: { voice: "hustler", lines: ["In.", "Here."] }, death: { voice: "hustler", lines: ["Out."] } } },
      },
      catalog,
    );
    const view = baseView({
      you: emptySide("p1", { hand: [card({ defId: "x-unit" })], units: [unit("p1", { defId: "x-unit" }), null, null, null, null] }),
      opponent: emptySide("p2", { hand: { count: 0 } }),
    });
    expect(voiceKeysForView(view, table)).toEqual(["x-unit-play", "x-unit-play2", "x-unit-death"]);
  });

  it("R655 adds no attack line for a unit on the other seat's board alone", () => {
    const table = parseCardAudio(
      {
        voices: { hustler: SAY },
        effects: {},
        cards: {
          "x-unit": {
            play: { voice: "hustler", text: "In." },
            attack: { voice: "hustler", text: "Get him!" },
            death: { voice: "hustler", text: "Out." },
          },
        },
      },
      { "x-unit": { type: "Unit" } },
    );
    const view = baseView({
      opponent: emptySide("p2", { hand: { count: 2 }, units: [unit("p2", { defId: "x-unit" }), null, null, null, null] }),
    });

    expect(voiceKeysForView(view, table)).toEqual(["x-unit-death"]);
  });
});

describe("R9521000 shownCardsOfView", () => {
  it("R9521000 a view's shown cards are its hands, boards, piles and prompt, never a hidden card", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ defId: "hand" })],
        graveyard: [card({ defId: "grave" })],
        exile: [card({ defId: "exile" })],
        resolving: [card({ defId: "resolving" })],
        units: [unit("p1", { defId: "unit" }), null, null, null, null],
        carried: [unit("p1", { defId: "carried" }), null, null, null, null],
        backrow: [faceUpBackrow("p1", { defId: "trap" }), faceDownBackrow, null, null, null],
        ownLibrary: { cards: [{ defId: "library", radiant: false, count: 2 }], unknown: 0 },
        deckSets: ["Core"],
      }),
      opponent: emptySide("p2", {
        hand: { count: 3 },
        revealedHand: [{ index: 0, card: card({ defId: "revealed" }) }],
        units: [unit("p2", { defId: HIDDEN_DEF_ID }), unit("p2", { defId: "their-unit" }), null, null, null],
        graveyard: [card({ defId: "grave" })],
        library: [card({ defId: "puzzle-next" })],
        deckSets: ["Meditative"],
      }),
      pending: {
        forYou: true,
        choiceId: "c1",
        kind: "target",
        options: [{ key: "a", label: "A", defId: "offered" }, { key: "b", label: "B" }],
        min: 1,
        max: 1,
        prompt: "Choose",
        sourceDefId: "source",
      },
    });
    const sets = { offered: "Classic", grave: "Meditative" } as const;

    const found = shownCardsOfView(view, (defId) => sets[defId as keyof typeof sets]);

    expect([...found.shown].sort()).toEqual(
      ["carried", "exile", "grave", "hand", "offered", "resolving", "revealed", "source", "their-unit", "trap", "unit"].sort(),
    );
    expect(found.next).toEqual(["library", "puzzle-next"]);
    // The other seat's deck sets first, then the viewer's, then the shown cards'.
    expect(found.sets).toEqual(["Meditative", "Core", "Classic"]);
  });

  it("R9521000 another seat's prompt and an empty board name nothing", () => {
    expect(shownCardsOfView(baseView({ pending: { forYou: false, pendingFor: "p2" } }))).toEqual({ shown: [], next: [], sets: [] });
  });
});

describe("card-audio.json5 layout (https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md; R655)", () => {
  it("keeps the voices sorted by name, the cards in catalog order, and a trailing newline", () => {
    const text = shippedText();
    const table = JSON5.parse<RawTable>(text);

    expect(Object.keys(table.voices)).toEqual(Object.keys(table.voices).sort());
    expect(Object.keys(table.cards)).toEqual(VOICED_IDS);
    expect(text.endsWith("}\n"), "the file ends with its closing brace and a newline").toBe(true);
  });
});

describe("R9967003 what a mode with cards of its own changes for the card game", () => {
  it("R9967003 a card game never sweeps the lines of a set that has not shipped", () => {
    const { all, byCard, bySet } = unseenLines(SOUND_TABLES.voiceManifest);
    expect(all.length).toBeGreaterThan(1000);
    expect(all.filter((key) => key.startsWith("battlegrounds-"))).toEqual([]);
    expect(byCard.has("battlegrounds-005")).toBe(false);
    expect(bySet.has("Battlegrounds")).toBe(false);
  });

  it("R9967003 a fight nobody plays loads the attack lines of both sides", () => {
    const of = (you: string, them: string): PlayerView =>
      baseView({
        you: emptySide("p1", { units: [unit("p1", { defId: you }), null, null, null, null] }),
        opponent: emptySide("p2", { units: [unit("p2", { defId: them }), null, null, null, null] }),
      });
    const view = of("core-004", "core-008");
    expect(voiceKeysForView(view, CARD_AUDIO)).not.toContain("core-008-attack");
    expect(voiceKeysForView(view, CARD_AUDIO, true)).toEqual(expect.arrayContaining(["core-004-attack", "core-008-attack"]));
  });
});
