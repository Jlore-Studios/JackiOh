// R255: deck codes. The byte-level cases build payloads by hand with `rawCode`, which carries its own
// copy of the format's checksum so a test can write exactly the bytes it means, including ones
// `encodeDeckCode` would never produce.

import { Buffer } from "node:buffer";

import type { CardDef } from "@jackioh/shared";
import { checkDeckDraft, normalizeName, type CatalogSnapshot, type Collection } from "@jackioh/validator";
import * as fc from "fast-check";
import { describe, expect, it } from "vitest";

import {
  CATALOG_NUMBER_SET_OFFSETS,
  DECK_CODE_CORE_ONLY_VERSION,
  DECK_CODE_MAX_INPUT_LENGTH,
  DECK_CODE_VERSION,
  DECK_NAME_MAX_LENGTH,
} from "@jackioh/server-config";
import {
  DECK_CODE_MESSAGES,
  DECK_CODE_PREFIX,
  IMPORTED_DECK_NAME,
  catalogNumberOf,
  decodeDeckCode,
  encodeDeckCode,
  type DecodedDeck,
} from "./deckCode.ts";
import { DECK_SIZE, MAX_COPIES } from "./deckSize.ts";
import { FIXTURE_CARD_COUNT, TOKEN_ID, fixtureCardId, fixtureCatalog, fixtureCollection } from "./fixtures.ts";

const catalog: CatalogSnapshot = fixtureCatalog();
const collection: Collection = fixtureCollection();
const HEADER = `${DECK_CODE_PREFIX}${String(DECK_CODE_VERSION)}.`;

/** Every deckable fixture card, 1..FIXTURE_CARD_COUNT. */
const DECKABLE: readonly string[] = Array.from({ length: FIXTURE_CARD_COUNT }, (_unused, at) => fixtureCardId(at + 1));

/** A card number no fixture card carries. */
const UNKNOWN_NUMBER = FIXTURE_CARD_COUNT + 40;

/** A token printed with a whole number, which a v1 code can therefore name. */
const WHOLE_TOKEN_ID = "core-token-whole";
const WHOLE_TOKEN_NUMBER = FIXTURE_CARD_COUNT + 1;

function unitDef(id: string, index: string, token: boolean): CardDef {
  return {
    id,
    index,
    name: `Card ${index}`,
    set: "Core",
    type: "Unit",
    tags: token ? ["Token"] : ["Human"],
    rarity: token ? "Token" : "Common",
    token,
    cost: 1,
    base: { attack: 1, health: 1, keywords: [], text: "" },
    radiant: { attack: 2, health: 2, keywords: [], text: "" },
  };
}

const catalogWithToken: CatalogSnapshot = {
  version: catalog.version,
  cards: { ...catalog.cards, [WHOLE_TOKEN_ID]: unitDef(WHOLE_TOKEN_ID, String(WHOLE_TOKEN_NUMBER), true) },
};

// A hand-built payload

