#!/usr/bin/env node
// Renders every voice line in src/audio/card-audio.json5 to public/audio/voice/<key>.m4a and records
// each file in src/audio/voice-manifest.json (https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md, "gen-voice.mjs"; SPEC §10.11,
// R501, R655).
//
// The file is JSON5 and only ever read. Its lines' words are crates/cards/card-text.yaml's (#2498),
// read from src/audio/voice-text.json beside it, which crates/tools/tests/export_card_text.rs writes
// from the YAML. A voice line is a card hook's assignment that names a voice from the voices bank
// (with its text); its key is `<defId>-<hook>`. R5188000: any hook may give a pool of lines in place of
// its one text, keyed `<defId>-<hook>` for the first (the key a single line has) and `<defId>-<hook>2`,
// `<defId>-<hook>3` and on for the rest; a trigger's list is keyed `<defId>-trigger1` on (R1088). An
// assignment that is only an effect, or a list of effects, renders nothing. Which hooks a card may carry is voiceData.ts's to check (CARD_HOOKS); this script holds
// every catalog card to SPEC §10.11's lines: a Unit's play and death, anything else's cast.
// A card of a set that has not shipped (R1420) is held to its lines too, but renders no file until its
// set ships: no player meets it before then, and its files are owed with the patch that ships it. A held
// set that a mode of its own plays (VOICED_HELD_SETS) renders its files as a shipped one does (R9967002).
//
//   node apps/web/scripts/gen-voice.mjs [--check] [--force] [--only <defId>] [--masters <dir>] [--bartenders] [--takes <dir>] [--root <webDir>] [--catalog <file>]
//   pnpm --filter @jackioh/web gen:voice
//
// FOUR BACKENDS (R501, R5526000, R10344001). Each voice names the synthesizer its lines render with:
//   - "kokoro", every shipped voice's since R5526000: Kokoro-82M (Apache-2.0; assets/voice/SOURCES.md),
//     spoken by kokoro-speak.py in a Python that has kokoro-requirements.txt (JACKIOH_KOKORO_PYTHON, or
//     python3 or python on the PATH), on any OS. A voice is a blend of at least two of Kokoro's English
//     voice packs by whole weights summing to 100 (never one alone, never af_sky), an accent (the US or
//     UK phonemizer), a speed, semitones and a filter chain. JOBS Python processes each load the model
//     once and speak their share; each WAV is trimmed, pitched, filtered, sped up to FIT_SECONDS if it
//     runs past it, leveled to KOKORO_LOUDNESS_LUFS (its peak at most KOKORO_PEAK_DB) and encoded to
//     the format below. A sound word misaki would spell out ("Bzzt") is spoken as kokoro-spoken.json5's
//     phonemes, and the line's hash covers its text as spoken. `--masters <dir>` also writes each
//     Kokoro line it renders, leveled, as a 16-bit 24 kHz WAV in <dir> (`--force` to write them all).
//   - "say" (the default when a voice names none): macOS `say`, encoded by `afconvert`. Core's
//     lines were rendered this way until R5526000.
//   - "sapi": Windows SAPI (`System.Speech`) driven through `powershell.exe`, natively or from WSL,
//     where the WAVs go through a Windows-visible temp dir; then trimmed, pitch-shifted, colored by
//     the voice's own ffmpeg filter chain, peak-normalized and encoded by `ffmpeg` to the same mono
//     AAC at 22050 Hz and about 32 kbps. One PowerShell process renders a whole batch, because each
//     start costs about a second.
//   - "recorded", the Battlegrounds bartender's alone (R10344001): the line was spoken elsewhere, by a text-to-speech
//     voice this repository does not hold, and `--takes <dir>` names the folder with its take, `<key>.flac` or
//     `<key>.wav`. A take is trimmed, leveled and encoded as a Kokoro line is. The voice's `voice` names that voice,
//     and its `take` is raised to have every line's take read again.
// Generate renders the keys whose backend this machine has. A key that needs rendering by a backend
// this machine lacks is reported as a problem naming that backend, and its file is left alone.
//
// It is idempotent by input, never by output bytes (legacy `say` voices such as Fred are not
// byte-deterministic from run to run): a key is rendered again only when its voiceHash (the voice's
// backend fields and the text) differs from the manifest's, or its file is missing or has the wrong
// size. `--force` renders every key again and `--only <defId>` limits rendering to one card. Orphan
// files and manifest entries are always removed, each entry records its file's length in whole ms
// from the file's MP4 header, and the manifest is rewritten only when its content changes, so a second
// run with no input change writes nothing.
//
// `--check` runs on any OS and touches nothing. It is what CI runs (B37): one line per problem, each
// starting with the key it concerns, and exit 1; or `gen-voice: ok, <n> files, <bytes> bytes` and exit 0.
// It also holds each entry's `ms` to its file's header and each line within MAX_SECONDS.
// `--catalog <file>` checks the lines against another catalog.json than crates/cards/catalog.json.
// `--bartenders` does all of this for the Battlegrounds bartender's lines instead (R9954003): their voice, words and
// manifest are in src/battlegrounds/bartender/, their files in public/audio/bartender/, under a cap of their own.
//
// Exit codes: 0 ok, 1 a problem was found, 2 bad arguments or no synthesizer at all on this machine.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";

import { layout, VOICE_MANIFEST_DEPTH } from "./json-layout.mjs";

