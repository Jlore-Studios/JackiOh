// R631 (SPEC §10.11 "Music"): the rendered music on disk, its manifest, its size cap, its license
// record, the cards that play it, and `gen-music.mjs --check`. R1352: every Legendary's and Mythic's
// own intro, tokens printed so included, over the sets that ship; R2722000: a Mythic's outlasts them all.
// R4596000: the single-player Infinite Assault set's 44, which never ships to a deck, have theirs too, and the
// Stinkyscape++ set's 11 came with its look and sound (#5689), before it shipped (R5677000).

import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, openSync, closeSync, ftruncateSync, readFileSync, readSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { SHIPPED_SETS, type SetName } from "@jackioh/shared";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

import { MUSIC_BUDGET_BYTES, MUSIC_INTRO_LEGENDARY_MAX_S, MUSIC_INTRO_MAX_S, MUSIC_INTRO_MIN_S, MUSIC_STATIONS } from "./constants.ts";
import { MENU_TRACK, RESULT_TRACKS, dangerTrack, modeTracks, parseMusicCards, parseMusicManifest, startTrack, stationTracks } from "./musicData.ts";
import { MUSIC_CARDS, MUSIC_MANIFEST } from "./soundTables.ts";
import { loadSoundTables } from "./soundTablesLoader.ts";

const here = dirname(fileURLToPath(import.meta.url));
const WEB = resolve(here, "../..");
const REPO = resolve(WEB, "../..");
const MUSIC_DIR = join(WEB, "public/audio/music");
const GEN_MUSIC = join(WEB, "scripts/gen-music.mjs");
const LICENSES = join(REPO, "assets/music/LICENSES.md");
const CATALOG = JSON.parse(readFileSync(join(REPO, "crates/cards/catalog.json"), "utf8")) as Record<
  string,
  { set: SetName; rarity?: string; token?: boolean; printedRarity?: string; lookOf?: string }
>;
const BLOCK = 4096;
const CHECK_TIMEOUT_MS = 60_000;

const entries = Object.entries(MUSIC_MANIFEST.files);
const scratch: string[] = [];

beforeAll(async () => {
  await loadSoundTables();
});

afterAll(() => {
  for (const dir of scratch) rmSync(dir, { recursive: true, force: true });
});

/** R1352: the cards of `sets` that open their play with an intro of their own: every Legendary and Mythic. */
function introCards(sets: readonly SetName[]): string[] {
  return Object.entries(CATALOG)
    .filter(([, c]) => sets.includes(c.set))
    .filter(([, c]) => {
      const rarity = c.token === true ? c.printedRarity : c.rarity;
      return rarity === "Legendary" || rarity === "Mythic";
    })
    .map(([id]) => id);
}

const CATALOG_SETS = [...new Set(Object.values(CATALOG).map((c) => c.set))];

function check(root?: string): { status: number | null; out: string } {
  const result = spawnSync(process.execPath, [GEN_MUSIC, "--check", ...(root === undefined ? [] : ["--root", root])], { encoding: "utf8" });
  return { status: result.status, out: `${result.stdout}${result.stderr}` };
}