function fnv1a16(bytes: readonly number[]): number {
  let hash = 0x811c9dc5;
  for (const byte of bytes) {
    hash ^= byte;
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return ((hash >>> 16) ^ (hash & 0xffff)) & 0xffff;
}

function varint(value: number): number[] {
  const out: number[] = [];
  let rest = value;
  while (rest > 0x7f) {
    out.push((rest & 0x7f) | 0x80);
    rest = Math.floor(rest / 128);
  }
  out.push(rest);
  return out;
}

function base64url(bytes: readonly number[] | Uint8Array): string {
  return Buffer.from(bytes).toString("base64url");
}

function payloadBytes(nameBytes: readonly number[], numbers: readonly number[], trailing: readonly number[] = []): number[] {
  const body = [nameBytes.length, ...nameBytes, ...varint(numbers.length), ...numbers.flatMap(varint), ...trailing];
  const sum = fnv1a16(body);
  return [...body, sum >> 8, sum & 0xff];
}

function rawCode(
  name: string | readonly number[],
  numbers: readonly number[],
  trailing: readonly number[] = [],
  header: string = HEADER,
): string {
  const nameBytes = typeof name === "string" ? [...new TextEncoder().encode(name)] : name;
  return header + base64url(payloadBytes(nameBytes, numbers, trailing));
}

function bodyBytes(code: string): number[] {
  return [...Buffer.from(code.slice(code.indexOf(".") + 1), "base64url")];
}

function expectOk(result: DecodedDeck): Extract<DecodedDeck, { ok: true }> {
  if (!result.ok) throw new Error(`expected a deck, got: ${result.message}`);
  return result;
}

function passesD1(name: string): boolean {
  return !checkDeckDraft({ name, cards: [], isDeckable: () => true, nameMaxLength: DECK_NAME_MAX_LENGTH }).some(
    (issue) => issue.rule === "D1",
  );
}

/** Names a saved deck may carry, astral characters included, in their stored form. */
const nameArb = fc
  .string({ unit: "binary", minLength: 1, maxLength: DECK_NAME_MAX_LENGTH })
  .map(normalizeName)
  .filter((name) => passesD1(name) && new TextDecoder().decode(new TextEncoder().encode(name)) === name);

const deckArb = fc.shuffledSubarray([...DECKABLE], { minLength: 0, maxLength: DECK_SIZE });

const BASE64URL_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_".split("");

describe("the round trip", () => {
  it("R255 decode(encode(name, cards)) is the same name and the same cards, in order, for any legal deck", () => {
    fc.assert(
      fc.property(nameArb, deckArb, (name, cards) => {
        const code = encodeDeckCode(name, cards, catalog);
        const decoded = expectOk(decodeDeckCode(code, catalog, collection));
        expect(decoded.name).toBe(name);
        expect(decoded.cards).toEqual(cards);
        expect(decoded.nameFellBack).toBe(false);
        expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
        expect(decoded.unowned).toEqual([]);
      }),
    );
  });

  it("R255 every code starts with JKO, the version and a dot, and is base64url after it", () => {
    const code = encodeDeckCode("Midrange Humans", DECKABLE.slice(0, DECK_SIZE), catalog);
    expect(code.startsWith(HEADER)).toBe(true);
    expect(code.slice(HEADER.length)).toMatch(/^[A-Za-z0-9_-]+$/);
  });

  it("R255 a full deck with the longest name, in four-byte characters, fits the input limit", () => {
    const name = "🂡".repeat(DECK_NAME_MAX_LENGTH);
    expect(passesD1(name)).toBe(true);
    const code = encodeDeckCode(name, DECKABLE.slice(0, DECK_SIZE), catalog);
    expect(code.length).toBeLessThanOrEqual(DECK_CODE_MAX_INPUT_LENGTH);
    expect(expectOk(decodeDeckCode(code, catalog, collection)).name).toBe(name);
  });

  it("R255 a name is stored normalized and cut to DECK_NAME_MAX_LENGTH characters", () => {
    const long = `  ${"x".repeat(DECK_NAME_MAX_LENGTH + 5)}  `;
    const decoded = expectOk(decodeDeckCode(encodeDeckCode(long, [], catalog), catalog, collection));
    expect(decoded.name).toBe("x".repeat(DECK_NAME_MAX_LENGTH));
    const spaced = expectOk(decodeDeckCode(encodeDeckCode("  Fast   and  loose ", [], catalog), catalog, collection));
    expect(spaced.name).toBe("Fast and loose");
  });

  it("R255 encode writes an unusable name as the import fallback", () => {
    const decoded = expectOk(decodeDeckCode(encodeDeckCode("   ", [DECKABLE[0] ?? ""], catalog), catalog, collection));
    expect(decoded.name).toBe(IMPORTED_DECK_NAME);
  });

  it("R255 encode skips a card with no whole catalog number and an id the catalog does not know", () => {
    const first = DECKABLE[0] ?? "";
    const code = encodeDeckCode("Skips", [TOKEN_ID, "core-nope", first], catalog);
    expect(expectOk(decodeDeckCode(code, catalog, collection)).cards).toEqual([first]);
  });

  it("R255 the code carries catalog numbers, so it survives an id rename", () => {
    const renamed: CatalogSnapshot = {
      version: catalog.version,
      cards: Object.fromEntries(
        Object.values(catalog.cards).map((def) => [`renamed-${def.id}`, { ...def, id: `renamed-${def.id}` }]),
      ),
    };
    const code = encodeDeckCode("Renamed", [fixtureCardId(3), fixtureCardId(7)], catalog);
    expect(expectOk(decodeDeckCode(code, renamed, null)).cards).toEqual([
      `renamed-${fixtureCardId(3)}`,
      `renamed-${fixtureCardId(7)}`,
    ]);
  });
});

describe("decoding never throws", () => {
  const settles = (input: unknown): boolean => {
    const result = decodeDeckCode(input, catalog, collection);
    return result.ok ? Array.isArray(result.cards) : typeof result.message === "string" && result.message.length > 0;
  };

  it("R255 on any string", () => {
    fc.assert(fc.property(fc.string({ unit: "binary", maxLength: DECK_CODE_MAX_INPUT_LENGTH + 8 }), settles));
  });

  it("R255 on the right header over any base64url text", () => {
    fc.assert(
      fc.property(fc.string({ unit: fc.constantFrom(...BASE64URL_CHARS), maxLength: 300 }), (body) =>
        settles(HEADER + body),
      ),
    );
  });

  it("R255 on the right header over the base64url of any bytes", () => {
    fc.assert(fc.property(fc.uint8Array({ maxLength: 200 }), (bytes) => settles(HEADER + base64url(bytes))));
  });

  it("R255 on anything that is not a string", () => {
    for (const input of [undefined, null, 42, {}, [], Symbol("x"), () => HEADER]) {
      expect(decodeDeckCode(input, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.notACode });
    }
  });
});

describe("refusals", () => {
  const code = encodeDeckCode("Refusals", DECKABLE.slice(0, DECK_SIZE), catalog);

  it("R255 input past DECK_CODE_MAX_INPUT_LENGTH is refused unread, even when stripping would leave a valid code", () => {
    const padded = code + " ".repeat(DECK_CODE_MAX_INPUT_LENGTH - code.length + 1);
    expect(padded.length).toBe(DECK_CODE_MAX_INPUT_LENGTH + 1);
    expect(decodeDeckCode(padded, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.tooLong });
    expect(decodeDeckCode(padded.slice(0, -1), catalog, collection).ok).toBe(true);
  });

  it("R255 whitespace around and inside a pasted code is ignored", () => {
    const split = `\n  ${code.slice(0, 7)} \n\t${code.slice(7, 20)}\r\n ${code.slice(20)}  \n`;
    expect(expectOk(decodeDeckCode(split, catalog, collection)).cards).toEqual(DECKABLE.slice(0, DECK_SIZE));
  });

  it("R255 an empty paste asks for a code", () => {
    expect(decodeDeckCode("  \n\t ", catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.empty });
  });

  it("R255 a wrong prefix is not a JackiOh deck code", () => {
    for (const text of ["hello", `ABC1.${code.slice(HEADER.length)}`, "JKO.AAAA", "JKOx.AAAA", "JKO1", "jko1.AAAA"]) {
      expect(decodeDeckCode(text, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.notACode });
    }
  });

  it("decodeDeckCode refuses proto-shaped junk unchanged (#4015)", () => {
    for (const text of ['{"__proto__":{"polluted":true}}', '{"constructor":{"prototype":{"polluted":true}}}']) {
      expect(decodeDeckCode(text, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.notACode });
    }
    expect(({} as Record<string, unknown>)["polluted"]).toBeUndefined();
  });

  it("R255 a newer version says so", () => {
    const newer = `${DECK_CODE_PREFIX}${String(DECK_CODE_VERSION + 1)}.${code.slice(HEADER.length)}`;
    const result = decodeDeckCode(newer, catalog, collection);
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.message.startsWith("This code was made by a newer version of JackiOh.")).toBe(true);
  });

  it("R255 an older or otherwise unknown version is refused with its own sentence", () => {
    // Version 1 is still read; version 0 never was.
    expect(DECK_CODE_CORE_ONLY_VERSION).toBe(DECK_CODE_VERSION - 1);
    const older = `${DECK_CODE_PREFIX}${String(DECK_CODE_CORE_ONLY_VERSION - 1)}.${code.slice(HEADER.length)}`;
    expect(decodeDeckCode(older, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.older });
  });

  it("R255 characters outside base64url, or an impossible length, are damage", () => {
    for (const text of [`${HEADER}AB$D`, `${HEADER}AB+/`, `${HEADER}A`, `${HEADER}ABCDE`]) {
      expect(decodeDeckCode(text, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.damaged });
    }
  });

  it("R255 standard '=' padding is tolerated", () => {
    const unpadded = rawCode("Pad", [1]);
    const padding = "=".repeat((4 - ((unpadded.length - HEADER.length) % 4)) % 4);
    expect(padding.length).toBeGreaterThan(0);
    expect(expectOk(decodeDeckCode(unpadded + padding, catalog, collection)).name).toBe("Pad");
  });

  it("R255 a truncated code is incomplete", () => {
    // Each cut leaves a length base64url can carry: a lone trailing character is damage, not a
    // truncation (`fromBase64Url`), and at DECK_SIZE cards a one-character cut leaves one.
    for (const cut of [2, 3, 4, 8, code.length - HEADER.length - 2]) {
      expect(decodeDeckCode(code.slice(0, code.length - cut), catalog, collection)).toEqual({
        ok: false,
        message: DECK_CODE_MESSAGES.incomplete,
      });
    }
    expect(decodeDeckCode(HEADER, catalog, collection)).toEqual({ ok: false, message: DECK_CODE_MESSAGES.incomplete });
  });

  it("R255 bytes left over after the last card are damage", () => {
    expect(decodeDeckCode(rawCode("Extra", [1, 2], [7]), catalog, collection)).toEqual({
      ok: false,
      message: DECK_CODE_MESSAGES.damaged,
    });
  });

  it("R255 a changed byte fails the checksum", () => {
    const bytes = bodyBytes(code);
    // Byte 1 is the name's first character: the structure still parses, only the sum is wrong.
    bytes[1] = (bytes[1] ?? 0) ^ 0x01;
    expect(decodeDeckCode(HEADER + base64url(bytes), catalog, collection)).toEqual({
      ok: false,
      message: DECK_CODE_MESSAGES.checksum,
    });
  });

  it("R255 a card number too long for four varint bytes is damage", () => {
    // Name "A", one card, whose number runs five continuation-marked bytes.
    const body = [1, 0x41, 1, 0xff, 0xff, 0xff, 0xff, 0x01];
    const sum = fnv1a16(body);
    expect(decodeDeckCode(HEADER + base64url([...body, sum >> 8, sum & 0xff]), catalog, collection)).toEqual({
      ok: false,
      message: DECK_CODE_MESSAGES.damaged,
    });
  });
});