/** Bump when the encoding flags below change, so every file renders again. */
const HASH_VERSION = 1;
const HASH_CHARS = 16;
const FORMAT = "m4af aac@22050 mono 32000";
const AFCONVERT_FLAGS = ["-f", "m4af", "-d", "aac@22050", "-c", "1", "-b", "32000"];
/** The same format from ffmpeg: mono AAC-LC at 22050 Hz and 32 kbps in an M4A (`ipod`) container. */
const SAMPLE_RATE = 22050;
const FFMPEG_ENCODE = [
  "-ac", "1", "-ar", String(SAMPLE_RATE), "-c:a", "aac", "-b:a", "32k",
  "-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact", "-f", "ipod",
];
/** Silence below this level is trimmed from both ends of a SAPI or Kokoro render. */
const TRIM_THRESHOLD_DB = -50;
/** A SAPI render's loudest sample after normalizing, in dBFS (Core's `say` files peak near -5). */
const PEAK_TARGET_DB = -4;
/** A Kokoro line's integrated loudness after leveling, in LUFS: where the say and SAPI lines played, their gains applied. */
const KOKORO_LOUDNESS_LUFS = -20;
/** A Kokoro line's loudest sample after leveling, in dBFS: a line whose peak would pass it is leveled lower. */
const KOKORO_PEAK_DB = -2;
/** ebur128's integrated loudness of a clip too short to gate: such a line is leveled by its peak alone. */
const UNGATED_LUFS = -70;
/** Kokoro-82M's own output rate, at which its lines are shaped and their WAV masters written. */
const KOKORO_RATE = 24000;
/** A Kokoro line longer than this once shaped is sped up to it, so its file stays within MAX_SECONDS with AAC's priming. */
const FIT_SECONDS = 3.85;
/** The most a line is sped up to fit; one that would need more fails, naming its length. */
const FIT_MAX_TEMPO = 1.35;
/** VOICE_BUDGET_BYTES in src/audio/constants.ts: the whole set, counted in whole disk blocks (R501, R1448, R1884000, R3596000, R5188001, R5222002). */
const BUDGET_BYTES = 37 * 1024 * 1024;
/** R9954003: the Battlegrounds bartender's lines, which `--bartenders` renders and checks in place of the cards'. */
const BARTENDERS_BUDGET_BYTES = 6 * 1024 * 1024;
const BLOCK_BYTES = 4096;
/** The mode every rendered file is written with. */
const FILE_MODE = 0o644;
/** VOICE_FILE_MAX_MS in src/audio/constants.ts, measured by `afinfo` or `ffprobe` (voice-assets.test.ts reads the MP4 header). */
const MAX_SECONDS = 4.0;
/** Concurrent render jobs; the machine is shared, so two are plenty. */
const JOBS = 2;
/** Lines one PowerShell process renders before the next starts. */
const SAPI_BATCH = 60;
/** SPEC §10.11: the lines every card of a kind has. */
const LINES_BY_KIND = { unit: ["play", "attack", "death"], spell: ["cast"], trap: ["cast"] };
/** R9967002: the held sets whose cards are met outside the card game: they never ship, and they speak. */
const VOICED_HELD_SETS = ["Battlegrounds", "Jlore Jlards"];
const KIND_OF_TYPE = { Unit: "unit", Spell: "spell", "Field Spell": "spell", Trap: "trap", "Field Trap": "trap" };
// R644's hero-portrait emotes (issue §3): the `emotes` section of card-audio.json5, one entry per
// portrait id, each with the five voice lines below. Files are keyed `emote-<portrait>-<line>`.
const EMOTE_PORTRAITS = [
  ...["vanilla", "gary", "timmy", "dfender", "felinors", "shredder"],
  ...["silas", "zoomerbin", "drakebreeder", "jazakus", "jlease", "pancake"],
  ...["zephrys", "freshjack", "yates", "wagtoggle", "ky", "yile"],
];
const EMOTE_LINES = ["greetings", "wellPlayed", "oops", "thanks", "threaten"];
const EMOTE_PREFIX = "emote-";
const BACKENDS = ["say", "sapi", "kokoro", "recorded"];
/** What a take may be, the first there is. */
const TAKE_FILES = [".flac", ".wav"];
/** What each backend needs, as a key that needs rendering by one this machine lacks reports it. */
const NEEDS = {
  say: "macOS say",
  sapi: "Windows SAPI and ffmpeg",
  kokoro: "Python with kokoro-requirements.txt and ffmpeg",
  recorded: "its take (--takes <dir>) and ffmpeg",
};
/** SAPI voice ranges: SSML prosody rate in percent, the ffmpeg pitch shift in semitones. */
const SAPI_RATE_RANGE = [-50, 100];
const SAPI_SEMITONE_RANGE = [-12, 12];
/** Kokoro's speed, a multiplier of its own pace; its pitch shift has SAPI's range. */
const KOKORO_SPEED_RANGE = [0.5, 2];
/** One of Kokoro-82M's English voice packs (`af_heart`: American, female; `bm_george`: British, male). */
const KOKORO_PACK = /^[ab][fm]_[a-z]+$/;
/** A Kokoro voice is a blend: at least this many packs, by whole weights that sum to KOKORO_BLEND_TOTAL, so no line is one pack's voice. */
const KOKORO_MIN_PACKS = 2;
const KOKORO_BLEND_TOTAL = 100;
/** Packs no voice may use. */
const KOKORO_EXCLUDED_PACKS = ["af_sky"];
/** A Kokoro voice's accent, the phonemizer kokoro-speak.py reads its lines with. */
const KOKORO_ACCENTS = { us: "a", uk: "b" };
/** The weights every Kokoro line is rendered with, by their Hugging Face commit (kokoro-speak.py's REVISION); part of each line's hash. */
const KOKORO_MODEL = "hexgrad/Kokoro-82M@f3ff3571791e39611d31c381e3a41a3af07b4987";
/** The Python that runs kokoro-speak.py: this variable's, or the first of these on the PATH that has the packages. */
const KOKORO_PYTHON_ENV = "JACKIOH_KOKORO_PYTHON";
const KOKORO_PYTHONS = ["python3", "python"];
/** What a voice's ffmpeg filter chain may contain: filter names, numbers, `=`, `:`, `,`, `.`, `|` and `-`. */
const FILTER_CHARSET = /^[a-z0-9_=:,.|-]*$/;
const USAGE =
  "usage: node scripts/gen-voice.mjs [--check] [--force] [--only <defId>] [--masters <dir>] [--bartenders] [--takes <dir>] [--root <webDir>] [--catalog <file>]";

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));
/** Found from the script, not from `--root`, so a temp copy of the web dir is still checked against it. */
const CATALOG = path.resolve(SCRIPT_DIR, "../../../crates/cards/catalog.json");
// R1420, R3114000: the engine's SHIPPED_SETS, generated into this script's own tree from the set table.
const ENGINE_CONFIG = path.resolve(SCRIPT_DIR, "../src/wire/engineConfig.ts");
const KOKORO_SCRIPT = path.join(SCRIPT_DIR, "kokoro-speak.py");
/** The sound words a Kokoro line speaks as phonemes; found from the script, as the catalog is. */
const KOKORO_SPOKEN = path.join(SCRIPT_DIR, "kokoro-spoken.json5");
/** A spoken form's word, and its phonemes: nothing misaki's `[word](/phonemes/)` would read as markup. */
const SPOKEN_WORD = /^[a-z]+$/;
const SPOKEN_PHONEMES = /^[^\s/[\]()]+$/u;
const POWERSHELL_WSL = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";

function usage(message) {
  console.error(`gen-voice: ${message}`);
  console.error(USAGE);
  process.exit(2);
}

function parseArgs(argv) {
  const opts = { check: false, force: false, bartenders: false, only: null, masters: null, takes: null, root: path.resolve(SCRIPT_DIR, ".."), catalog: CATALOG };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--check") opts.check = true;
    else if (arg === "--force") opts.force = true;
    else if (arg === "--bartenders") opts.bartenders = true;
    else if (arg === "--only" || arg === "--masters" || arg === "--takes" || arg === "--root" || arg === "--catalog") {
      const value = argv[++i];
      if (value === undefined || value.startsWith("--")) usage(`${arg} needs a value`);
      if (arg === "--only") opts.only = value;
      else if (arg === "--masters") opts.masters = path.resolve(value);
      else if (arg === "--takes") opts.takes = path.resolve(value);
      else if (arg === "--root") opts.root = path.resolve(value);
      else opts.catalog = path.resolve(value);
    } else usage(`unknown argument ${arg}`);
  }
  if (opts.check && opts.masters !== null) usage("--masters renders, so it cannot go with --check");
  if (opts.check && opts.takes !== null) usage("--takes renders, so it cannot go with --check");
  return opts;
}

function sha(input) {
  return createHash("sha1").update(JSON.stringify(input)).digest("hex").slice(0, HASH_CHARS);
}

/** `say`: sha1(JSON.stringify({ v, say, rate, pbas, pmod, text })) in exactly that key order, first 16 hex chars. */
function voiceHash({ say, rate, pbas, pmod, text }) {
  return sha({ v: HASH_VERSION, say, rate, pbas, pmod, text });
}

/** `sapi` (R501): sha1(JSON.stringify({ v, backend, voice, rate, semitones, filter, text })), first 16 hex chars. */
function sapiHash({ voice, rate, semitones, filter, text }) {
  return sha({ v: HASH_VERSION, backend: "sapi", voice, rate, semitones, filter, text });
}

/** `kokoro`: sha1(JSON.stringify({ v, backend, model, blend, accent, speed, semitones, filter, text })), first 16 hex chars. */
function kokoroHash({ blend, accent, speed, semitones, filter, text }) {
  return sha({ v: HASH_VERSION, backend: "kokoro", model: KOKORO_MODEL, blend, accent, speed, semitones, filter, text });
}

/** `recorded` (R10344001): sha1(JSON.stringify({ v, backend, voice, take, text })), first 16 hex chars. */
function recordedHash({ voice, take, text }) {
  return sha({ v: HASH_VERSION, backend: "recorded", voice, take, text });
}