describe("R631 the rendered music", () => {
  it("R631 has a file for every manifest entry, of the manifest's size, each an M4A", () => {
    for (const [id, track] of entries) {
      const file = join(MUSIC_DIR, `${id}.m4a`);
      expect(statSync(file).size, id).toBe(track.bytes);
      // The header alone: the 60 MB of every file read whole timed this test out under the full suite's load.
      const head = Buffer.alloc(12);
      const fd = openSync(file, "r");
      try {
        readSync(fd, head, 0, head.length, 0);
      } finally {
        closeSync(fd);
      }
      expect(head.toString("latin1", 4, 8), `${id} ftyp`).toBe("ftyp");
      expect(head.toString("latin1", 8, 12), `${id} brand`).toBe("M4A ");
    }
    const onDisk = readdirSync(MUSIC_DIR).filter((f) => f.endsWith(".m4a")).map((f) => f.slice(0, -4)).sort();
    expect(onDisk).toEqual(entries.map(([id]) => id).sort());
  });

  it("R631 R5677002 R8012000 R8017000 R8011000 R8015000 R8014000 R8016000 R9663172 R9953002 stays under its size cap, counted in whole disk blocks", () => {
    const total = entries.reduce((sum, [, t]) => sum + Math.ceil(t.bytes / BLOCK) * BLOCK, 0);
    expect(total).toBeLessThanOrEqual(MUSIC_BUDGET_BYTES);
  });

  it("R631 gives every station at least two in-game tracks, a low-health track and a match-start sting, and has the shared tracks", () => {
    for (const station of MUSIC_STATIONS) {
      expect(stationTracks(station).length, station).toBeGreaterThanOrEqual(2);
      expect(MUSIC_MANIFEST.files[dangerTrack(station)]?.loop, `${station} danger`).toBe(true);
      expect(MUSIC_MANIFEST.files[startTrack(station)]?.loop, `${station} start`).toBe(false);
    }
    for (const id of [MENU_TRACK, ...Object.values(RESULT_TRACKS)]) expect(MUSIC_MANIFEST.files[id]?.loop, id).toBe(true);
  });

  it("R631 loops a whole number of bars, and hands a sting off on a bar line", () => {
    for (const [id, t] of entries) {
      const bar = (60 / t.bpm) * t.beatsPerBar;
      const bars = t.loop ? ((t.loopEnd ?? 0) - (t.loopStart ?? 0)) / bar : (t.handoff ?? 0) / bar;
      expect(Math.abs(bars - Math.round(bars)), `${id}: ${bars} bars`).toBeLessThan(1e-3);
      expect(Math.round(bars), id).toBeGreaterThan(0);
      if (t.loop) {
        // The tail past the loop's end is what lets a decoder's priming offset loop cleanly.
        expect(t.duration - (t.loopEnd ?? 0), id).toBeGreaterThan(0.25);
        // #51: two to four minutes for whatever can play for a long stretch (the menu, a station's
        // tracks); a result's loop plays for a moment, so it is shorter, though longer than a few bars.
        const minimum = /^(tavern|edm|lofi|epic)-(\d+|danger)$/.test(id) || id === MENU_TRACK ? 120 : 15;
        expect((t.loopEnd ?? 0) - (t.loopStart ?? 0), id).toBeGreaterThanOrEqual(minimum - 1e-6);
      }
    }
  });

  it("R9953000 R9953001 has three tavern and three combat tunes for Battlegrounds, with their stems in step, and its four stings", () => {
    const names = { tavern: ["house", "tense"], combat: ["pulse", "drive", "theme", "peak", "tense"] };
    for (const kind of ["tavern", "combat"] as const) {
      const ids = modeTracks(kind, MUSIC_MANIFEST);
      expect(ids.length, kind).toBeGreaterThanOrEqual(3);
      for (const id of ids) {
        const track = MUSIC_MANIFEST.files[id];
        if (track?.loopStart == null) throw new Error(`${id} does not loop`);
        expect(track.stems?.map(({ name }) => name), id).toEqual(names[kind]);
        const lengths = (track.stems ?? []).map(({ loopEnd }) => loopEnd - (track.loopStart ?? 0));
        const bar = (60 / track.bpm) * track.beatsPerBar;
        for (const length of lengths) expect(Math.abs(length / bar - Math.round(length / bar)), id).toBeLessThan(1e-3);
        // A shop runs up to 75 seconds, and no fight of 25 hears the tune come round.
        expect(Math.max(...lengths), id).toBeGreaterThan(kind === "tavern" ? 75 : 25);
      }
    }
    for (const id of ["bg-won", "bg-lost", "bg-out", "bg-first"]) expect(MUSIC_MANIFEST.files[id]?.handoff, id).toBeGreaterThan(0);
  });

  it("R631 names its source and license for every track", () => {
    const text = readFileSync(LICENSES, "utf8");
    for (const [id] of entries) expect(text, id).toContain(`\`${id}\``);
    expect(text).toContain("FluidR3");
    expect(text).toContain("MIT");
  });
});