describe("the name", () => {
  it("R255 a name that fails D1 becomes 'Imported deck'", () => {
    const cases: (string | number[])[] = [
      "",
      "   ",
      "bad\u0001name",
      // A code travels between players (R255): a name that displays as text it does not hold (a
      // right-to-left override) or hides characters (a zero-width space) is not taken on.
      "Aggro\u202eorez",
      "Ag\u200bgro",
      "\u200d",
      "y".repeat(DECK_NAME_MAX_LENGTH + 1),
      [0xff, 0xfe, 0x41],
    ];
    for (const name of cases) {
      const decoded = expectOk(decodeDeckCode(rawCode(name, [1, 2]), catalog, collection));
      expect(decoded.name).toBe(IMPORTED_DECK_NAME);
      expect(decoded.nameFellBack).toBe(true);
      expect(decoded.cards).toEqual([fixtureCardId(1), fixtureCardId(2)]);
    }
  });

  it("R255 a usable name comes back in its stored form", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("  Tempo \t Felinors ", [1]), catalog, collection));
    expect(decoded.name).toBe("Tempo Felinors");
    expect(decoded.nameFellBack).toBe(false);
  });
});

describe("what an import drops, and what it flags", () => {
  it("R255 numbers the catalog does not know are dropped and listed", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("Unknown", [1, UNKNOWN_NUMBER, 2, UNKNOWN_NUMBER + 1]), catalog, collection));
    expect(decoded.cards).toEqual([fixtureCardId(1), fixtureCardId(2)]);
    expect(decoded.dropped.unknown).toEqual([UNKNOWN_NUMBER, UNKNOWN_NUMBER + 1]);
  });

  it("R255 Tokens are dropped and listed", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("Tokens", [1, WHOLE_TOKEN_NUMBER]), catalogWithToken, collection));
    expect(decoded.cards).toEqual([fixtureCardId(1)]);
    expect(decoded.dropped.tokens).toEqual([WHOLE_TOKEN_ID]);
  });

  it("R255 copies past MAX_COPIES are dropped, one entry per dropped copy", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("Copies", [1, 1, 2, 1]), catalog, collection));
    expect(decoded.cards).toEqual([fixtureCardId(1), fixtureCardId(2)]);
    expect(decoded.dropped.duplicates).toHaveLength(3 - MAX_COPIES);
    expect(decoded.dropped.duplicates.every((id) => id === fixtureCardId(1))).toBe(true);
  });

  it("R255 cards past DECK_SIZE are dropped and listed in code order", () => {
    const numbers = Array.from({ length: DECK_SIZE + 3 }, (_unused, at) => at + 1);
    const decoded = expectOk(decodeDeckCode(rawCode("Overflow", numbers), catalog, collection));
    expect(decoded.cards).toEqual(numbers.slice(0, DECK_SIZE).map(fixtureCardId));
    expect(decoded.dropped.overflow).toEqual(numbers.slice(DECK_SIZE).map(fixtureCardId));
  });

  it("R255 an encode of an over-full, duplicated deck is cleaned up the same way on import", () => {
    const cards = [...DECKABLE.slice(0, DECK_SIZE), DECKABLE[0] ?? "", DECKABLE[DECK_SIZE] ?? ""];
    const decoded = expectOk(decodeDeckCode(encodeDeckCode("Messy", cards, catalog), catalog, collection));
    expect(decoded.cards).toEqual(DECKABLE.slice(0, DECK_SIZE));
    expect(decoded.dropped.duplicates).toEqual([DECKABLE[0]]);
    expect(decoded.dropped.overflow).toEqual([DECKABLE[DECK_SIZE]]);
  });

  it("R255 cards the player does not own are kept and flagged", () => {
    const partial: Collection = { [fixtureCardId(1)]: 1, [fixtureCardId(3)]: 0 };
    const decoded = expectOk(decodeDeckCode(rawCode("Unowned", [1, 2, 3]), catalog, partial));
    expect(decoded.cards).toEqual([fixtureCardId(1), fixtureCardId(2), fixtureCardId(3)]);
    expect(decoded.unowned).toEqual([fixtureCardId(2), fixtureCardId(3)]);
  });

  it("R255 with no collection, ownership is unknown and nothing is flagged", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("No collection", [1, 2]), catalog, null));
    expect(decoded.unowned).toEqual([]);
  });
});