/** A Kokoro line's text as it is spoken: each word kokoro-spoken.json5 lists, in any case, as misaki's `[word](/phonemes/)`. */
function spokenText(text, spokenForms) {
  return text.replace(/[A-Za-z]+/g, (word) => {
    const lower = word.toLowerCase();
    return Object.hasOwn(spokenForms, lower) ? `[${word}](/${spokenForms[lower]}/)` : word;
  });
}

/** kokoro-spoken.json5, each entry checked; {} and a problem when it cannot be read. */
function loadSpoken(problems) {
  let spoken;
  try {
    spoken = JSON5.parse(fs.readFileSync(KOKORO_SPOKEN, "utf8"));
  } catch (err) {
    problems.push(`kokoro-spoken.json5: ${err.message}`);
    return {};
  }
  if (!isObject(spoken)) {
    problems.push("kokoro-spoken.json5: not an object");
    return {};
  }
  for (const [word, phonemes] of Object.entries(spoken)) {
    if (!SPOKEN_WORD.test(word)) problems.push(`kokoro-spoken.json5: ${JSON.stringify(word)} is not a lowercase word`);
    if (typeof phonemes !== "string" || !SPOKEN_PHONEMES.test(phonemes)) {
      problems.push(`kokoro-spoken.json5: ${word}'s phonemes ${JSON.stringify(phonemes)}`);
    }
  }
  return spoken;
}

/**
 * What a line renders from (its backend's fields and its text) and its hash; a `say` voice's emote may
 * override rate, pbas and pmod (R644). A Kokoro line's text is as spoken, its sound words' forms applied.
 */
function lineWant(voice, text, spokenForms, override = {}) {
  const backend = backendOf(voice);
  if (backend === "say") {
    const values = {
      say: voice.say,
      rate: override.rate ?? voice.rate,
      pbas: override.pbas ?? voice.pbas,
      pmod: override.pmod ?? voice.pmod,
      text,
    };
    return { backend, ...values, hash: voiceHash(values) };
  }
  if (backend === "sapi") {
    const values = { voice: voice.voice, rate: voice.rate, semitones: voice.semitones, filter: voice.filter, text };
    return { backend, ...values, hash: sapiHash(values) };
  }
  if (backend === "recorded") {
    const values = { voice: voice.voice, take: voice.take, text };
    // Shaped as a Kokoro line is, with nothing done to the voice.
    return { backend, ...values, semitones: 0, filter: "", hash: recordedHash(values) };
  }
  const values = {
    blend: voice.blend,
    accent: voice.accent,
    speed: voice.speed,
    semitones: voice.semitones,
    filter: voice.filter,
    text: spokenText(text, spokenForms),
  };
  return { backend, ...values, hash: kokoroHash(values) };
}

function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

function readText(file) {
  try {
    return fs.readFileSync(file, "utf8");
  } catch {
    return null;
  }
}

function fileSize(file) {
  try {
    const stat = fs.statSync(file);
    return stat.isFile() ? stat.size : null;
  } catch {
    return null;
  }
}

function onDisk(bytes) {
  return Math.ceil(bytes / BLOCK_BYTES) * BLOCK_BYTES;
}

function backendOf(voice) {
  return voice?.backend ?? "say";
}

function inRange(value, [min, max]) {
  return typeof value === "number" && Number.isFinite(value) && value >= min && value <= max;
}

/** A Kokoro voice's blend's problems: at least KOKORO_MIN_PACKS packs, none excluded, whole weights summing to KOKORO_BLEND_TOTAL. */
function blendProblems(name, blend) {
  if (!isObject(blend)) return [`voice ${name}: blend ${JSON.stringify(blend)} is not an object of packs and weights`];
  const problems = [];
  const packs = Object.entries(blend);
  if (packs.length < KOKORO_MIN_PACKS) problems.push(`voice ${name}: a blend of ${packs.length} pack(s), fewer than ${KOKORO_MIN_PACKS}`);
  for (const [pack, weight] of packs) {
    if (!KOKORO_PACK.test(pack)) problems.push(`voice ${name}: ${JSON.stringify(pack)} is not a Kokoro English pack`);
    else if (KOKORO_EXCLUDED_PACKS.includes(pack)) problems.push(`voice ${name}: ${pack} is excluded`);
    if (!Number.isInteger(weight) || weight < 1) problems.push(`voice ${name}: ${pack}'s weight ${JSON.stringify(weight)} is not a whole number from 1`);
  }
  const total = packs.reduce((sum, [, weight]) => sum + (Number.isInteger(weight) ? weight : 0), 0);
  if (total !== KOKORO_BLEND_TOTAL) problems.push(`voice ${name}: blend weights sum to ${total}, not ${KOKORO_BLEND_TOTAL}`);
  return problems;
}

/** A voice's problems, or [] when it can render. */
function voiceProblems(name, voice) {
  const backend = backendOf(voice);
  if (!BACKENDS.includes(backend)) return [`voice ${name}: unknown backend ${JSON.stringify(backend)}`];
  if (backend === "say") {
    return typeof voice.say === "string" && voice.say !== "" ? [] : [`voice ${name}: no say voice`];
  }
  const problems = [];
  if (backend === "recorded") {
    if (typeof voice.voice !== "string" || voice.voice === "") problems.push(`voice ${name}: no recorded voice`);
    if (!Number.isInteger(voice.take) || voice.take < 1) problems.push(`voice ${name}: take ${JSON.stringify(voice.take)} is not a whole number from 1`);
    return problems;
  }
  if (backend === "kokoro") {
    problems.push(...blendProblems(name, voice.blend));
    if (!Object.hasOwn(KOKORO_ACCENTS, voice.accent)) problems.push(`voice ${name}: accent ${JSON.stringify(voice.accent)}`);
    if (!inRange(voice.speed, KOKORO_SPEED_RANGE)) problems.push(`voice ${name}: Kokoro speed ${JSON.stringify(voice.speed)}`);
  } else {
    if (typeof voice.voice !== "string" || voice.voice === "") problems.push(`voice ${name}: no SAPI voice`);
    if (!inRange(voice.rate, SAPI_RATE_RANGE)) problems.push(`voice ${name}: SAPI rate ${JSON.stringify(voice.rate)}`);
  }
  if (!inRange(voice.semitones, SAPI_SEMITONE_RANGE)) {
    problems.push(`voice ${name}: semitones ${JSON.stringify(voice.semitones)}`);
  }
  if (typeof voice.filter !== "string" || !FILTER_CHARSET.test(voice.filter)) {
    problems.push(`voice ${name}: filter ${JSON.stringify(voice.filter)}`);
  }
  return problems;
}

function isObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Every key the file expects (each hook assignment that names a voice), with its backend, values and hash. */
function expectedKeys(table, problems, spokenForms) {
  const expected = new Map();
  const voices = isObject(table.voices) ? table.voices : {};
  const badVoices = new Set();
  for (const [name, voice] of Object.entries(voices)) {
    const found = voiceProblems(name, voice);
    if (found.length > 0) badVoices.add(name);
    problems.push(...found);
  }
  for (const [defId, entry] of Object.entries(isObject(table.cards) ? table.cards : {})) {
    if (!isObject(entry)) {
      problems.push(`${defId}: not an object`);
      continue;
    }
    for (const [hook, assignment] of Object.entries(entry)) {
      const key = `${defId}-${hook}`;
      if (!isObject(assignment)) {
        problems.push(`${key}: not an object`);
        continue;
      }
      if (assignment.voice === undefined) continue;
      const voice = voices[assignment.voice];
      if (!isObject(voice)) {
        problems.push(`${key}: unknown voice ${JSON.stringify(assignment.voice)}`);
        continue;
      }
      if (badVoices.has(assignment.voice)) {
        problems.push(`${key}: voice ${assignment.voice} cannot render`);
        continue;
      }
      // R1088: a trigger lists its lines: one expected `${defId}-trigger${n}` key per line. R5188000: any
      // other hook's pool keeps the bare key for its first line, then `${defId}-${hook}${n}` from 2.
      const pool = (lineOf) => (Array.isArray(assignment.lines) ? assignment.lines : []).map((text, i) => {
        const line = lineOf(i);
        return { key: `${defId}-${line}`, line, text };
      });
      const spoken =
        hook === "trigger"
          ? pool((i) => `trigger${i + 1}`)
          : Array.isArray(assignment.lines)
            ? pool((i) => (i === 0 ? hook : `${hook}${i + 1}`))
            : [{ key, line: hook, text: assignment.text }];
      for (const { key: lineKey, line: lineName, text } of spoken) {
        if (typeof text !== "string" || text.trim() === "") {
          problems.push(`${lineKey}: no text for its voice`);
          continue;
        }
        expected.set(lineKey, { defId, line: lineName, ...lineWant(voice, text, spokenForms) });
      }
    }
  }
  // R644: one expected `emote-<portrait>-<line>` key per line, resolved through the same voice
  // machinery as a card's lines; the caller names the defId the file is written under.
  const expectEmote = (defId, entry, line) => {
    expected.set(`${defId}-${line}`, { defId, line, ...lineWant(voices[entry.persona], entry[line], spokenForms, entry) });
  };
  // The emotes section: its own shape — a voice and the five issue-§3 lines, no hooks.
  for (const [portrait, entry] of Object.entries(isObject(table.emotes) ? table.emotes : {})) {
    const defId = `${EMOTE_PREFIX}${portrait}`;
    if (!EMOTE_PORTRAITS.includes(portrait)) {
      problems.push(`${defId}: not a portrait id`);
      continue;
    }
    const voice = voices[entry?.persona];
    if (!voice) {
      problems.push(`${defId}: unknown voice ${JSON.stringify(entry?.persona)}`);
      continue;
    }
    if (badVoices.has(entry.persona)) {
      problems.push(`${defId}: voice ${entry.persona} cannot render`);
      continue;
    }
    for (const line of EMOTE_LINES) {
      const text = entry[line];
      if (typeof text !== "string" || text.trim() === "") {
        problems.push(`${defId}-${line}: no ${line} line`);
        continue;
      }
      expectEmote(defId, entry, line);
    }
  }
  for (const portrait of EMOTE_PORTRAITS) {
    if (!Object.hasOwn(isObject(table.emotes) ? table.emotes : {}, portrait)) {
      problems.push(`${EMOTE_PREFIX}${portrait}: missing from card-audio.json5 emotes`);
    }
  }
  return expected;
}

/** Every catalog card has an entry and SPEC §10.11's lines; every entry is a catalog card. */
function catalogProblems(catalog, table, expected) {
  const problems = [];
  const cards = isObject(table.cards) ? table.cards : {};
  const ids = new Set();
  for (const [id, card] of Object.entries(catalog)) {
    // R9249053: a Battlegrounds rewrite speaks its original's recordings.
    if (card.lookOf !== undefined) continue;
    ids.add(id);
    if (!Object.hasOwn(cards, id)) {
      problems.push(`${id}: missing from card-audio.json5`);
      continue;
    }
    const lines = LINES_BY_KIND[KIND_OF_TYPE[card.type]];
    if (!lines) {
      problems.push(`${id}: unknown catalog type ${JSON.stringify(card.type)}`);
      continue;
    }
    for (const line of lines) {
      const key = `${id}-${line}`;
      if (!expected.has(key) && !problems.some((problem) => problem.startsWith(`${key}:`))) {
        problems.push(`${key}: no ${line} line`);
      }
    }
  }
  for (const id of Object.keys(cards)) if (!ids.has(id)) problems.push(`${id}: not in the catalog`);
  return problems;
}

/** R1420: the sets that ship, as `src/wire/engineConfig.ts` lists them (generated, R3114000). */
function shippedSets() {
  const text = fs.readFileSync(ENGINE_CONFIG, "utf8");
  const match = /export const SHIPPED_SETS: readonly \[SetName, \.\.\.SetName\[\]\] = (\[[^\]]*\]);/.exec(text);
  if (!match) throw new Error(`${ENGINE_CONFIG}: no SHIPPED_SETS`);
  return new Set(JSON.parse(match[1]));
}

/**
 * R1420: a card of a set that has not shipped renders no file yet. Its lines are written and
 * checked like any card's, and their files are owed when its set ships, since no player meets the
 * card before then. An entry that names no set (a test's fixture) counts as shipped. R9967002: a held
 * set that a mode plays is voiced.
 */
function dropUnshipped(catalog, expected) {
  const voiced = new Set([...shippedSets(), ...VOICED_HELD_SETS]);
  for (const [key, want] of [...expected]) {
    const set = isObject(catalog) && isObject(catalog[want.defId]) ? catalog[want.defId].set : undefined;
    if (typeof set === "string" && !voiced.has(set)) expected.delete(key);
  }
}

/**
 * #2498: the table with each voiced hook's text (a trigger's lines, a pool's, R5188000) and each portrait's five lines
 * filled in from voice-text.json, where the table has none of its own. voiceData.ts's
 * `withVoiceText` is the client's join, which also refuses a line the table writes itself.
 */
function withVoiceText(table, voiceText) {
  const lines = isObject(voiceText?.cards) ? voiceText.cards : {};
  for (const [defId, entry] of Object.entries(isObject(table.cards) ? table.cards : {})) {
    const own = isObject(lines[defId]) ? lines[defId] : {};
    for (const [hook, assignment] of Object.entries(isObject(entry) ? entry : {})) {
      if (!isObject(assignment) || assignment.voice === undefined || !Object.hasOwn(own, hook)) continue;
      // R5188000: a pool, written as a list, fills `lines`, as a trigger's always does (R1088).
      if (hook === "trigger" || Array.isArray(own[hook])) assignment.lines ??= own[hook];
      else assignment.text ??= own[hook];
    }
  }
  const spoken = isObject(voiceText?.emotes) ? voiceText.emotes : {};
  for (const [portrait, entry] of Object.entries(isObject(table.emotes) ? table.emotes : {})) {
    if (!isObject(entry) || !isObject(spoken[portrait])) continue;
    for (const line of EMOTE_LINES) entry[line] ??= spoken[portrait][line];
  }
  return table;
}

function load(root, catalogPath) {
  const files = {
    table: path.join(root, "src/audio/card-audio.json5"),
    voiceText: path.join(root, "src/audio/voice-text.json"),
    manifest: path.join(root, "src/audio/voice-manifest.json"),
    voiceDir: path.join(root, "public/audio/voice"),
  };
  const dataProblems = [];
  let table = {};
  try {
    table = JSON5.parse(fs.readFileSync(files.table, "utf8"));
    if (!isObject(table)) {
      dataProblems.push("card-audio.json5: not an object");
      table = {};
    }
  } catch (err) {
    dataProblems.push(`card-audio.json5: ${err.message}`);
  }
  try {
    table = withVoiceText(table, readJson(files.voiceText));
  } catch (err) {
    dataProblems.push(`voice-text.json: ${err.message}`);
  }
  const expected = expectedKeys(table, dataProblems, loadSpoken(dataProblems));

  try {
    const catalog = readJson(catalogPath);
    dataProblems.push(...catalogProblems(catalog, table, expected));
    dropUnshipped(catalog, expected);
  } catch (err) {
    dataProblems.push(`catalog: ${err.message}`);
  }

  return { files, expected, dataProblems, budget: BUDGET_BYTES, ...loadManifest(files.manifest) };
}