describe("R631 the cards that play music", () => {
  it("R631 names only real cards", () => {
    for (const id of Object.keys(MUSIC_CARDS)) expect(CATALOG[id], id).toBeDefined();
  });

  it("R822000 plays no theme: no card names one, and no Mythic or Legendary theme is left to render, ship or license", () => {
    const raw = JSON.parse(readFileSync(join(here, "music-cards.json"), "utf8")) as { cards: Record<string, Record<string, unknown>> };
    for (const [id, entry] of Object.entries(raw.cards)) expect(Object.keys(entry), id).not.toContain("theme");
    expect(entries.map(([id]) => id).filter((id) => /^(mythic|legendary)-/.test(id))).toEqual([]);
    expect(readdirSync(MUSIC_DIR).filter((f) => /^(mythic|legendary)-/.test(f))).toEqual([]);
    expect(readFileSync(LICENSES, "utf8")).not.toMatch(/`(mythic|legendary)-/);
    expect(() => parseMusicCards({ version: 1, cards: { "core-097": { theme: "menu", intro: "intro-core-097" } } }, MUSIC_MANIFEST)).toThrow(/theme/);
  });

  it("R631 has at least one card that switches its caster's station, and one for every station", () => {
    const switched = new Set(Object.values(MUSIC_CARDS).map((e) => e.station).filter((s) => s !== undefined));
    expect([...switched].sort()).toEqual([...MUSIC_STATIONS].sort());
  });

  it("R1352 gives every Legendary and Mythic of the shipped sets, tokens printed so included, an intro of its own", () => {
    const cards = introCards(SHIPPED_SETS);
    expect(cards.filter((id) => CATALOG[id]?.token !== true).length).toBeGreaterThan(0);
    expect(cards.filter((id) => CATALOG[id]?.token === true).length).toBeGreaterThan(0);
    for (const id of cards) expect(MUSIC_CARDS[id]?.intro, id).toBeDefined();
    const intros = cards.map((id) => MUSIC_CARDS[id]?.intro);
    expect(new Set(intros).size, "no two cards share an intro").toBe(cards.length);
  });

  it("R4596000 gives every Legendary and Mythic of the single-player Infinite Assault set an intro of its own, before it ships", () => {
    const cards = introCards(["Infinite Assault"]);
    expect(cards).toHaveLength(46);
    for (const id of cards) expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
    for (const id of cards) expect(MUSIC_MANIFEST.files[`intro-${id}`], id).toBeDefined();
  });

  it("R5222001 gives every Legendary and Mythic of the Felinors vs Humans set, tokens printed so included, an intro of its own as it ships", () => {
    const cards = introCards(["Felinors vs Humans"]);
    expect(cards).toHaveLength(63);
    for (const id of cards) expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
    for (const id of cards) expect(MUSIC_MANIFEST.files[`intro-${id}`], id).toBeDefined();
  });

  it("R1352 R5677000 gives every Legendary and Mythic of the Stinkyscape++ set an intro of its own as it ships (#5689)", () => {
    const cards = introCards(["Stinkyscape++"]);
    expect(cards).toHaveLength(11);
    for (const id of cards) expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
    for (const id of cards) expect(MUSIC_MANIFEST.files[`intro-${id}`], id).toBeDefined();
  });

  it("R1352 R8015000 gives the Vainglorious #97 to #159 Legendaries, Mythics and tokens printed so an intro each (#8015)", () => {
    const ids = ["097", "097-1", "097-2", "098", "101", "102", "106", "109", "120", "133", "158", "159"].map((n) => `vainglorious-${n}`);
    const cards = new Set(introCards(["Vainglorious"]));
    for (const id of ids) {
      expect(cards.has(id), id).toBe(true);
      expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
      expect(MUSIC_MANIFEST.files[`intro-${id}`], id).toBeDefined();
    }
  });

  it("R1352 R9663172 gives every Legendary and Mythic of the Vainglorious+ set, tokens printed so included, an intro of its own as it ships (#9663)", () => {
    const cards = introCards(["Vainglorious+"]);
    expect(cards).toHaveLength(14);
    for (const id of cards) expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
    for (const id of cards) expect(MUSIC_MANIFEST.files[`intro-${id}`], id).toBeDefined();
  });

  it("R9997000 gives the tokens it rates Legendary or Mythic an intro each, and the Terminus Starships a Mythic's", () => {
    const starships = Object.keys(CATALOG).filter((id) => id.includes("-t-terminus-starship-"));
    expect(starships).toHaveLength(20);
    const rated = ["core-095-1", "classic-t-glitch", "stinkyscape-t-drone-core-xxx", "vaingloriousplus-t-false-vacuum", "infiniteassault-216-1", "infiniteassault-235-1", ...starships];
    for (const id of rated) expect(MUSIC_CARDS[id]?.intro, id).toBe(`intro-${id}`);
    for (const id of starships) expect(MUSIC_MANIFEST.files[`intro-${id}`]?.duration, id).toBeGreaterThan(MUSIC_INTRO_LEGENDARY_MAX_S);
  });

  it("R1352 gives an intro to no card that is not printed Legendary or Mythic", () => {
    const allowed = new Set(introCards(CATALOG_SETS));
    for (const [id, entry] of Object.entries(MUSIC_CARDS)) if (entry.intro !== undefined) expect(allowed.has(id), id).toBe(true);
  });

  it("R1352 renders each intro as a sting whose music runs MUSIC_INTRO_MIN_S at least, and whose file runs MUSIC_INTRO_MAX_S at most", () => {
    const intros = Object.values(MUSIC_CARDS).flatMap((e) => (e.intro === undefined ? [] : [e.intro]));
    expect(intros.length).toBeGreaterThan(0);
    for (const id of intros) {
      const track = MUSIC_MANIFEST.files[id];
      expect(track?.loop, id).toBe(false);
      expect(track?.handoff, id).toBe(track?.intro);
      expect(track?.handoff ?? 0, id).toBeGreaterThanOrEqual(MUSIC_INTRO_MIN_S - 1e-6);
      expect(track?.duration ?? Infinity, id).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-6);
    }
  });

  it("R2722000 runs every Legendary's intro MUSIC_INTRO_LEGENDARY_MAX_S at most and every Mythic's longer than every Legendary's, each its own", () => {
    const seconds: Record<"Legendary" | "Mythic", number[]> = { Legendary: [], Mythic: [] };
    const hashes: string[] = [];
    for (const [id, entry] of Object.entries(MUSIC_CARDS)) {
      const card = CATALOG[id];
      // R9249053: a Battlegrounds rewrite plays its original's intro.
      if (entry.intro === undefined || card?.lookOf !== undefined) continue;
      const rarity = card?.token === true ? card.printedRarity : card?.rarity;
      const track = MUSIC_MANIFEST.files[entry.intro];
      expect(rarity === "Legendary" || rarity === "Mythic", id).toBe(true);
      if (track === undefined || (rarity !== "Legendary" && rarity !== "Mythic")) continue;
      seconds[rarity].push(track.duration);
      hashes.push(track.hash);
    }
    expect(seconds.Legendary.length).toBeGreaterThan(0);
    expect(seconds.Mythic.length).toBeGreaterThan(0);
    for (const s of seconds.Legendary) expect(s).toBeLessThanOrEqual(MUSIC_INTRO_LEGENDARY_MAX_S + 1e-6);
    expect(Math.min(...seconds.Mythic)).toBeGreaterThan(Math.max(...seconds.Legendary));
    for (const s of seconds.Mythic) expect(s).toBeLessThanOrEqual(MUSIC_INTRO_MAX_S + 1e-6);
    expect(new Set(hashes).size, "no two intros render the same score").toBe(hashes.length);
  });

  it("R1352 refuses an intro that names a looping track or none", () => {
    expect(() => parseMusicCards({ version: 1, cards: { "core-097": { intro: "menu" } } }, MUSIC_MANIFEST)).toThrow(/intro/);
    expect(() => parseMusicCards({ version: 1, cards: { "core-097": { intro: "nope" } } }, MUSIC_MANIFEST)).toThrow(/intro/);
    expect(parseMusicCards({ version: 1, cards: { "core-097": { intro: "intro-core-097" } } }, MUSIC_MANIFEST)).toEqual({ "core-097": { intro: "intro-core-097" } });
  });

  it("R631 refuses a table that names a station that does not exist, or an entry with nothing to play", () => {
    expect(() => parseMusicCards({ version: 1, cards: { "core-004": { station: "polka" } } }, MUSIC_MANIFEST)).toThrow(/station/);
    expect(() => parseMusicCards({ version: 1, cards: { "core-004": {} } }, MUSIC_MANIFEST)).toThrow(/a station or an intro/);
  });

  it("R631 refuses a manifest whose loop does not sit inside its file", () => {
    const loop = { hash: "x", bytes: 1, bpm: 120, beatsPerBar: 4, loop: true, intro: 0, duration: 10, loopStart: 2, loopEnd: 12, handoff: null };
    expect(() => parseMusicManifest({ version: 1, files: { bad: loop } })).toThrow(/loopStart < loopEnd/);
    expect(() => parseMusicManifest({ version: 1, files: { bad: { ...loop, loop: false, handoff: null } } })).toThrow(/handoff/);
  });
});

describe("R631 gen-music.mjs --check", () => {
  it(
    "R631 exits 0 on the committed tree",
    () => {
      const { status, out } = check();
      expect(status, out).toBe(0);
      expect(out).toMatch(/^gen-music: ok, \d+ files, \d+ bytes/m);
    },
    CHECK_TIMEOUT_MS,
  );

  it(
    "R631 exits 1 naming the track whose score changed since its render",
    () => {
      const root = mkdtempSync(join(tmpdir(), "jackioh-gen-music-check-"));
      scratch.push(root);
      mkdirSync(join(root, "src/audio"), { recursive: true });
      mkdirSync(join(root, "public/audio/music"), { recursive: true });
      const manifest = JSON.parse(readFileSync(join(here, "music-manifest.json"), "utf8")) as { files: Record<string, { hash: string; bytes: number }> };
      // Files of the right size stand in for the real ones: `--check` reads sizes, not audio.
      for (const [id, entry] of Object.entries(manifest.files)) {
        const fd = openSync(join(root, "public/audio/music", `${id}.m4a`), "w");
        ftruncateSync(fd, entry.bytes);
        closeSync(fd);
      }
      const victory = manifest.files.victory;
      if (victory === undefined) throw new Error("no victory track");
      victory.hash = "0000000000000000";
      writeFileSync(join(root, "src/audio/music-manifest.json"), JSON.stringify(manifest));
      copyFileSync(join(here, "music-cards.json"), join(root, "src/audio/music-cards.json"));
      const { status, out } = check(root);
      expect(status, out).toBe(1);
      expect(out.trim().split("\n")).toEqual(["victory: score changed since its render"]);
    },
    CHECK_TIMEOUT_MS,
  );
});