describe("version 2: a card's number carries its set (patch v0.2.0, B2.2)", () => {
  /** A card of another set: Classic and Classic+ reuse Core's indices. */
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const CLASSIC_1 = "classic-001";
  const PLUS_1 = "classicplus-001";
  const threeSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [CLASSIC_1]: setDef(CLASSIC_1, "Classic", "1"),
      [PLUS_1]: setDef(PLUS_1, "Classic+", "1"),
      "classicplus-012-1": { ...setDef("classicplus-012-1", "Classic+", "12.1"), token: true, tags: ["Token"], rarity: "Token" },
    },
  };

  it("R255 numbers a card by its set: Core n, Classic 1000 + n, Classic+ 2000 + n", () => {
    expect(DECK_CODE_VERSION).toBe(2);
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({ Core: 0, Classic: 1000, "Classic+": 2000 });
    expect(catalogNumberOf({ set: "Core", index: "43" })).toBe(43);
    expect(catalogNumberOf({ set: "Classic", index: "43" })).toBe(1043);
    expect(catalogNumberOf({ set: "Classic+", index: "78" })).toBe(2078);
    // A token's index is no number, and a set without an offset has none.
    expect(catalogNumberOf({ set: "Classic+", index: "12.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Classic+", index: "T-AI-1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Boss", index: "1" })).toBeUndefined();
  });

  it("R255 writes the three #1s as three numbers, LEB128, and reads each back to its own set", () => {
    const code = encodeDeckCode("Three sets", [fixtureCardId(1), CLASSIC_1, PLUS_1], threeSets);
    expect(code.startsWith(`${DECK_CODE_PREFIX}2.`)).toBe(true);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 3] [1] [1001: 0xe9 0x07] [2001: 0xd1 0x0f]
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([3, 1, ...varint(1001), ...varint(2001)]);
    expect(expectOk(decodeDeckCode(code, threeSets, null)).cards).toEqual([fixtureCardId(1), CLASSIC_1, PLUS_1]);
  });

  it("R255 reads a version 1 code's numbers as Core's, so every code minted before v0.2.0 still imports", () => {
    const v1 = `${DECK_CODE_PREFIX}${String(DECK_CODE_CORE_ONLY_VERSION)}.`;
    const decoded = expectOk(decodeDeckCode(rawCode("Old deck", [1, 2, 1001], [], v1), threeSets, null));
    // 1 and 2 are Core #1 and #2; 1001 was never a Core number, so it is unknown there.
    expect(decoded.cards).toEqual([fixtureCardId(1), fixtureCardId(2)]);
    expect(decoded.dropped.unknown).toEqual([1001]);
  });

  it("R255 drops a version 2 number whose set or card the catalog does not have", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("Unknown sets", [1001, 1002, 3001, 4001, 2001]), threeSets, null));
    expect(decoded.cards).toEqual([CLASSIC_1, PLUS_1]);
    expect(decoded.dropped.unknown).toEqual([1002, 3001, 4001]);
  });
});

describe("R1410 the Meditative set's numbers: 3000 + n (the release, issue #553)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const CLASSIC_1 = "classic-001";
  const CLASSIC_43 = "classic-043";
  const PLUS_1 = "classicplus-001";
  const PLUS_78 = "classicplus-078";
  const MEDITATIVE_1 = "meditative-001";
  const MEDITATIVE_102 = "meditative-102";
  const MEDITATIVE_TOKEN = "meditative-039-1";
  const fourSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [CLASSIC_1]: setDef(CLASSIC_1, "Classic", "1"),
      [CLASSIC_43]: setDef(CLASSIC_43, "Classic", "43"),
      [PLUS_1]: setDef(PLUS_1, "Classic+", "1"),
      [PLUS_78]: setDef(PLUS_78, "Classic+", "78"),
      [MEDITATIVE_1]: setDef(MEDITATIVE_1, "Meditative", "1"),
      [MEDITATIVE_102]: setDef(MEDITATIVE_102, "Meditative", "102"),
      [MEDITATIVE_TOKEN]: {
        ...setDef(MEDITATIVE_TOKEN, "Meditative", "39.1"),
        token: true,
        tags: ["CN", "Token"],
        rarity: "Token",
      },
    },
  };

  /** A version 2 code exactly as this client wrote it before the Meditative set had an offset. */
  const MINTED_BEFORE = "JKO2.EkJlZm9yZSB0aGUgcmVsZWFzZQUrkwieEAHpB0eO";
  const MINTED_CARDS: readonly string[] = [fixtureCardId(43), CLASSIC_43, PLUS_78, fixtureCardId(1), CLASSIC_1];

  it("R1410 numbers a Meditative card 3000 + n, after Classic+'s 2000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({ Core: 0, Classic: 1000, "Classic+": 2000, Meditative: 3000 });
    expect(catalogNumberOf({ set: "Meditative", index: "1" })).toBe(3001);
    expect(catalogNumberOf({ set: "Meditative", index: "102" })).toBe(3102);
    expect(catalogNumberOf({ set: "Meditative", index: "39.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Core", index: "43" })).toBe(43);
    expect(catalogNumberOf({ set: "Classic", index: "43" })).toBe(1043);
    expect(catalogNumberOf({ set: "Classic+", index: "78" })).toBe(2078);
  });

  it("R1410 a code minted before the Meditative set had a number is byte for byte the code written now, and reads back the same", () => {
    expect(encodeDeckCode("Before the release", MINTED_CARDS, fourSets)).toBe(MINTED_BEFORE);
    const decoded = expectOk(decodeDeckCode(MINTED_BEFORE, fourSets, null));
    expect(decoded.name).toBe("Before the release");
    expect(decoded.cards).toEqual(MINTED_CARDS);
    expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
  });

  it("R1410 writes the four sets' #1s as four numbers, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), CLASSIC_1, PLUS_1, MEDITATIVE_1, MEDITATIVE_102];
    const code = encodeDeckCode("Four sets", cards, fourSets);
    expect(code.startsWith(`${DECK_CODE_PREFIX}2.`)).toBe(true);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 5] [1] [1001] [2001] [3001: 0xb9 0x17] [3102: 0x9e 0x18]
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([
      5,
      1,
      ...varint(1001),
      ...varint(2001),
      ...varint(3001),
      ...varint(3102),
    ]);
    expect(varint(3001)).toEqual([0xb9, 0x17]);
    expect(expectOk(decodeDeckCode(code, fourSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set yet (the server's before the release, R1420) drops its numbers as unknown", () => {
    const decoded = expectOk(decodeDeckCode(rawCode("Too soon", [1, 3001, 3102]), catalog, null));
    expect(decoded.cards).toEqual([fixtureCardId(1)]);
    expect(decoded.dropped.unknown).toEqual([3001, 3102]);
    // A version 1 code's numbers are Core's, so 3001 there was never a Meditative card.
    const v1 = `${DECK_CODE_PREFIX}${String(DECK_CODE_CORE_ONLY_VERSION)}.`;
    expect(expectOk(decodeDeckCode(rawCode("Old", [1, 3001], [], v1), fourSets, null)).dropped.unknown).toEqual([3001]);
  });
});