function loadManifest(file) {
  const manifestProblems = [];
  let manifest = { version: 1, format: FORMAT, files: {} };
  const manifestText = readText(file);
  if (manifestText === null) manifestProblems.push(`${path.basename(file)}: missing`);
  else {
    try {
      manifest = JSON.parse(manifestText);
      if (manifest.version !== 1) manifestProblems.push(`${path.basename(file)}: version ${JSON.stringify(manifest.version)}, expected 1`);
      if (manifest.format !== FORMAT) manifestProblems.push(`${path.basename(file)}: format ${JSON.stringify(manifest.format)}, expected "${FORMAT}"`);
      if (!manifest.files || typeof manifest.files !== "object") manifest.files = {};
    } catch (err) {
      manifestProblems.push(`${path.basename(file)}: ${err.message}`);
      manifest = { version: 1, format: FORMAT, files: {} };
    }
  }
  return { manifest, manifestText, manifestProblems };
}

/** Every line of every bartender, keyed `<bartender>-bar-<moment><n>`, or `<bartender>-bar-<card>` for a card's own. */
function loadBartenders(root) {
  const home = path.join(root, "src/battlegrounds/bartender");
  const files = { manifest: path.join(home, "recordings.json"), voiceDir: path.join(root, "public/audio/bartender") };
  const dataProblems = [];
  const spokenForms = loadSpoken(dataProblems);
  const expected = new Map();
  try {
    for (const [who, voice] of Object.entries(readJson(path.join(home, "voices.json")))) {
      const found = voiceProblems(who, voice);
      dataProblems.push(...found);
      if (found.length > 0) continue;
      const { cards, ...moments } = readJson(path.join(home, "lines", `${who}.json`));
      const said = Object.entries(moments).flatMap(([moment, lines]) => lines.map((line, i) => [`${moment}${i + 1}`, line]));
      for (const [line, [text]] of [...said, ...Object.entries(cards)]) {
        expected.set(`${who}-bar-${line}`, { defId: who, line: `bar-${line}`, ...lineWant(voice, text, spokenForms) });
      }
    }
  } catch (err) {
    dataProblems.push(`bartenders: ${err.message}`);
  }
  return { files, expected, dataProblems, budget: BARTENDERS_BUDGET_BYTES, ...loadManifest(files.manifest) };
}

function dirEntries(dir) {
  try {
    return fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return [];
  }
}

/** Anything in the voice dir that is not an expected `<key>.m4a`, named by its key where it has one. */
function orphans(dir, expected) {
  const out = [];
  for (const entry of dirEntries(dir)) {
    const key = entry.name.endsWith(".m4a") ? entry.name.slice(0, -".m4a".length) : null;
    if (key !== null && expected.has(key) && entry.isFile()) continue;
    out.push({ name: entry.name, label: key ?? entry.name, isFile: entry.isFile() || entry.isSymbolicLink() });
  }
  return out;
}

function totals(dir, expected) {
  let bytes = 0;
  let blocks = 0;
  let count = 0;
  for (const key of expected.keys()) {
    const size = fileSize(path.join(dir, `${key}.m4a`));
    if (size === null) continue;
    count++;
    bytes += size;
    blocks += onDisk(size);
  }
  return { bytes, blocks, count };
}

function budgetProblem(blocks, budget) {
  return blocks > budget ? `budget: ${blocks} bytes on disk (4 KiB blocks) is over ${budget}` : null;
}

function report(problems) {
  for (const problem of problems) console.log(problem);
  console.error(`gen-voice: ${problems.length} problem${problems.length === 1 ? "" : "s"}`);
}

function check(ctx) {
  const { expected, manifest, files } = ctx;
  const problems = [...ctx.dataProblems, ...ctx.manifestProblems];
  const entries = manifest.files;
  for (const [key, want] of expected) {
    const record = entries[key];
    const size = fileSize(path.join(files.voiceDir, `${key}.m4a`));
    if (!record) problems.push(`${key}: missing from the manifest`);
    else if (record.hash !== want.hash) problems.push(`${key}: stale hash`);
    if (size === null) {
      problems.push(`${key}: missing file`);
      continue;
    }
    if (record && record.bytes !== size) problems.push(`${key}: file is ${size} bytes, the manifest says ${record.bytes}`);
    const ms = movieMs(path.join(files.voiceDir, `${key}.m4a`));
    if (ms === null) problems.push(`${key}: no MP4 duration`);
    else {
      if (record && record.ms !== ms) problems.push(`${key}: file is ${ms} ms, the manifest says ${JSON.stringify(record.ms)}`);
      if (ms > MAX_SECONDS * 1000) problems.push(`${key}: ${(ms / 1000).toFixed(2)} s is longer than ${MAX_SECONDS.toFixed(1)} s`);
    }
  }
  for (const key of Object.keys(entries)) if (!expected.has(key)) problems.push(`${key}: orphan manifest entry`);
  for (const orphan of orphans(files.voiceDir, expected)) problems.push(`${orphan.label}: orphan file`);
  const sum = totals(files.voiceDir, expected);
  const over = budgetProblem(sum.blocks, ctx.budget);
  if (over) problems.push(over);

  if (problems.length > 0) {
    report(problems);
    return 1;
  }
  console.log(`gen-voice: ok, ${sum.count} files, ${sum.bytes} bytes`);
  return 0;
}

function hasTool(name) {
  return spawnSync("which", [name], { stdio: "ignore" }).status === 0;
}

function run(cmd, args) {
  return new Promise((resolve) => {
    const child = spawn(cmd, args, { stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => (stdout += chunk));
    child.stderr.on("data", (chunk) => (stderr += chunk));
    child.on("error", (err) => resolve({ code: -1, stdout, stderr: err.message }));
    child.on("close", (code) => resolve({ code, stdout, stderr: stderr.trim() }));
  });
}

async function pool(items, jobs, work) {
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      const item = items[next++];
      await work(item);
    }
  };
  await Promise.all(Array.from({ length: Math.min(jobs, items.length) }, worker));
}

/* ------------------------------------------------------------------------------ the say backend --- */

function sayAvailable() {
  return process.platform === "darwin" && hasTool("say") && hasTool("afconvert") && hasTool("afinfo");
}

async function renderSay(key, want, tmp, voiceDir) {
  const aiff = path.join(tmp, `${key}.aiff`);
  const m4a = path.join(tmp, `${key}.m4a`);
  const spoken = `[[rate ${want.rate}]] [[pbas ${want.pbas}]] [[pmod ${want.pmod}]] ${want.text}`;
  const said = await run("say", ["-v", want.say, "-o", aiff, spoken]);
  if (said.code !== 0 || fileSize(aiff) === null) return `say failed (${said.code}) ${said.stderr}`.trim();
  const converted = await run("afconvert", [...AFCONVERT_FLAGS, aiff, m4a]);
  if (converted.code !== 0 || fileSize(m4a) === null) return `afconvert failed (${converted.code}) ${converted.stderr}`.trim();
  fs.copyFileSync(m4a, path.join(voiceDir, `${key}.m4a`));
  return null;
}

/* ----------------------------------------------------------------------------- the SAPI backend --- */

/** `powershell.exe` natively on Windows, or Windows' own from WSL; null when neither is there. */
function powershell() {
  if (process.platform === "win32") return hasTool("powershell.exe") ? { exe: "powershell.exe", wsl: false } : null;
  if (process.platform === "linux" && fileSize(POWERSHELL_WSL) !== null && hasTool("wslpath")) {
    return { exe: POWERSHELL_WSL, wsl: true };
  }
  return null;
}

function sapiAvailable() {
  return powershell() !== null && hasTool("ffmpeg") && hasTool("ffprobe");
}

