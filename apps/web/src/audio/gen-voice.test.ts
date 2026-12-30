// docs/polish/2-sound.md: `gen-voice.mjs` (B45; B37 is `--check`) exits 2 without a synthesizer, is
// hash-idempotent, removes orphans, rerenders edits. R501: SAPI lines as M4A; R5526000: Kokoro lines with
// WAV masters, `--check` requiring a 2+ pack blend. Runs use a temp `--root`; CI covers no-synth and the
// blend checks. R10344001: a recorded voice's lines, from takes. Words are edited in the copy's voice-text.json (#2498).

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import JSON5 from "json5";
import { afterAll, beforeAll, describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const WEB = resolve(here, "../..");
const GEN_VOICE = join(WEB, "scripts/gen-voice.mjs");
const REL_AUDIO = join("src", "audio", "card-audio.json5");
const REL_VOICE_TEXT = join("src", "audio", "voice-text.json");
const REL_MANIFEST = join("src", "audio", "voice-manifest.json");
const REL_VOICE_DIR = join("public", "audio", "voice");
const RUN_TIMEOUT_MS = 120_000;

type Manifest = { version: 1; format: string; files: Record<string, { hash: string; bytes: number; ms?: number }> };
type KokoroVoice = { blend: Record<string, number>; accent: string; speed: number; semitones: number; filter: string };
type Assignment = { voice?: string; text?: string; effect?: string };
type Audio = { voices: Record<string, unknown>; effects: Record<string, unknown>; cards: Record<string, Record<string, Assignment>> };
type VoiceText = { cards: Record<string, Record<string, unknown>> };

function hasTool(name: string): boolean {
  return spawnSync("which", [name], { stdio: "ignore" }).status === 0;
}

const ON_MAC = process.platform === "darwin" && ["say", "afconvert", "afinfo"].every(hasTool);
const POWERSHELL_WSL = "/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe";
/** gen-voice.mjs's own test for its SAPI backend: Windows' PowerShell from WSL, and ffmpeg. */
const ON_SAPI =
  !ON_MAC &&
  process.platform === "linux" &&
  existsSync(POWERSHELL_WSL) &&
  ["wslpath", "ffmpeg", "ffprobe"].every(hasTool);
/** R5526000: the Kokoro backend: a Python with kokoro-speak.py's packages, and ffmpeg. */
function kokoroPython(): string | null {
  const probe = "import importlib.util as u, sys; sys.exit(0 if all(u.find_spec(m) for m in ('kokoro', 'soundfile')) else 1)";
  const fromEnv = process.env.JACKIOH_KOKORO_PYTHON;
  for (const python of fromEnv ? [fromEnv] : ["python3", "python"]) {
    if (spawnSync(python, ["-c", probe], { stdio: "ignore" }).status === 0) return python;
  }
  return null;
}
const ON_KOKORO = ["ffmpeg", "ffprobe"].every(hasTool) && kokoroPython() !== null;
const CATALOG_PATH = resolve(WEB, "../../crates/cards/catalog.json");
/** VOICE_FILE_MAX_MS in constants.ts, in seconds. */
const MAX_SECONDS = 4;
/** R5526000: gen-voice.mjs's KOKORO_MODEL, and the rate its WAV masters are written at. */
const KOKORO_MODEL = "hexgrad/Kokoro-82M@f3ff3571791e39611d31c381e3a41a3af07b4987";
const KOKORO_RATE = 24000;

/** R5526000: a Kokoro line's hash over its voice's fields, the weights' commit and its spoken text. */
function kokoroHash(voice: KokoroVoice, text: string): string {
  const { blend, accent, speed, semitones, filter } = voice;
  return createHash("sha1")
    .update(JSON.stringify({ v: 1, backend: "kokoro", model: KOKORO_MODEL, blend, accent, speed, semitones, filter, text }))
    .digest("hex")
    .slice(0, 16);
}

/** An ISO BMFF box of `type` in [start, end): its body and end, or null. */
function findBox(buf: Buffer, type: string, start: number, end: number): { body: number; end: number } | null {
  for (let at = start; at + 8 <= end; ) {
    const size = buf.readUInt32BE(at);
    if (size < 8) return null;
    if (buf.toString("latin1", at + 4, at + 8) === type) return { body: at + 8, end: at + size };
    at += size;
  }
  return null;
}

/** An M4A's length in whole ms, moov/mvhd's duration over its timescale, as gen-voice.mjs records it. */
function movieMs(file: string): number | null {
  const buf = readFileSync(file);
  const moov = findBox(buf, "moov", 0, buf.length);
  const mvhd = moov && findBox(buf, "mvhd", moov.body, moov.end);
  if (!mvhd) return null;
  const v1 = buf[mvhd.body] === 1;
  const timescale = buf.readUInt32BE(mvhd.body + (v1 ? 20 : 12));
  const duration = v1 ? Number(buf.readBigUInt64BE(mvhd.body + 24)) : buf.readUInt32BE(mvhd.body + 16);
  return timescale > 0 ? Math.round((duration / timescale) * 1000) : null;
}

function run(
  root: string,
  env: NodeJS.ProcessEnv = process.env,
  extra: readonly string[] = [],
): { status: number | null; output: string } {
  const result = spawnSync(process.execPath, [GEN_VOICE, "--root", root, ...extra], {
    encoding: "utf8",
    env,
    timeout: RUN_TIMEOUT_MS,
  });
  return { status: result.status, output: `${result.stdout}\n${result.stderr}` };
}

/** R501: a SAPI voice's hash, recomputed from the formula rather than imported. */
function sapiHash(values: { voice: string; rate: number; semitones: number; filter: string; text: string }): string {
  const { voice, rate, semitones, filter, text } = values;
  return createHash("sha1")
    .update(JSON.stringify({ v: 1, backend: "sapi", voice, rate, semitones, filter, text }))
    .digest("hex")
    .slice(0, 16);
}

let scratch = "";
let copies = 0;

/** A fresh copy of everything `--root` reads and writes. */
function copyTree(): string {
  copies += 1;
  const root = join(scratch, `tree-${String(copies)}`);
  mkdirSync(join(root, "src", "audio"), { recursive: true });
  cpSync(join(WEB, REL_AUDIO), join(root, REL_AUDIO));
  cpSync(join(WEB, REL_VOICE_TEXT), join(root, REL_VOICE_TEXT));
  cpSync(join(WEB, REL_MANIFEST), join(root, REL_MANIFEST));
  cpSync(join(WEB, REL_VOICE_DIR), join(root, REL_VOICE_DIR), { recursive: true });
  return root;
}

function readAudio(root: string): Audio {
  return JSON5.parse<Audio>(readFileSync(join(root, REL_AUDIO), "utf8"));
}

function writeAudio(root: string, audio: Audio): void {
  writeFileSync(join(root, REL_AUDIO), `${JSON.stringify(audio, null, 2)}\n`);
}

/** Gives a copy's core-004 a new play line, in its voice-text.json. */
function editPlayLine(root: string, line: string): void {
  const path = join(root, REL_VOICE_TEXT);
  const voiceText = JSON.parse(readFileSync(path, "utf8")) as VoiceText;
  const lines = voiceText.cards["core-004"];
  if (typeof lines?.play !== "string") throw new Error("core-004's play line should be in voice-text.json");
  lines.play = line;
  writeFileSync(path, `${JSON.stringify(voiceText, null, 2)}\n`);
}

function readManifest(root: string): Manifest {
  return JSON.parse(readFileSync(join(root, REL_MANIFEST), "utf8")) as Manifest;
}

function mtimes(root: string, manifest: Manifest): Map<string, number> {
  return new Map(Object.keys(manifest.files).map((key) => [key, statSync(join(root, REL_VOICE_DIR, `${key}.m4a`)).mtimeMs]));
}

beforeAll(() => {
  scratch = mkdtempSync(join(tmpdir(), "jackioh-gen-voice-generate-"));
});

afterAll(() => {
  if (scratch !== "") rmSync(scratch, { recursive: true, force: true });
});

describe("R5188000 gen-voice.mjs --check knows pools and the new hooks", () => {
  it(
    "R5188000 --check keeps a pool's first key and asks for <id>-play2, -play3, and a new hook's <id>-hurt, -hurt2",
    () => {
      // A pool on core-004's play: its first line as shipped, so its file and key stand, and two more.
      const pooled = copyTree();
      const textPath = join(pooled, REL_VOICE_TEXT);
      const voiceText = JSON.parse(readFileSync(textPath, "utf8")) as VoiceText;
      const lines = voiceText.cards["core-004"];
      if (typeof lines?.play !== "string") throw new Error("core-004's play line should be in voice-text.json");
      lines.play = [lines.play, "Let it ride.", "All on red."];
      writeFileSync(textPath, `${JSON.stringify(voiceText, null, 2)}\n`);
      const pool = run(pooled, process.env, ["--check"]);
      expect(pool.status, pool.output).toBe(1);
      const poolLines = pool.output.split("\n");
      expect(poolLines.filter((line) => line.startsWith("core-004-play:")), "the first line keeps its key and file").toEqual([]);
      expect(poolLines).toContain("core-004-play2: missing from the manifest");
      expect(poolLines).toContain("core-004-play2: missing file");
      expect(poolLines).toContain("core-004-play3: missing from the manifest");

      // A new hook with a voice: core-004's hurt, a pool of two.
      const hurt = copyTree();
      const audio = readAudio(hurt);
      const entry = audio.cards["core-004"];
      const voice = entry?.play?.voice;
      if (entry === undefined || voice === undefined) throw new Error("core-004's play hook should name a voice");
      entry.hurt = { voice };
      writeAudio(hurt, audio);
      const hurtPath = join(hurt, REL_VOICE_TEXT);
      const hurtText = JSON.parse(readFileSync(hurtPath, "utf8")) as VoiceText;
      const own = hurtText.cards["core-004"];
      if (own === undefined) throw new Error("core-004 should have lines in voice-text.json");
      own.hurt = ["Ow.", "Not the face."];
      writeFileSync(hurtPath, `${JSON.stringify(hurtText, null, 2)}\n`);
      const hooked = run(hurt, process.env, ["--check"]);
      expect(hooked.status, hooked.output).toBe(1);
      const hookedLines = hooked.output.split("\n");
      expect(hookedLines).toContain("core-004-hurt: missing from the manifest");
      expect(hookedLines).toContain("core-004-hurt2: missing from the manifest");
      expect(hookedLines.filter((line) => line.startsWith("core-004-play:"))).toEqual([]);
    },
    RUN_TIMEOUT_MS,
  );
});

describe("B45 gen-voice.mjs generate mode", () => {
  it(
    "B45 exits 2 with the needs-macOS line when say, afconvert or afinfo cannot be found",
    () => {
      const root = copyTree();
      const before = readFileSync(join(root, REL_MANIFEST), "utf8");

      // A PATH of one empty directory: neither `which` nor `say` is found.
      const empty = join(scratch, "empty-path");
      mkdirSync(empty, { recursive: true });
      const result = run(root, { ...process.env, PATH: empty });

      expect(result.status, result.output).toBe(2);
      expect(result.output).toContain(
        "gen-voice: needs Python with kokoro-requirements.txt and ffmpeg, macOS say and afconvert, or Windows SAPI (powershell.exe) and ffmpeg",
      );
      expect(readFileSync(join(root, REL_MANIFEST), "utf8")).toBe(before);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_MAC || ON_KOKORO)(
    "B45 on an unchanged tree renders nothing and writes nothing",
    () => {
      const root = copyTree();
      const text = readFileSync(join(root, REL_MANIFEST), "utf8");
      const manifest = readManifest(root);
      const before = mtimes(root, manifest);

      const result = run(root);

      expect(result.status, result.output).toBe(0);
      expect(result.output).toContain(`rendered 0, kept ${String(before.size)}`);
      expect(result.output).not.toMatch(/gen-voice: (rendered core-|wrote )/);
      expect(readFileSync(join(root, REL_MANIFEST), "utf8")).toBe(text);
      expect(mtimes(root, manifest)).toEqual(before);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_MAC || ON_KOKORO)(
    "B45 deletes an orphan file and an orphan manifest entry",
    () => {
      const root = copyTree();
      const text = readFileSync(join(root, REL_MANIFEST), "utf8");
      const orphanFile = join(root, REL_VOICE_DIR, "core-999-play.m4a");
      writeFileSync(orphanFile, "not audio");
      const manifest = readManifest(root);
      manifest.files["core-998-death"] = { hash: "0123456789abcdef", bytes: 1 };
      writeFileSync(join(root, REL_MANIFEST), `${JSON.stringify(manifest, null, 2)}\n`);

      const result = run(root);

      expect(result.status, result.output).toBe(0);
      expect(result.output).toContain("removed orphan core-999-play.m4a");
      expect(existsSync(orphanFile)).toBe(false);
      expect(readFileSync(join(root, REL_MANIFEST), "utf8")).toBe(text);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_KOKORO)(
    "B45 R5526000 an edited line renders only its own key and records its new hash and length",
    () => {
      const root = copyTree();
      const audio = readAudio(root);
      const play = audio.cards["core-004"]?.play;
      const voice = play?.voice === undefined ? undefined : (audio.voices[play.voice] as KokoroVoice | undefined);
      if (play === undefined || voice === undefined) throw new Error("core-004's play hook and its voice should be in the file");
      editPlayLine(root, "Let it ride, baby!");
      const manifest = readManifest(root);
      const before = mtimes(root, manifest);

      const result = run(root);

      expect(result.status, result.output).toBe(0);
      expect(result.output).toContain("gen-voice: rendered core-004-play");
      expect(result.output).toContain(`rendered 1, kept ${String(before.size - 1)}`);

      const after = readManifest(root);
      const file = join(root, REL_VOICE_DIR, "core-004-play.m4a");
      const hash = kokoroHash(voice, "Let it ride, baby!");
      expect(after.files["core-004-play"]).toEqual({ hash, bytes: statSync(file).size, ms: movieMs(file) });
      expect(hash).not.toBe(manifest.files["core-004-play"]?.hash);
      const { "core-004-play": _edited, ...rest } = after.files;
      const { "core-004-play": _original, ...unchanged } = manifest.files;
      expect(rest).toEqual(unchanged);

      const touched = [...mtimes(root, after)].filter(([key, at]) => at !== before.get(key)).map(([key]) => key);
      expect(touched).toEqual(["core-004-play"]);

      const check = spawnSync(process.execPath, [GEN_VOICE, "--check", "--root", root], { encoding: "utf8" });
      expect(check.status, `${check.stdout}\n${check.stderr}`).toBe(0);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_SAPI)(
    "R501 renders a SAPI voice's new line alone, in the committed format, and records its hash",
    () => {
      const root = copyTree();
      const voice = { backend: "sapi", voice: "Microsoft Zira Desktop", rate: 5, semitones: -2, filter: "lowpass=f=3500", web: { pitch: 1, rate: 1 } };
      const text = "A voice from another machine.";
      const audio = readAudio(root);
      audio.voices["test-sapi"] = voice;
      audio.cards["classicplus-999"] = { cast: { voice: "test-sapi", text } };
      writeAudio(root, audio);
      const catalog = join(root, "catalog.json");
      const real = JSON.parse(readFileSync(CATALOG_PATH, "utf8")) as Record<string, unknown>;
      writeFileSync(catalog, JSON.stringify({ ...real, "classicplus-999": { type: "Spell" } }));
      const before = readManifest(root);

      const result = run(root, process.env, ["--catalog", catalog]);

      expect(result.status, result.output).toBe(0);
      expect(result.output).toContain("gen-voice: rendered classicplus-999-cast");
      expect(result.output).toContain(`rendered 1, kept ${String(Object.keys(before.files).length)}`);
      const file = join(root, REL_VOICE_DIR, "classicplus-999-cast.m4a");
      const head = readFileSync(file).subarray(0, 12);
      expect(head.subarray(4, 8).toString("latin1")).toBe("ftyp");
      expect(head.subarray(8, 12).toString("latin1")).toBe("M4A ");
      const probe = spawnSync("ffprobe", ["-v", "error", "-show_entries", "stream=sample_rate,channels", "-show_entries", "format=duration", "-of", "json", file], { encoding: "utf8" });
      const info = JSON.parse(probe.stdout) as { streams: { sample_rate: string; channels: number }[]; format: { duration: string } };
      expect(info.streams[0]?.sample_rate).toBe("22050");
      expect(info.streams[0]?.channels).toBe(1);
      expect(Number(info.format.duration)).toBeLessThanOrEqual(MAX_SECONDS);
      expect(readManifest(root).files["classicplus-999-cast"]).toEqual({
        hash: sapiHash({ ...voice, text }),
        bytes: statSync(file).size,
        ms: movieMs(file),
      });

      const again = run(root, process.env, ["--catalog", catalog]);
      expect(again.status, again.output).toBe(0);
      expect(again.output).toContain(`rendered 0, kept ${String(Object.keys(before.files).length + 1)}`);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_MAC || ON_SAPI)(
    "R501 R5526000 reports a stale Kokoro line as needing Kokoro on a machine without it, and leaves its file and entry alone",
    () => {
      const root = copyTree();
      editPlayLine(root, "Let it ride, baby!");
      const manifest = readManifest(root);
      const before = mtimes(root, manifest);

      const result = run(root, { ...process.env, JACKIOH_KOKORO_PYTHON: join(scratch, "no-such-python") });

      expect(result.status, result.output).toBe(1);
      expect(result.output).toContain("core-004-play: needs Python with kokoro-requirements.txt and ffmpeg to render");
      expect(readManifest(root).files["core-004-play"]).toEqual(manifest.files["core-004-play"]);
      expect(mtimes(root, manifest)).toEqual(before);
    },
    RUN_TIMEOUT_MS,
  );

  it.runIf(ON_KOKORO)(
    "R5526000 renders a Kokoro line in the committed format, writes its 24 kHz WAV master, and records its hash and length",
    () => {
      const root = copyTree();
      const voice = { backend: "kokoro", blend: { am_onyx: 60, bm_george: 40 }, accent: "uk", speed: 0.9, semitones: -3, filter: "lowpass=f=3500", web: { pitch: 1, rate: 1 } };
      const text = "A blend of two voices.";
      const audio = readAudio(root);
      audio.voices["test-kokoro"] = voice;
      audio.cards["classicplus-999"] = { cast: { voice: "test-kokoro", text } };
      writeAudio(root, audio);
      const catalog = join(root, "catalog.json");
      const real = JSON.parse(readFileSync(CATALOG_PATH, "utf8")) as Record<string, unknown>;
      writeFileSync(catalog, JSON.stringify({ ...real, "classicplus-999": { type: "Spell" } }));
      const masters = join(root, "masters");

      const result = run(root, process.env, ["--catalog", catalog, "--masters", masters]);

      expect(result.status, result.output).toBe(0);
      expect(result.output).toContain("gen-voice: rendered classicplus-999-cast");
      const file = join(root, REL_VOICE_DIR, "classicplus-999-cast.m4a");
      const head = readFileSync(file).subarray(0, 12);
      expect(head.subarray(8, 12).toString("latin1")).toBe("M4A ");
      const probe = (path: string) =>
        JSON.parse(
          spawnSync("ffprobe", ["-v", "error", "-show_entries", "stream=sample_rate,channels,codec_name", "-of", "json", path], { encoding: "utf8" }).stdout,
        ) as { streams: { sample_rate: string; channels: number; codec_name: string }[] };
      expect(probe(file).streams[0]).toMatchObject({ sample_rate: "22050", channels: 1, codec_name: "aac" });
      expect(probe(join(masters, "classicplus-999-cast.wav")).streams[0]).toMatchObject({
        sample_rate: String(KOKORO_RATE),
        channels: 1,
        codec_name: "pcm_s16le",
      });
      const ms = movieMs(file);
      expect(ms).not.toBeNull();
      expect(ms ?? Infinity).toBeLessThanOrEqual(MAX_SECONDS * 1000);
      expect(readManifest(root).files["classicplus-999-cast"]).toEqual({ hash: kokoroHash(voice, text), bytes: statSync(file).size, ms });

      const again = run(root, process.env, ["--catalog", catalog]);
      expect(again.status, again.output).toBe(0);
      expect(again.output).toContain("rendered 0, kept");
    },
    RUN_TIMEOUT_MS,
  );
});

describe("R10344001 gen-voice.mjs --bartenders takes lines recorded elsewhere", () => {
  const home = join("src", "battlegrounds", "bartender");
  const text = "Welcome, welcome!";
  const lines = { open: [[text, "欢迎欢迎！"]], cards: { "bg-tubbs": ["Tubbs!", "Tubbs！"] } };
  const hash = (take: number, line: string): string =>
    createHash("sha1").update(JSON.stringify({ v: 1, backend: "recorded", voice: "bobby", take, text: line })).digest("hex").slice(0, 16);
  function bar(voice: Record<string, unknown>): string {
    const root = mkdtempSync(join(scratch, "bar-"));
    mkdirSync(join(root, home, "lines"), { recursive: true });
    writeFileSync(join(root, home, "voices.json"), JSON.stringify({ bobby: voice }));
    writeFileSync(join(root, home, "lines", "bobby.json"), JSON.stringify(lines));
    return root;
  }

  it("R10344001 --check names a voice with no name or no take, and never reads takes", () => {
    const check = run(bar({ backend: "recorded", voice: "", take: 0 }), process.env, ["--bartenders", "--check"]);
    expect(check.status, check.output).toBe(1);
    expect(check.output).toContain("voice bobby: no recorded voice");
    expect(check.output).toContain("voice bobby: take 0 is not a whole number from 1");
    expect(run(bar({ backend: "recorded", voice: "bobby", take: 1 }), process.env, ["--bartenders", "--check", "--takes", "."]).status).toBe(2);
  });

  it.runIf(["ffmpeg", "ffprobe"].every(hasTool))(
    "R10344001 --takes levels and encodes each line's take, and names a line that has none",
    () => {
      const root = bar({ backend: "recorded", voice: "bobby", take: 1 });
      const takes = join(root, "takes");
      mkdirSync(takes);
      const tone = (key: string): void => {
        const made = spawnSync("ffmpeg", ["-v", "error", "-f", "lavfi", "-i", "sine=frequency=220:duration=1.5:sample_rate=24000", join(takes, `${key}.flac`)]);
        expect(made.status).toBe(0);
      };
      tone("bobby-bar-open1");

      const first = run(root, process.env, ["--bartenders", "--takes", takes]);
      expect(first.status, first.output).toBe(1);
      expect(first.output).toContain("gen-voice: rendered bobby-bar-open1");
      expect(first.output).toContain("bobby-bar-bg-tubbs: needs its take (--takes <dir>) and ffmpeg to render");

      tone("bobby-bar-bg-tubbs");
      const second = run(root, process.env, ["--bartenders", "--takes", takes]);
      expect(second.status, second.output).toBe(0);
      expect(second.output).toContain("rendered 1, kept 1, 2 files");
      const { files } = JSON.parse(readFileSync(join(root, home, "recordings.json"), "utf8")) as Manifest;
      expect(files["bobby-bar-open1"]).toMatchObject({ hash: hash(1, text) });
      expect(movieMs(join(root, "public", "audio", "bartender", "bobby-bar-open1.m4a"))).toBe(files["bobby-bar-open1"]?.ms);
      expect(run(root, process.env, ["--bartenders", "--check"]).status).toBe(0);
    },
    RUN_TIMEOUT_MS,
  );
});

describe("R5526000 gen-voice.mjs holds a Kokoro voice to a blend", () => {
  it(
    "R5526000 --check refuses a voice of one pack, af_sky, and weights that do not sum to 100, and every line in it",
    () => {
      for (const [blend, problem] of [
        [{ am_michael: 100 }, "voice plain: a blend of 1 pack(s), fewer than 2"],
        [{ af_sky: 50, am_michael: 50 }, "voice plain: af_sky is excluded"],
        [{ am_michael: 60, am_adam: 30 }, "voice plain: blend weights sum to 90, not 100"],
      ] as const) {
        const root = copyTree();
        const audio = readAudio(root);
        const plain = audio.voices.plain as Record<string, unknown> | undefined;
        if (plain?.backend !== "kokoro") throw new Error("the plain voice should be a Kokoro one");
        plain.blend = blend;
        writeAudio(root, audio);

        const check = run(root, process.env, ["--check"]);

        expect(check.status, check.output).toBe(1);
        const lines = check.output.split("\n");
        expect(lines, check.output).toContain(problem);
        expect(lines, check.output).toContain("core-008-play: voice plain cannot render");
      }
    },
    RUN_TIMEOUT_MS,
  );
});