describe("R1410 the Meditative+ set's numbers: 4000 + n (the release, v0.4.0, issue #1187)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const CLASSIC_43 = "classic-043";
  const PLUS_78 = "classicplus-078";
  const MEDITATIVE_1 = "meditative-001";
  const MEDITATIVE_102 = "meditative-102";
  const MEDITATIVE_PLUS_1 = "meditativeplus-001";
  const MEDITATIVE_PLUS_26 = "meditativeplus-026";
  const MEDITATIVE_PLUS_TOKEN = "meditativeplus-016-1";
  const fiveSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [CLASSIC_43]: setDef(CLASSIC_43, "Classic", "43"),
      [PLUS_78]: setDef(PLUS_78, "Classic+", "78"),
      [MEDITATIVE_1]: setDef(MEDITATIVE_1, "Meditative", "1"),
      [MEDITATIVE_102]: setDef(MEDITATIVE_102, "Meditative", "102"),
      [MEDITATIVE_PLUS_1]: setDef(MEDITATIVE_PLUS_1, "Meditative+", "1"),
      [MEDITATIVE_PLUS_26]: setDef(MEDITATIVE_PLUS_26, "Meditative+", "26"),
      [MEDITATIVE_PLUS_TOKEN]: {
        ...setDef(MEDITATIVE_PLUS_TOKEN, "Meditative+", "16.1"),
        token: true,
        tags: ["Human", "Prime", "Token"],
        rarity: "Token",
      },
    },
  };
  /** The same catalog without the set, as a catalog from before the release holds it (R1420). */
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(fiveSets.cards).filter(([, def]) => def.set !== "Meditative+")),
  };

  /** A version 2 code exactly as this client wrote it before the Meditative+ set had an offset. */
  const MINTED_BEFORE = "JKO2.EkJlZm9yZSBNZWRpdGF0aXZlKwYrkwieELkXnhgBIfE";
  const MINTED_CARDS: readonly string[] = [fixtureCardId(43), CLASSIC_43, PLUS_78, MEDITATIVE_1, MEDITATIVE_102, fixtureCardId(1)];

  it("R1410 numbers a Meditative+ card 4000 + n, after Meditative's 3000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({ Core: 0, Classic: 1000, "Classic+": 2000, Meditative: 3000, "Meditative+": 4000 });
    expect(catalogNumberOf({ set: "Meditative+", index: "1" })).toBe(4001);
    expect(catalogNumberOf({ set: "Meditative+", index: "26" })).toBe(4026);
    expect(catalogNumberOf({ set: "Meditative+", index: "16.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Core", index: "43" })).toBe(43);
    expect(catalogNumberOf({ set: "Classic", index: "43" })).toBe(1043);
    expect(catalogNumberOf({ set: "Classic+", index: "78" })).toBe(2078);
    expect(catalogNumberOf({ set: "Meditative", index: "102" })).toBe(3102);
  });

  it("R1410 a code minted before the Meditative+ set had a number is byte for byte the code written now, and reads back the same", () => {
    expect(encodeDeckCode("Before Meditative+", MINTED_CARDS, fiveSets)).toBe(MINTED_BEFORE);
    for (const cards of [fiveSets, withoutSet]) {
      const decoded = expectOk(decodeDeckCode(MINTED_BEFORE, cards, null));
      expect(decoded.name).toBe("Before Meditative+");
      expect(decoded.cards).toEqual(MINTED_CARDS);
      expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
    }
  });

  it("R1410 writes the five sets' cards as five sets' numbers, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), CLASSIC_43, PLUS_78, MEDITATIVE_102, MEDITATIVE_PLUS_1, MEDITATIVE_PLUS_26];
    const code = encodeDeckCode("Five sets", [...cards, MEDITATIVE_PLUS_TOKEN], fiveSets);
    expect(code.startsWith(`${DECK_CODE_PREFIX}2.`)).toBe(true);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 6] [1] [1043] [2078] [3102] [4001: 0xa1 0x1f] [4026: 0xba 0x1f]; the token has no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([
      6,
      1,
      ...varint(1043),
      ...varint(2078),
      ...varint(3102),
      ...varint(4001),
      ...varint(4026),
    ]);
    expect(varint(4001)).toEqual([0xa1, 0x1f]);
    expect(expectOk(decodeDeckCode(code, fiveSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), MEDITATIVE_PLUS_1, MEDITATIVE_102, MEDITATIVE_PLUS_26], fiveSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), MEDITATIVE_102]);
    expect(decoded.dropped.unknown).toEqual([4001, 4026]);
    const v1 = `${DECK_CODE_PREFIX}${String(DECK_CODE_CORE_ONLY_VERSION)}.`;
    expect(expectOk(decodeDeckCode(rawCode("Old", [1, 4001], [], v1), fiveSets, null)).dropped.unknown).toEqual([4001]);
  });
});