/** A path as Windows spells it (from WSL through `wslpath -w`). */
function winPath(shell, file) {
  if (!shell.wsl) return file;
  const out = spawnSync("wslpath", ["-w", file], { encoding: "utf8" });
  if (out.status !== 0) throw new Error(`wslpath -w ${file} failed`);
  return out.stdout.trim();
}

/** A scratch dir both sides can read: Windows' temp dir, seen from WSL through `wslpath -u`. */
async function sapiScratch(shell) {
  if (!shell.wsl) return fs.mkdtempSync(path.join(os.tmpdir(), "gen-voice-sapi-"));
  const temp = await run(shell.exe, ["-NoProfile", "-NonInteractive", "-Command", "[System.IO.Path]::GetTempPath()"]);
  if (temp.code !== 0) throw new Error(`powershell could not name its temp dir: ${temp.stderr}`);
  const linux = spawnSync("wslpath", ["-u", temp.stdout.trim()], { encoding: "utf8" });
  if (linux.status !== 0) throw new Error("wslpath -u failed on the Windows temp dir");
  return fs.mkdtempSync(path.join(linux.stdout.trim(), "jackioh-gen-voice-"));
}

const SAPI_SCRIPT = `param([string]$Jobs, [string]$OutDir)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Speech
$items = Get-Content -Raw -LiteralPath $Jobs | ConvertFrom-Json
$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
foreach ($item in $items) {
  try {
    $synth.SelectVoice($item.voice)
    $synth.SetOutputToWaveFile((Join-Path $OutDir ($item.key + '.wav')))
    $synth.SpeakSsml($item.ssml)
    $synth.SetOutputToNull()
    Write-Output ('ok ' + $item.key)
  } catch {
    $synth.SetOutputToNull()
    Write-Output ('fail ' + $item.key + ' ' + $_.Exception.Message)
  }
}
$synth.Dispose()
`;

function xmlEscape(text) {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/'/g, "&apos;").replace(/"/g, "&quot;");
}

function ssmlFor(want) {
  const rate = `${want.rate >= 0 ? "+" : ""}${want.rate}%`;
  return (
    '<speak version="1.0" xmlns="http://www.w3.org/2001/10/synthesis" xml:lang="en-US">' +
    `<prosody rate="${rate}">${xmlEscape(want.text)}</prosody></speak>`
  );
}

/** Speak a batch to WAVs in `dir`; returns key → failure text for the ones that failed. */
async function speakBatch(shell, dir, batch) {
  const jobs = path.join(dir, `jobs-${batch[0][0]}.json`);
  const script = path.join(dir, "speak.ps1");
  if (fileSize(script) === null) fs.writeFileSync(script, SAPI_SCRIPT);
  fs.writeFileSync(jobs, JSON.stringify(batch.map(([key, want]) => ({ key, voice: want.voice, ssml: ssmlFor(want) }))));
  const out = await run(shell.exe, [
    "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
    "-File", winPath(shell, script), "-Jobs", winPath(shell, jobs), "-OutDir", winPath(shell, dir),
  ]);
  const failures = new Map();
  const done = new Set();
  for (const line of out.stdout.split(/\r?\n/)) {
    const ok = /^ok (\S+)$/.exec(line);
    if (ok) done.add(ok[1]);
    const failed = /^fail (\S+) (.*)$/.exec(line);
    if (failed) failures.set(failed[1], `SAPI failed: ${failed[2]}`);
  }
  for (const [key] of batch) {
    if (!done.has(key) && !failures.has(key)) failures.set(key, `SAPI failed (${out.code}) ${out.stderr}`.trim());
  }
  return failures;
}

/** asetrate + aresample + atempo: a pitch shift that keeps the tempo, at the rate the audio is shaped at. */
function pitchChain(semitones, rate = SAMPLE_RATE) {
  if (semitones === 0) return [];
  const factor = 2 ** (semitones / 12);
  return [`asetrate=${Math.round(rate * factor)}`, `aresample=${rate}`, `atempo=${(1 / factor).toFixed(6)}`];
}

function trimChain() {
  const trim = `silenceremove=start_periods=1:start_threshold=${TRIM_THRESHOLD_DB}dB`;
  return [trim, "areverse", trim, "areverse"];
}

async function peakDb(file) {
  const out = await run("ffmpeg", ["-hide_banner", "-nostats", "-i", file, "-af", "volumedetect", "-f", "null", "-"]);
  const match = /max_volume:\s*(-?[\d.]+) dB/.exec(out.stderr);
  return match ? Number(match[1]) : null;
}

/** WAV → trimmed, pitched, filtered, normalized M4A in the voice dir. */
async function encodeSapi(key, want, wav, dir, voiceDir) {
  const shaped = path.join(dir, `${key}.shaped.wav`);
  const m4a = path.join(dir, `${key}.m4a`);
  const chain = [`aresample=${SAMPLE_RATE}`, ...trimChain(), ...pitchChain(want.semitones)];
  if (want.filter !== "") chain.push(want.filter);
  const shapedRun = await run("ffmpeg", [
    "-hide_banner", "-loglevel", "error", "-y", "-i", wav, "-af", chain.join(","), "-ac", "1", "-ar", String(SAMPLE_RATE), shaped,
  ]);
  if (shapedRun.code !== 0 || fileSize(shaped) === null) return `ffmpeg shaping failed (${shapedRun.code}) ${shapedRun.stderr}`.trim();
  const peak = await peakDb(shaped);
  if (peak === null) return "ffmpeg could not measure the peak";
  const gain = (PEAK_TARGET_DB - peak).toFixed(2);
  const encoded = await run("ffmpeg", [
    "-hide_banner", "-loglevel", "error", "-y", "-i", shaped, "-af", `volume=${gain}dB`, ...FFMPEG_ENCODE, m4a,
  ]);
  if (encoded.code !== 0 || fileSize(m4a) === null) return `ffmpeg encoding failed (${encoded.code}) ${encoded.stderr}`.trim();
  const out = path.join(voiceDir, `${key}.m4a`);
  fs.copyFileSync(m4a, out);
  // A file made on a Windows drive reads as executable from WSL; a voice file is plain data.
  fs.chmodSync(out, FILE_MODE);
  return null;
}