describe("R1410 the Stinkyscape set's numbers: 5000 + n (the release, issue #1884)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const CLASSIC_43 = "classic-043";
  const PLUS_78 = "classicplus-078";
  const MEDITATIVE_102 = "meditative-102";
  const MEDITATIVE_PLUS_26 = "meditativeplus-026";
  const STINKYSCAPE_1 = "stinkyscape-001";
  const STINKYSCAPE_175 = "stinkyscape-175";
  const STINKYSCAPE_TOKEN = "stinkyscape-004-1";
  const STINKYSCAPE_SHARED = "stinkyscape-t-drone-interceptor";
  const sixSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [CLASSIC_43]: setDef(CLASSIC_43, "Classic", "43"),
      [PLUS_78]: setDef(PLUS_78, "Classic+", "78"),
      [MEDITATIVE_102]: setDef(MEDITATIVE_102, "Meditative", "102"),
      [MEDITATIVE_PLUS_26]: setDef(MEDITATIVE_PLUS_26, "Meditative+", "26"),
      [STINKYSCAPE_1]: setDef(STINKYSCAPE_1, "Stinkyscape", "1"),
      [STINKYSCAPE_175]: setDef(STINKYSCAPE_175, "Stinkyscape", "175"),
      [STINKYSCAPE_TOKEN]: {
        ...setDef(STINKYSCAPE_TOKEN, "Stinkyscape", "4.1"),
        token: true,
        tags: ["Terminus", "Token"],
        rarity: "Token",
      },
      [STINKYSCAPE_SHARED]: {
        ...setDef(STINKYSCAPE_SHARED, "Stinkyscape", "T-drone-interceptor"),
        token: true,
        tags: ["Token"],
        rarity: "Token",
      },
    },
  };
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(sixSets.cards).filter(([, def]) => def.set !== "Stinkyscape")),
  };

  /** A version 2 code exactly as this client wrote it before the Stinkyscape set had an offset. */
  const MINTED_BEFORE = "JKO2.EkJlZm9yZSBTdGlua3lzY2FwZQYrkwieEJ4Yuh8BTLs";
  const MINTED_CARDS: readonly string[] = [fixtureCardId(43), CLASSIC_43, PLUS_78, MEDITATIVE_102, MEDITATIVE_PLUS_26, fixtureCardId(1)];

  it("R1410 numbers a Stinkyscape card 5000 + n, after Meditative+'s 4000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({
      Core: 0,
      Classic: 1000,
      "Classic+": 2000,
      Meditative: 3000,
      "Meditative+": 4000,
      Stinkyscape: 5000,
    });
    expect(catalogNumberOf({ set: "Stinkyscape", index: "1" })).toBe(5001);
    expect(catalogNumberOf({ set: "Stinkyscape", index: "175" })).toBe(5175);
    // Its tokens carry "N.k" or "T-…" indices, so no code can name one, as for every set.
    expect(catalogNumberOf({ set: "Stinkyscape", index: "4.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Stinkyscape", index: "T-drone-interceptor" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Core", index: "43" })).toBe(43);
    expect(catalogNumberOf({ set: "Meditative", index: "102" })).toBe(3102);
    expect(catalogNumberOf({ set: "Meditative+", index: "26" })).toBe(4026);
  });

  it("R1410 a code minted before the Stinkyscape set had a number is byte for byte the code written now, and reads back the same", () => {
    expect(encodeDeckCode("Before Stinkyscape", MINTED_CARDS, sixSets)).toBe(MINTED_BEFORE);
    for (const cards of [sixSets, withoutSet]) {
      const decoded = expectOk(decodeDeckCode(MINTED_BEFORE, cards, null));
      expect(decoded.name).toBe("Before Stinkyscape");
      expect(decoded.cards).toEqual(MINTED_CARDS);
      expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
    }
  });

  it("R1410 writes the six sets' cards as six sets' numbers, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), CLASSIC_43, PLUS_78, MEDITATIVE_102, MEDITATIVE_PLUS_26, STINKYSCAPE_1, STINKYSCAPE_175];
    const code = encodeDeckCode("Six sets", [...cards, STINKYSCAPE_TOKEN, STINKYSCAPE_SHARED], sixSets);
    expect(code.startsWith(`${DECK_CODE_PREFIX}2.`)).toBe(true);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 7] [1] [1043] [2078] [3102] [4026] [5001: 0x89 0x27] [5175: 0xb7 0x28]; the tokens have no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([
      7,
      1,
      ...varint(1043),
      ...varint(2078),
      ...varint(3102),
      ...varint(4026),
      ...varint(5001),
      ...varint(5175),
    ]);
    expect(varint(5001)).toEqual([0x89, 0x27]);
    expect(expectOk(decodeDeckCode(code, sixSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), STINKYSCAPE_1, MEDITATIVE_PLUS_26, STINKYSCAPE_175], sixSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), MEDITATIVE_PLUS_26]);
    expect(decoded.dropped.unknown).toEqual([5001, 5175]);
    const v1 = `${DECK_CODE_PREFIX}${String(DECK_CODE_CORE_ONLY_VERSION)}.`;
    expect(expectOk(decodeDeckCode(rawCode("Old", [1, 5001], [], v1), sixSets, null)).dropped.unknown).toEqual([5001]);
  });
});

describe("R1410 the Training Grounds set's numbers: 6000 + n (the release, issue #2204)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const MEDITATIVE_PLUS_26 = "meditativeplus-026";
  const STINKYSCAPE_175 = "stinkyscape-175";
  const TRAINING_1 = "traininggrounds-001";
  const TRAINING_40 = "traininggrounds-040";
  const TRAINING_SNAPSHOT = "traininggrounds-060";
  const TRAINING_TOKEN = "traininggrounds-039-1";
  const sevenSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [MEDITATIVE_PLUS_26]: setDef(MEDITATIVE_PLUS_26, "Meditative+", "26"),
      [STINKYSCAPE_175]: setDef(STINKYSCAPE_175, "Stinkyscape", "175"),
      [TRAINING_1]: setDef(TRAINING_1, "Training Grounds", "1"),
      [TRAINING_40]: setDef(TRAINING_40, "Training Grounds", "40"),
      [TRAINING_SNAPSHOT]: setDef(TRAINING_SNAPSHOT, "Training Grounds", "60"),
      [TRAINING_TOKEN]: {
        ...setDef(TRAINING_TOKEN, "Training Grounds", "39.1"),
        token: true,
        tags: ["Token"],
        rarity: "Token",
      },
    },
  };
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(sevenSets.cards).filter(([, def]) => def.set !== "Training Grounds")),
  };

  /** A version 2 code exactly as this client wrote it before Training Grounds had an offset. */
  const MINTED_BEFORE = "JKO2.F0JlZm9yZSBUcmFpbmluZyBHcm91bmRzBCu6H7coAc7u";
  const MINTED_CARDS: readonly string[] = [fixtureCardId(43), MEDITATIVE_PLUS_26, STINKYSCAPE_175, fixtureCardId(1)];

  it("R1410 numbers a Training Grounds card 6000 + n, after Stinkyscape's 5000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({
      Core: 0,
      Classic: 1000,
      "Classic+": 2000,
      Meditative: 3000,
      "Meditative+": 4000,
      Stinkyscape: 5000,
      "Training Grounds": 6000,
    });
    expect(catalogNumberOf({ set: "Training Grounds", index: "1" })).toBe(6001);
    expect(catalogNumberOf({ set: "Training Grounds", index: "40" })).toBe(6040);
    // A snapshot (#41–#60) is a card of the set like any other.
    expect(catalogNumberOf({ set: "Training Grounds", index: "60" })).toBe(6060);
    expect(catalogNumberOf({ set: "Training Grounds", index: "39.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Stinkyscape", index: "175" })).toBe(5175);
  });

  it("R1410 a code minted before the Training Grounds set had a number is byte for byte the code written now, and reads back the same", () => {
    expect(encodeDeckCode("Before Training Grounds", MINTED_CARDS, sevenSets)).toBe(MINTED_BEFORE);
    for (const cards of [sevenSets, withoutSet]) {
      const decoded = expectOk(decodeDeckCode(MINTED_BEFORE, cards, null));
      expect(decoded.name).toBe("Before Training Grounds");
      expect(decoded.cards).toEqual(MINTED_CARDS);
      expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
    }
  });

  it("R1410 writes the Training Grounds cards as 6000 + n, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), STINKYSCAPE_175, TRAINING_1, TRAINING_40, TRAINING_SNAPSHOT];
    const code = encodeDeckCode("Seven sets", [...cards, TRAINING_TOKEN], sevenSets);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 5] [1] [5175] [6001: 0xf1 0x2e] [6040] [6060]; the token has no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([5, 1, ...varint(5175), ...varint(6001), ...varint(6040), ...varint(6060)]);
    expect(varint(6001)).toEqual([0xf1, 0x2e]);
    expect(expectOk(decodeDeckCode(code, sevenSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), TRAINING_1, STINKYSCAPE_175, TRAINING_SNAPSHOT], sevenSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), STINKYSCAPE_175]);
    expect(decoded.dropped.unknown).toEqual([6001, 6060]);
  });
});

describe("R1410 the Stinkyscape+ set's numbers: 7000 + n (the release, issue #3573)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const TRAINING_60 = "traininggrounds-060";
  const STINKYSCAPE_175 = "stinkyscape-175";
  const PLUS_1 = "stinkyscapeplus-001";
  const PLUS_64 = "stinkyscapeplus-064";
  const PLUS_166 = "stinkyscapeplus-166";
  const PLUS_TOKEN = "stinkyscapeplus-133-1";
  const eightSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [STINKYSCAPE_175]: setDef(STINKYSCAPE_175, "Stinkyscape", "175"),
      [TRAINING_60]: setDef(TRAINING_60, "Training Grounds", "60"),
      [PLUS_1]: setDef(PLUS_1, "Stinkyscape+", "1"),
      [PLUS_64]: setDef(PLUS_64, "Stinkyscape+", "64"),
      [PLUS_166]: setDef(PLUS_166, "Stinkyscape+", "166"),
      [PLUS_TOKEN]: {
        ...setDef(PLUS_TOKEN, "Stinkyscape+", "133.1"),
        token: true,
        tags: ["Token"],
        rarity: "Token",
      },
    },
  };
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(eightSets.cards).filter(([, def]) => def.set !== "Stinkyscape+")),
  };

  /** A version 2 code exactly as this client wrote it before the Stinkyscape+ set had an offset. */
  const MINTED_BEFORE = "JKO2.E0JlZm9yZSBTdGlua3lzY2FwZSsEK7corC8BN5A";
  const MINTED_CARDS: readonly string[] = [fixtureCardId(43), STINKYSCAPE_175, TRAINING_60, fixtureCardId(1)];

  it("R1410 numbers a Stinkyscape+ card 7000 + n, after Training Grounds' 6000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({
      Core: 0,
      Classic: 1000,
      "Classic+": 2000,
      Meditative: 3000,
      "Meditative+": 4000,
      Stinkyscape: 5000,
      "Training Grounds": 6000,
      "Stinkyscape+": 7000,
    });
    expect(catalogNumberOf({ set: "Stinkyscape+", index: "1" })).toBe(7001);
    expect(catalogNumberOf({ set: "Stinkyscape+", index: "64" })).toBe(7064);
    expect(catalogNumberOf({ set: "Stinkyscape+", index: "166" })).toBe(7166);
    expect(catalogNumberOf({ set: "Stinkyscape+", index: "133.1" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Training Grounds", index: "60" })).toBe(6060);
  });

  it("R1410 a code minted before the Stinkyscape+ set had a number is byte for byte the code written now, and reads back the same", () => {
    expect(encodeDeckCode("Before Stinkyscape+", MINTED_CARDS, eightSets)).toBe(MINTED_BEFORE);
    for (const cards of [eightSets, withoutSet]) {
      const decoded = expectOk(decodeDeckCode(MINTED_BEFORE, cards, null));
      expect(decoded.name).toBe("Before Stinkyscape+");
      expect(decoded.cards).toEqual(MINTED_CARDS);
      expect(decoded.dropped).toEqual({ unknown: [], tokens: [], duplicates: [], overflow: [] });
    }
  });

  it("R1410 writes the Stinkyscape+ cards as 7000 + n, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), TRAINING_60, PLUS_1, PLUS_64, PLUS_166];
    const code = encodeDeckCode("Eight sets", [...cards, PLUS_TOKEN], eightSets);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 5] [1] [6060] [7001: 0xd9 0x36] [7064] [7166]; the token has no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([5, 1, ...varint(6060), ...varint(7001), ...varint(7064), ...varint(7166)]);
    expect(varint(7001)).toEqual([0xd9, 0x36]);
    expect(expectOk(decodeDeckCode(code, eightSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), PLUS_1, TRAINING_60, PLUS_166], eightSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), TRAINING_60]);
    expect(decoded.dropped.unknown).toEqual([7001, 7166]);
  });
});