async function renderSapiAll(todo, voiceDir, onDone) {
  const shell = powershell();
  const dir = await sapiScratch(shell);
  try {
    const batches = [];
    for (let i = 0; i < todo.length; i += SAPI_BATCH) batches.push(todo.slice(i, i + SAPI_BATCH));
    await pool(batches, JOBS, async (batch) => {
      const failures = await speakBatch(shell, dir, batch);
      await pool(batch, 1, async ([key, want]) => {
        const spoken = failures.get(key);
        if (spoken) return onDone(key, want, spoken);
        const failure = await encodeSapi(key, want, path.join(dir, `${key}.wav`), dir, voiceDir);
        return onDone(key, want, failure);
      });
    });
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

/* ---------------------------------------------------------------------------- the Kokoro backend --- */

/** The first Python that has kokoro-speak.py's packages ($JACKIOH_KOKORO_PYTHON alone when it is set); null when none does. */
function kokoroPython() {
  const probe = "import importlib.util as u, sys; sys.exit(0 if all(u.find_spec(m) for m in ('kokoro', 'soundfile')) else 1)";
  const fromEnv = process.env[KOKORO_PYTHON_ENV];
  for (const python of fromEnv ? [fromEnv] : KOKORO_PYTHONS) {
    if (spawnSync(python, ["-c", probe], { stdio: "ignore" }).status === 0) return python;
  }
  return null;
}

function kokoroAvailable() {
  return hasTool("ffmpeg") && kokoroPython() !== null;
}

/** A WAV file's length in seconds, from its fmt and data chunks; null when it is not one. */
function wavSeconds(file) {
  const buf = fs.readFileSync(file);
  if (buf.length < 12 || buf.toString("latin1", 0, 4) !== "RIFF" || buf.toString("latin1", 8, 12) !== "WAVE") return null;
  let bytesPerSecond = null;
  for (let at = 12; at + 8 <= buf.length; ) {
    const id = buf.toString("latin1", at, at + 4);
    const size = buf.readUInt32LE(at + 4);
    if (id === "fmt ") bytesPerSecond = buf.readUInt32LE(at + 16);
    if (id === "data") return bytesPerSecond ? Math.min(size, buf.length - at - 8) / bytesPerSecond : null;
    at += 8 + size + (size % 2);
  }
  return null;
}

/** ffmpeg's integrated loudness (LUFS) and sample peak (dBFS) of a file; null when it cannot read them. */
async function loudness(file) {
  const out = await run("ffmpeg", ["-hide_banner", "-nostats", "-i", file, "-af", "ebur128=peak=sample", "-f", "null", "-"]);
  const integrated = [...out.stderr.matchAll(/I:\s+(-?[\d.]+) LUFS/g)].at(-1);
  const peak = [...out.stderr.matchAll(/Peak:\s+(-?[\d.]+|-inf) dBFS/g)].at(-1);
  if (!integrated || !peak || peak[1] === "-inf") return null;
  return { lufs: Number(integrated[1]), peak: Number(peak[1]) };
}

/** The gain that levels a line to KOKORO_LOUDNESS_LUFS without its peak passing KOKORO_PEAK_DB. */
function levelGain({ lufs, peak }) {
  const byPeak = KOKORO_PEAK_DB - peak;
  return lufs <= UNGATED_LUFS ? byPeak : Math.min(KOKORO_LOUDNESS_LUFS - lufs, byPeak);
}

/**
 * Kokoro's WAV → trimmed, pitched, filtered (and, if it runs long, sped up to FIT_SECONDS), leveled
 * M4A in the voice dir, and with `--masters` the same line as a 16-bit 24 kHz WAV there.
 */
async function encodeKokoro(key, want, wav, dir, voiceDir, masters) {
  const shaped = path.join(dir, `${key}.shaped.wav`);
  const m4a = path.join(dir, `${key}.m4a`);
  const chain = [...trimChain(), ...pitchChain(want.semitones, KOKORO_RATE)];
  if (want.filter !== "") chain.push(want.filter);
  const shape = (extra) =>
    run("ffmpeg", [
      "-hide_banner", "-loglevel", "error", "-y", "-i", wav, "-af", [...chain, ...extra].join(","),
      "-ac", "1", "-ar", String(KOKORO_RATE), "-c:a", "pcm_f32le", shaped,
    ]);
  let shapedRun = await shape([]);
  if (shapedRun.code !== 0 || fileSize(shaped) === null) return `ffmpeg shaping failed (${shapedRun.code}) ${shapedRun.stderr}`.trim();
  const seconds = wavSeconds(shaped);
  if (seconds === null) return "ffmpeg wrote no readable WAV";
  if (seconds > FIT_SECONDS) {
    const tempo = seconds / FIT_SECONDS;
    if (tempo > FIT_MAX_TEMPO) return `${seconds.toFixed(2)} s once shaped, too long to fit ${FIT_SECONDS} s`;
    shapedRun = await shape([`atempo=${tempo.toFixed(6)}`]);
    if (shapedRun.code !== 0) return `ffmpeg fitting failed (${shapedRun.code}) ${shapedRun.stderr}`.trim();
    console.log(`gen-voice: fit ${key} from ${seconds.toFixed(2)} s to ${FIT_SECONDS} s`);
  }
  const level = await loudness(shaped);
  if (level === null) return "ffmpeg could not measure the loudness";
  const volume = `volume=${levelGain(level).toFixed(2)}dB`;
  const encoded = await run("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", "-i", shaped, "-af", volume, ...FFMPEG_ENCODE, m4a]);
  if (encoded.code !== 0 || fileSize(m4a) === null) return `ffmpeg encoding failed (${encoded.code}) ${encoded.stderr}`.trim();
  if (masters !== null) {
    const master = await run("ffmpeg", [
      "-hide_banner", "-loglevel", "error", "-y", "-i", shaped, "-af", volume,
      "-ac", "1", "-ar", String(KOKORO_RATE), "-c:a", "pcm_s16le", "-map_metadata", "-1", "-fflags", "+bitexact",
      "-flags:a", "+bitexact", path.join(masters, `${key}.wav`),
    ]);
    if (master.code !== 0) return `ffmpeg master failed (${master.code}) ${master.stderr}`.trim();
  }
  const out = path.join(voiceDir, `${key}.m4a`);
  fs.copyFileSync(m4a, out);
  fs.chmodSync(out, FILE_MODE);
  return null;
}

/**
 * Renders the Kokoro keys: JOBS Python processes, each speaking its share in one run (loading the
 * model costs about 15 s), while this process shapes and encodes each line as its WAV lands.
 */
async function renderKokoroAll(todo, voiceDir, masters, onDone) {
  const python = kokoroPython();
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "gen-voice-kokoro-"));
  if (masters !== null) fs.mkdirSync(masters, { recursive: true });
  const workers = Math.min(JOBS, todo.length);
  const threads = Math.max(1, Math.floor(os.availableParallelism() / workers));
  try {
    const shards = Array.from({ length: workers }, (_, i) => todo.filter((_, at) => at % workers === i));
    await Promise.all(
      shards.map(async (shard, i) => {
        const jobs = path.join(dir, `jobs-${i}.json`);
        const job = ([key, want]) => ({
          key,
          blend: Object.entries(want.blend),
          lang: KOKORO_ACCENTS[want.accent],
          speed: want.speed,
          text: want.text,
        });
        fs.writeFileSync(jobs, JSON.stringify(shard.map(job)));
        const wants = new Map(shard);
        const reported = new Set();
        let shaping = Promise.resolve();
        const child = spawn(python, ["-X", "utf8", KOKORO_SCRIPT, "--jobs", jobs, "--out", dir, "--threads", String(threads)], {
          stdio: ["ignore", "pipe", "pipe"],
        });
        let stderr = "";
        child.stderr.on("data", (chunk) => (stderr = (stderr + chunk).slice(-2000)));
        let pending = "";
        const onLine = (line) => {
          const ok = /^ok (\S+)$/.exec(line);
          const failed = /^fail (\S+) (.*)$/.exec(line);
          const key = ok?.[1] ?? failed?.[1];
          if (key === undefined || !wants.has(key)) return;
          reported.add(key);
          const want = wants.get(key);
          shaping = shaping.then(async () =>
            onDone(key, want, failed ? `Kokoro failed: ${failed[2]}` : await encodeKokoro(key, want, path.join(dir, `${key}.wav`), dir, voiceDir, masters)),
          );
        };
        child.stdout.setEncoding("utf8");
        child.stdout.on("data", (chunk) => {
          const lines = (pending + chunk).split(/\r?\n/);
          pending = lines.pop();
          lines.forEach(onLine);
        });
        const code = await new Promise((resolve) => {
          child.on("error", (err) => resolve(`${err.message}`));
          child.on("close", resolve);
        });
        if (pending !== "") onLine(pending);
        await shaping;
        for (const [key, want] of shard) {
          if (!reported.has(key)) onDone(key, want, `Kokoro exited (${code}) before this line: ${stderr.trim().split(/\r?\n/).at(-1) ?? ""}`.trim());
        }
      }),
    );
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

/* -------------------------------------------------------------------------- the recorded backend --- */

/** A line's take in `dir`; null when there is none. */
function takeOf(dir, key) {
  return TAKE_FILES.map((ending) => path.join(dir, `${key}${ending}`)).find((file) => fileSize(file) !== null) ?? null;
}

async function encodeTakes(todo, takes, voiceDir, masters, onDone) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "gen-voice-takes-"));
  if (masters !== null) fs.mkdirSync(masters, { recursive: true });
  try {
    await pool(todo, JOBS, async ([key, want]) => onDone(key, want, await encodeKokoro(key, want, takeOf(takes, key), dir, voiceDir, masters)));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

/* ----------------------------------------------------------------------------------- durations --- */

/** An MP4 box's body and end within buf[from, to), found by its type at that level; null when absent. */
function findBox(buf, type, from, to) {
  for (let at = from; at + 8 <= to; ) {
    let size = buf.readUInt32BE(at);
    let header = 8;
    if (size === 1 && at + 16 <= to) {
      size = Number(buf.readBigUInt64BE(at + 8));
      header = 16;
    } else if (size === 0) size = to - at;
    if (size < header || at + size > to) return null;
    if (buf.toString("latin1", at + 4, at + 8) === type) return { body: at + header, end: at + size };
    at += size;
  }
  return null;
}

/** A voice file's length in whole milliseconds, moov/mvhd's duration over its timescale, as voice-assets.test.ts reads it; null when it has none. */
function movieMs(file) {
  let buf;
  try {
    buf = fs.readFileSync(file);
  } catch {
    return null;
  }
  const moov = findBox(buf, "moov", 0, buf.length);
  const mvhd = moov && findBox(buf, "mvhd", moov.body, moov.end);
  if (!mvhd) return null;
  const v1 = buf[mvhd.body] === 1;
  const timescale = buf.readUInt32BE(mvhd.body + (v1 ? 20 : 12));
  const duration = v1 ? Number(buf.readBigUInt64BE(mvhd.body + 24)) : buf.readUInt32BE(mvhd.body + 16);
  return timescale > 0 ? Math.round((duration / timescale) * 1000) : null;
}

function sortedObject(record) {
  const out = {};
  for (const key of Object.keys(record).sort()) out[key] = record[key];
  return out;
}

async function generate(ctx, opts) {
  const available = { say: sayAvailable(), sapi: sapiAvailable(), kokoro: kokoroAvailable(), recorded: opts.takes !== null && hasTool("ffmpeg") };
  if (!Object.values(available).some(Boolean)) {
    console.error(
      "gen-voice: needs Python with kokoro-requirements.txt and ffmpeg, macOS say and afconvert, or Windows SAPI (powershell.exe) and ffmpeg",
    );
    return 2;
  }
  const { expected, manifest, files } = ctx;
  // Never render or delete anything from a card table that doesn't hold together.
  if (ctx.dataProblems.length > 0) {
    report(ctx.dataProblems);
    return 1;
  }
  if (opts.only !== null && ![...expected.values()].some((want) => want.defId === opts.only)) {
    usage(`--only ${opts.only}: no card with a voice line by that id in card-audio.json5`);
  }
  fs.mkdirSync(files.voiceDir, { recursive: true });

  // Manifest entries for keys that are no longer expected are orphans and are dropped here.
  const entries = {};
  for (const key of expected.keys()) if (manifest.files[key]) entries[key] = manifest.files[key];

  const todo = { say: [], sapi: [], kokoro: [], recorded: [] };
  const problems = [];
  let kept = 0;
  for (const [key, want] of expected) {
    if (opts.only !== null && want.defId !== opts.only) continue;
    const record = entries[key];
    const size = fileSize(path.join(files.voiceDir, `${key}.m4a`));
    if (!opts.force && record && record.hash === want.hash && size !== null && size === record.bytes) {
      kept++;
      continue;
    }
    if (!available[want.backend] || (want.backend === "recorded" && takeOf(opts.takes, key) === null)) {
      // Stale, but this machine can't render it: leave its file and entry alone and say what it needs.
      problems.push(`${key}: needs ${NEEDS[want.backend]} to render`);
      continue;
    }
    todo[want.backend].push([key, want]);
  }
  if (opts.masters !== null && todo.kokoro.length === 0) {
    console.log("gen-voice: --masters writes the Kokoro lines this run renders, and it renders none (--force renders every one)");
  }

  let rendered = 0;
  const finish = (key, failure) => {
    if (failure) {
      delete entries[key];
      fs.rmSync(path.join(files.voiceDir, `${key}.m4a`), { force: true });
      problems.push(`${key}: ${failure}`);
      return;
    }
    entries[key] = { hash: expected.get(key).hash, bytes: fileSize(path.join(files.voiceDir, `${key}.m4a`)) };
    rendered++;
    console.log(`gen-voice: rendered ${key}`);
  };

  if (todo.say.length > 0) {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "gen-voice-"));
    try {
      await pool(todo.say, JOBS, async ([key, want]) => finish(key, await renderSay(key, want, tmp, files.voiceDir)));
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  }
  if (todo.sapi.length > 0) {
    await renderSapiAll(todo.sapi, files.voiceDir, (key, _want, failure) => finish(key, failure));
  }
  if (todo.kokoro.length > 0) {
    await renderKokoroAll(todo.kokoro, files.voiceDir, opts.masters, (key, _want, failure) => finish(key, failure));
  }

  if (todo.recorded.length > 0) {
    await encodeTakes(todo.recorded, opts.takes, files.voiceDir, opts.masters, (key, _want, failure) => finish(key, failure));
  }

  for (const orphan of orphans(files.voiceDir, expected)) {
    if (orphan.isFile) {
      fs.rmSync(path.join(files.voiceDir, orphan.name), { force: true });
      console.log(`gen-voice: removed orphan ${orphan.name}`);
    } else problems.push(`${orphan.label}: unexpected directory ${orphan.name} in the voice dir`);
  }

  // Each line's length, from its file's MP4 header, is in its entry, and no line runs past MAX_SECONDS.
  for (const [key, entry] of Object.entries(entries)) {
    const file = path.join(files.voiceDir, `${key}.m4a`);
    if (fileSize(file) === null) continue; // a stale key this machine could not render, already reported
    const ms = movieMs(file);
    if (ms === null) problems.push(`${key}: no duration could be read`);
    else {
      entries[key] = { hash: entry.hash, bytes: entry.bytes, ms };
      if (ms > MAX_SECONDS * 1000) problems.push(`${key}: ${(ms / 1000).toFixed(2)} s is longer than ${MAX_SECONDS.toFixed(1)} s`);
    }
  }

  const next = { version: 1, format: FORMAT, files: sortedObject(entries) };
  // R5289000: a line's entry a line, as `cargo jackioh format-json --check` holds the manifest.
  const nextText = layout(JSON.stringify(next), VOICE_MANIFEST_DEPTH);
  if (nextText !== ctx.manifestText) {
    fs.mkdirSync(path.dirname(files.manifest), { recursive: true });
    fs.writeFileSync(files.manifest, nextText);
    console.log(`gen-voice: wrote ${path.relative(process.cwd(), files.manifest) || files.manifest}`);
  }

  const du = spawnSync("du", ["-sk", files.voiceDir], { encoding: "utf8" });
  if (du.status === 0) console.log(`gen-voice: du -sk ${du.stdout.trim()}`);

  const sum = totals(files.voiceDir, expected);
  const over = budgetProblem(sum.blocks, ctx.budget);
  if (over) problems.push(over);

  console.log(`gen-voice: rendered ${rendered}, kept ${kept}, ${sum.count} files, ${sum.bytes} bytes`);
  if (problems.length > 0) {
    report(problems.sort());
    return 1;
  }
  return 0;
}

const opts = parseArgs(process.argv.slice(2));
const ctx = opts.bartenders ? loadBartenders(opts.root) : load(opts.root, opts.catalog);
process.exitCode = opts.check ? check(ctx) : await generate(ctx, opts);