describe("R1410 R5222000 the Felinors vs Humans set's numbers: 8000 + n (the release, issue #5222)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const PLUS_166 = "stinkyscapeplus-166";
  const FVH_1 = "felinorsvshumans-001";
  const FVH_100 = "felinorsvshumans-100";
  const FVH_197 = "felinorsvshumans-197";
  const FVH_TOKEN = "felinorsvshumans-112-13";
  const nineSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [PLUS_166]: setDef(PLUS_166, "Stinkyscape+", "166"),
      [FVH_1]: setDef(FVH_1, "Felinors vs Humans", "1"),
      [FVH_100]: setDef(FVH_100, "Felinors vs Humans", "100"),
      [FVH_197]: setDef(FVH_197, "Felinors vs Humans", "197"),
      [FVH_TOKEN]: {
        ...setDef(FVH_TOKEN, "Felinors vs Humans", "112.13"),
        token: true,
        tags: ["Token"],
        rarity: "Token",
      },
    },
  };
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(nineSets.cards).filter(([, def]) => def.set !== "Felinors vs Humans")),
  };

  it("R1410 numbers a Felinors vs Humans card 8000 + n, after Stinkyscape+'s 7000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({
      Core: 0,
      Classic: 1000,
      "Classic+": 2000,
      Meditative: 3000,
      "Meditative+": 4000,
      Stinkyscape: 5000,
      "Training Grounds": 6000,
      "Stinkyscape+": 7000,
      "Felinors vs Humans": 8000,
    });
    expect(catalogNumberOf({ set: "Felinors vs Humans", index: "1" })).toBe(8001);
    expect(catalogNumberOf({ set: "Felinors vs Humans", index: "197" })).toBe(8197);
    expect(catalogNumberOf({ set: "Felinors vs Humans", index: "112.13" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Stinkyscape+", index: "166" })).toBe(7166);
  });

  it("R1410 writes the Felinors vs Humans cards as 8000 + n, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), PLUS_166, FVH_1, FVH_100, FVH_197];
    const code = encodeDeckCode("Nine sets", [...cards, FVH_TOKEN], nineSets);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 5] [1] [7166] [8001] [8100] [8197]; the token has no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([5, 1, ...varint(7166), ...varint(8001), ...varint(8100), ...varint(8197)]);
    expect(expectOk(decodeDeckCode(code, nineSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), FVH_1, PLUS_166, FVH_197], nineSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), PLUS_166]);
    expect(decoded.dropped.unknown).toEqual([8001, 8197]);
  });
});

describe("R1410 R5677000 the Stinkyscape++ set's numbers: 9000 + n (the release, issue #5677)", () => {
  function setDef(id: string, set: CardDef["set"], index: string): CardDef {
    return { ...unitDef(id, index, false), set };
  }
  const FVH_197 = "felinorsvshumans-197";
  const SPP_1 = "stinkyscapeplusplus-001";
  const SPP_13 = "stinkyscapeplusplus-013";
  const SPP_43 = "stinkyscapeplusplus-043";
  const SPP_TOKEN = "stinkyscapeplusplus-t-water";
  const tenSets: CatalogSnapshot = {
    version: catalog.version,
    cards: {
      ...catalog.cards,
      [FVH_197]: setDef(FVH_197, "Felinors vs Humans", "197"),
      [SPP_1]: setDef(SPP_1, "Stinkyscape++", "1"),
      [SPP_13]: setDef(SPP_13, "Stinkyscape++", "13"),
      [SPP_43]: setDef(SPP_43, "Stinkyscape++", "43"),
      [SPP_TOKEN]: {
        ...setDef(SPP_TOKEN, "Stinkyscape++", "T-water"),
        token: true,
        tags: ["Resource", "Token"],
        rarity: "Token",
      },
    },
  };
  const withoutSet: CatalogSnapshot = {
    version: catalog.version,
    cards: Object.fromEntries(Object.entries(tenSets.cards).filter(([, def]) => def.set !== "Stinkyscape++")),
  };

  it("R1410 R5677000 numbers a Stinkyscape++ card 9000 + n, after Felinors vs Humans' 8000, and moves no other set's offset", () => {
    expect(CATALOG_NUMBER_SET_OFFSETS).toMatchObject({
      Core: 0,
      Classic: 1000,
      "Classic+": 2000,
      Meditative: 3000,
      "Meditative+": 4000,
      Stinkyscape: 5000,
      "Training Grounds": 6000,
      "Stinkyscape+": 7000,
      "Felinors vs Humans": 8000,
      "Stinkyscape++": 9000,
    });
    expect(catalogNumberOf({ set: "Stinkyscape++", index: "1" })).toBe(9001);
    expect(catalogNumberOf({ set: "Stinkyscape++", index: "43" })).toBe(9043);
    expect(catalogNumberOf({ set: "Stinkyscape++", index: "T-water" })).toBeUndefined();
    expect(catalogNumberOf({ set: "Felinors vs Humans", index: "197" })).toBe(8197);
  });

  it("R1410 R5677000 writes the Stinkyscape++ cards as 9000 + n, LEB128, and reads each back to its own set", () => {
    const cards = [fixtureCardId(1), FVH_197, SPP_1, SPP_13, SPP_43];
    const code = encodeDeckCode("Ten sets", [...cards, SPP_TOKEN], tenSets);
    const bytes = bodyBytes(code);
    const nameLength = bytes[0] ?? 0;
    // [count 5] [1] [8197] [9001] [9013] [9043]; the token has no number.
    expect(bytes.slice(1 + nameLength, bytes.length - 2)).toEqual([5, 1, ...varint(8197), ...varint(9001), ...varint(9013), ...varint(9043)]);
    expect(expectOk(decodeDeckCode(code, tenSets, null)).cards).toEqual(cards);
  });

  it("R1410 a catalog that does not hold the set (one from before the release, R1420) drops its numbers as unknown", () => {
    const code = encodeDeckCode("Too soon", [fixtureCardId(1), SPP_1, FVH_197, SPP_43], tenSets);
    const decoded = expectOk(decodeDeckCode(code, withoutSet, null));
    expect(decoded.cards).toEqual([fixtureCardId(1), FVH_197]);
    expect(decoded.dropped.unknown).toEqual([9001, 9043]);
  });
});
