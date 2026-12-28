// B14 (docs/polish/2-sound.md): every recipe with each parameter set keeps the contract: nothing before
// `at`, all stopped by `at + returned`, within `durationMs`, wired only into `out`, permitted subset only.
// How it sounds is B15 and B16, in real Chrome (the component spec).

import { describe, expect, it } from "vitest";

import { PLAY_TIERS_ASCENDING, type PlayType } from "../game/damageFeel.ts";
import { CHAOS_REVEAL_MAX, EFFECT_PITCH_JITTER, IMPACT_AMOUNT_CAP } from "./constants.ts";
import { SFX, SFX_ELEMENTS, SFX_IDS, SFX_TIMBRES, noiseBuffer, renderSfx, type SfxRecipe, type SfxSpec } from "./sfx.ts";
import { PACK_CHARGE_GRAIN_MS } from "../packs/packs.ts";
import { FakeAudio, FakeNode, type FakeParam, type ParamEvent } from "./test/fakeAudio.ts";
import type { SfxId, SfxParams } from "./types.ts";
import { CARD_AUDIO } from "./soundTables.ts";
import { COLLECTED_EMOTE_IDS } from "@jackioh/shared";
import { chaseRarityOf } from "../emotes/collected.ts";
import { EMOTE_EMOJI_MS } from "../emotes/config.ts";
import { EMOJI_SFX } from "../emotes/play.ts";
import { ANOMALY_CODES, type AnomalyCode } from "../cards/anomalies.ts";

/** The SfxId union, in its declared order. */
const UNION_ORDER: SfxId[] = [
  "draw", "play", "summon", "attack", "impact", "shieldShatter", "heal", "buff", "debuff",
  "death", "burn", "trapSet", "trapSting", "spell", "mana", "turnStart", "victory",
  "defeat", "uiClick", "uiHover", "whoosh", "radiant", "lock", "poof", "sand", "endTurn", "notify", "drain",
  "cancel", "entrance", "fatigue", "refuse",
  "manaCrack", "bloodDrain", "goldBurst", "castOnDraw", "chaosRoll", "brand", "heartbeat", "clockTick",
  // R644: the five emoji emotes.
  "emoteSob", "emoteYawn", "emoteLaugh", "emoteAngry", "emoteWahWah",
  // R669: the play sting.
  "sting",
  // MN05: Armor (R1363) and the niche moments (R1364–R1366).
  "armorClank", "armorRing", "overkill", "crumble", "unlock", "steal", "give", "counterspell", "bleat", "fuse",
  "degrade", "upgrade",
  // MN03, R1345: fourteen more emoji emotes.
  "emoteWave", "emoteClap", "emoteThumbsUp", "emoteFacepalm", "emoteShrug", "emoteThinking", "emoteHeart",
  "emoteFire", "emoteSkull", "emoteSweat", "emoteCool", "emoteGasp", "emoteSalute", "emoteParty",
  // R10041003: the collected emotes.
  "emotePopcorn", "emoteCoffee", "emoteDice", "emoteMindBlown", "emoteClover", "emoteMelting",
  "emoteSnail", "emoteVanillaNod", "emoteGaryWink", "emoteTimmyDash", "emoteDfenderBlock", "emoteShredderBeep",
  "emoteCrown", "emoteTreasure", "emoteFelinorsPurr", "emoteSilasJuggle", "emoteFienderPounce", "emoteWagtoggleRoar",
  "emoteBigMaxBoom", "emoteTyrantGlare", "emoteStarshipLaunch", "emoteDoomsayerDoom", "emoteVoidStare", "emoteYilegptThink",
  // #1954: the playmat taps.
  "tapWood", "tapFelt", "tapStone", "tapNeon", "tapParchment", "tapAstral",
  // #3347: cards that move like cards.
  "pickUp", "dragOver", "drop", "returnToHand", "deal", "riffle",
  // R3336000: the Drone Battleship.
  "horn", "domeFlare", "bayDoor", "reactorPulse", "deckShear",
  // R3338000: the Terminus set pieces' organ.
  "organ",
  // R3337003: an Anomaly's sting.
  "anomaly",
  "playImpact", "trapSnap",
  // R3342000: the tile aura bell.
  "auraTouch",
  // R3334000–R3334003: the Starship's moments.
  "starshipDock", "starshipIgnite", "starshipRoar", "starshipBeam", "starshipRepeater", "starshipCannon",
  "starshipFlak", "starshipLauncher", "starshipRam", "starshipWreck",
  // R3400001: Meditative+'s and Training Grounds' signatures.
  "inkSummit", "plowHeave", "cursorTear", "seanceChant", "slateRap", "diceGong", "timberLash", "pencilArpeggio",
  // R3402001: the ten Core signatures.
  "silasScratch", "crucibleChoir", "hatchWeld", "pocketZip", "stadiumCheer", "jackpotReels", "pawnWaltz",
  "wishWind", "heroicFanfare", "forgeAnvil",
  // R3407001: the signatures of Stinkyscape's signature cards.
  "ballotBeep", "lullabySigh", "compactTut", "glitchDrop", "levelUpArp", "markerThunder", "stampTrill", "tillRattle",
  "gavelSlam", "dockingChime", "keyboardPing", "synthSnap", "blobDrum", "warpSparkle", "tearChoir", "cackleThunder",
  "kazooRatchet", "thrusterSniff", "marbleGong", "sanctumBell", "cashWhistle", "whisperClink", "crystalRise",
  // R3405001: Meditative's signatures.
  "bowlBreath", "peakFlute", "ticketHorn", "forgeQuench", "brushGuzheng", "wellGush", "minePick", "jadeZither",
  "windChime", "marketGong", "chalkHush", "porcelainRoar", "bronzeGulp", "modemGuqin", "serverChoir", "dialupStutter",
  "holoBow", "synthPops", "skullMutter", "keyJangle", "caneCrack", "caneThunder", "rootCreak", "chalkGasp",
  "frostPages", "coinCheer", "totemDrums", "templeDie", "golemStomp", "klaxonSlam", "cellSlam", "hangarRev",
  // R3395000: Stinkyscape 001 to 090's signatures.
  "vaultHiss", "safeChirp", "stoneChime", "magiChord", "lectureRumble", "pressStamp", "corvetteRoar", "popGasp",
  "geigerHum", "wireRatchet", "beamWhine", "rattleSteam", "breechBoom", "flakWind", "crunchJackpot", "choirHulls",
  "hornEcho", "jetSnap", "whiteRing", "hullDrills", "klaxonSputter", "moltenSnarl", "shutterPurr", "venomDrip",
  // R5569000: a sealed Legendary or Mythic back's hum.
  "packHum",
  // R5573000: a held pack card's charge grain.
  "packCharge",
  // R5571000: a new card's stamp slam.
  "packStamp",
  // R9967004: gold changing hands.
  "coin",
  // #5190: the spell verbs' recipes.
  "elementWindUp", "elementBolt", "elementTail", "windUp", "sparkleTail", "hush", "shatter", "morph", "revealGlint",
];

/** The design's durationMs column: each recipe's upper bound over all params. */
const DURATION_MS: Record<SfxId, number> = {
  draw: 180,
  play: 260,
  summon: 380,
  attack: 240,
  impact: 450,
  shieldShatter: 500,
  heal: 700,
  buff: 420,
  debuff: 420,
  death: 650,
  burn: 600,
  trapSet: 160,
  trapSting: 700,
  spell: 800,
  mana: 260,
  turnStart: 1200,
  victory: 1600,
  defeat: 1600,
  uiClick: 50,
  uiHover: 40,
  whoosh: 350,
  radiant: 900,
  lock: 400,
  poof: 450,
  sand: 240,
  endTurn: 180,
  notify: 300,
  drain: 600,
  cancel: 260,
  entrance: 1400,
  fatigue: 650,
  refuse: 400,
  // R506.
  manaCrack: 900,
  bloodDrain: 600,
  goldBurst: 850,
  castOnDraw: 400,
  chaosRoll: 1650,
  brand: 800,
  heartbeat: 450,
  clockTick: 350,
  emoteSob: 1200,
  emoteYawn: 1400,
  emoteLaugh: 750,
  emoteAngry: 700,
  emoteWahWah: 1800,
  sting: 800,
  // MN05.
  armorClank: 350,
  armorRing: 850,
  overkill: 550,
  crumble: 650,
  unlock: 400,
  steal: 400,
  give: 550,
  counterspell: 600,
  bleat: 650,
  fuse: 650,
  degrade: 520,
  upgrade: 500,
  // MN03, R1345.
  emoteWave: 500,
  emoteClap: 650,
  emoteThumbsUp: 400,
  emoteFacepalm: 950,
  emoteShrug: 600,
  emoteThinking: 1000,
  emoteHeart: 900,
  emoteFire: 900,
  emoteSkull: 450,
  emoteSweat: 450,
  emoteCool: 900,
  emoteGasp: 500,
  emoteSalute: 750,
  emoteParty: 850,
  // R10041003.
  emotePopcorn: 800,
  emoteCoffee: 1000,
  emoteDice: 850,
  emoteMindBlown: 1000,
  emoteClover: 900,
  emoteMelting: 1000,
  emoteSnail: 1000,
  emoteVanillaNod: 600,
  emoteGaryWink: 800,
  emoteTimmyDash: 750,
  emoteDfenderBlock: 900,
  emoteShredderBeep: 800,
  emoteCrown: 1500,
  emoteTreasure: 1400,
  emoteFelinorsPurr: 1600,
  emoteSilasJuggle: 1500,
  emoteFienderPounce: 1200,
  emoteWagtoggleRoar: 1600,
  emoteBigMaxBoom: 1600,
  emoteTyrantGlare: 1500,
  emoteStarshipLaunch: 1900,
  emoteDoomsayerDoom: 1900,
  emoteVoidStare: 1900,
  emoteYilegptThink: 1700,
  // #1954: the playmat taps, as short and quiet as sand.
  tapWood: 160,
  tapFelt: 140,
  tapStone: 180,
  tapNeon: 150,
  tapParchment: 160,
  tapAstral: 240,
  // #3347: cards that move like cards.
  pickUp: 90,
  dragOver: 60,
  drop: 140,
  returnToHand: 200,
  deal: 80,
  riffle: 500,
  // R3336000: the Drone Battleship.
  horn: 950,
  domeFlare: 800,
  bayDoor: 650,
  reactorPulse: 650,
  deckShear: 550,
  // R3338000.
  organ: 2000,
  // R3337003.
  anomaly: 1200,
  // R3346000.
  playImpact: 500,
  trapSnap: 200,
  // R3342000.
  auraTouch: 200,
  // R3334000–R3334003.
  starshipDock: 450,
  starshipIgnite: 700,
  starshipRoar: 1200,
  starshipBeam: 400,
  starshipRepeater: 350,
  starshipCannon: 600,
  starshipFlak: 500,
  starshipLauncher: 450,
  starshipRam: 500,
  starshipWreck: 1100,
  // R3400001.
  inkSummit: 1100,
  plowHeave: 1300,
  cursorTear: 1400,
  seanceChant: 1500,
  slateRap: 1300,
  diceGong: 1600,
  timberLash: 1200,
  pencilArpeggio: 1400,
  // R3402001.
  silasScratch: 1250,
  crucibleChoir: 1170,
  hatchWeld: 1550,
  pocketZip: 1170,
  stadiumCheer: 1550,
  jackpotReels: 1190,
  pawnWaltz: 2500,
  wishWind: 1900,
  heroicFanfare: 2500,
  forgeAnvil: 1900,
  // R3407001: each a fixed length, its real upper bound.
  ballotBeep: 1300,
  lullabySigh: 1500,
  compactTut: 1300,
  glitchDrop: 1500,
  levelUpArp: 1500,
  markerThunder: 1500,
  stampTrill: 1400,
  tillRattle: 1600,
  gavelSlam: 1400,
  dockingChime: 1600,
  keyboardPing: 1200,
  synthSnap: 1400,
  blobDrum: 1500,
  warpSparkle: 1600,
  tearChoir: 1500,
  cackleThunder: 1600,
  kazooRatchet: 1600,
  thrusterSniff: 1600,
  marbleGong: 1600,
  sanctumBell: 1600,
  cashWhistle: 1600,
  whisperClink: 1200,
  crystalRise: 1600,
  // R3405001.
  bowlBreath: 1500,
  peakFlute: 1500,
  ticketHorn: 1300,
  forgeQuench: 1500,
  brushGuzheng: 1500,
  wellGush: 1400,
  minePick: 1500,
  jadeZither: 1500,
  windChime: 1600,
  marketGong: 1500,
  chalkHush: 1500,
  porcelainRoar: 1600,
  bronzeGulp: 1500,
  modemGuqin: 1400,
  serverChoir: 1600,
  dialupStutter: 1200,
  holoBow: 1300,
  synthPops: 1200,
  skullMutter: 1400,
  keyJangle: 1400,
  caneCrack: 1100,
  caneThunder: 1600,
  rootCreak: 1500,
  chalkGasp: 1300,
  frostPages: 1500,
  coinCheer: 1400,
  totemDrums: 1400,
  templeDie: 1400,
  golemStomp: 1500,
  klaxonSlam: 1600,
  cellSlam: 1500,
  hangarRev: 1600,
  // R3395000.
  vaultHiss: 1400,
  safeChirp: 1200,
  stoneChime: 1600,
  magiChord: 1500,
  lectureRumble: 1600,
  pressStamp: 1300,
  corvetteRoar: 1450,
  popGasp: 1200,
  geigerHum: 1400,
  wireRatchet: 1600,
  beamWhine: 1450,
  rattleSteam: 1350,
  breechBoom: 1500,
  flakWind: 1600,
  crunchJackpot: 1500,
  choirHulls: 1600,
  hornEcho: 1500,
  jetSnap: 1300,
  whiteRing: 1600,
  hullDrills: 1500,
  klaxonSputter: 1600,
  moltenSnarl: 1500,
  shutterPurr: 1400,
  venomDrip: 1400,
  // R5569000.
  packHum: 700,
  // R5573000: packs.ts's PACK_CHARGE_GRAIN_MS, held equal below.
  packCharge: 150,
  // R5571000: a new card's stamp slam.
  packStamp: 220,
  coin: 320,
  elementWindUp: 600,
  elementBolt: 700,
  elementTail: 900,
  windUp: 600,
  sparkleTail: 1000,
  hush: 900,
  shatter: 600,
  morph: 700,
  revealGlint: 800,
};

const PARAM_SETS: readonly SfxParams[] = [{}, { amount: 1 }, { amount: 25 }, { mine: true }, { tier: "rare" }, { tier: "epic" }];

/** The start; `currentTime` is earlier, so "start now" is detectably early. */
const NOW = 1;
const AT = 1.5;
const EPS = 1e-9;

type Run = {
  label: string;
  audio: FakeAudio;
  out: FakeNode;
  at: number;
  durationMs: number;
  returned: unknown;
  threw: unknown;
  /** Nodes the recipe created. */
  made: FakeNode[];
  /** AudioParam calls the recipe made. */
  paramEvents: { param: FakeParam; event: ParamEvent }[];
};

function runRecipe(label: string, recipe: SfxRecipe, durationMs: number, params: SfxParams): Run {
  const audio = new FakeAudio({ state: "running", currentTime: NOW });
  const outProxy = audio.context.createGain();
  const out = audio.nodeOf(outProxy);
  const firstNode = audio.nodes.length;
  const firstParam = audio.paramLog.length;
  let returned: unknown;
  let threw: unknown = null;
  try {
    returned = recipe(audio.context, outProxy, AT, params);
  } catch (error) {
    threw = error;
  }
  return {
    label,
    audio,
    out,
    at: AT,
    durationMs,
    returned,
    threw,
    made: audio.nodes.slice(firstNode),
    paramEvents: audio.paramLog.slice(firstParam),
  };
}

/** One run per id and parameter set; a missing spec is a run that threw, not a crash. */
function everyRun(): Run[] {
  const table = SFX as Partial<Record<SfxId, SfxSpec>>;
  const runs: Run[] = [];
  for (const id of UNION_ORDER) {
    const spec = table[id];
    const recipe: SfxRecipe =
      spec?.recipe ??
      (() => {
        throw new Error(`SFX has no spec for ${id}`);
      });
    for (const params of PARAM_SETS) {
      runs.push(runRecipe(`${id} ${JSON.stringify(params)}`, recipe, spec?.durationMs ?? DURATION_MS[id], params));
    }
  }
  return runs;
}

const returnedSeconds = (run: Run): number => (typeof run.returned === "number" ? run.returned : Number.NaN);

/* the contract, one clause per checker; each returns its problems */

function subsetProblems(run: Run): string[] {
  const problems = run.audio.violations.map((v) => `${run.label}: ${v}`);
  if (run.threw !== null) problems.push(`${run.label}: threw ${String(run.threw)}`);
  return problems;
}

function lengthProblems(run: Run): string[] {
  const seconds = returnedSeconds(run);
  if (!Number.isFinite(seconds)) return [`${run.label}: returned ${String(run.returned)}, not a finite number of seconds`];
  if (seconds <= 0) return [`${run.label}: returned ${String(seconds)} s, not a positive length`];
  if (seconds > run.durationMs / 1000 + EPS) return [`${run.label}: returned ${String(seconds)} s > durationMs ${String(run.durationMs)}`];
  return [];
}

function scheduleProblems(run: Run): string[] {
  const problems: string[] = [];
  const started = run.made.filter((n) => n.started);
  if (started.length === 0) problems.push(`${run.label}: starts no source, so it schedules no sound`);
  for (const node of started) {
    if ((node.startTime ?? 0) < run.at - EPS) problems.push(`${run.label}: ${node.kind} starts at ${String(node.startTime)} < at ${String(run.at)}`);
    if (node.stopTime !== null && node.stopTime < run.at - EPS) {
      problems.push(`${run.label}: ${node.kind} stops at ${String(node.stopTime)} < at ${String(run.at)}`);
    }
  }
  for (const { param, event } of run.paramEvents) {
    if (event.method === "value" || event.method === "cancelScheduledValues") continue;
    if (event.time < run.at - EPS) {
      problems.push(`${run.label}: ${param.node.kind}.${param.name}.${event.method} at ${String(event.time)} < at ${String(run.at)}`);
    }
  }
  return problems;
}

function stopProblems(run: Run): string[] {
  const problems: string[] = [];
  const end = run.at + returnedSeconds(run);
  for (const node of run.made.filter((n) => n.started)) {
    if (node.stopTime === null) {
      problems.push(`${run.label}: a ${node.kind} it starts is never stopped`);
    } else if (!(node.stopTime <= end + EPS)) {
      problems.push(`${run.label}: a ${node.kind} stops at ${String(node.stopTime)}, after at + returned = ${String(end)}`);
    }
  }
  return problems;
}

function wiringProblems(run: Run): string[] {
  const problems: string[] = [];
  const own = new Set(run.made);
  for (const node of run.made) {
    for (const target of node.connections) {
      if (target instanceof FakeNode) {
        if (target === run.audio.destination) problems.push(`${run.label}: ${node.kind} connects to ctx.destination`);
        else if (target !== run.out && !own.has(target)) problems.push(`${run.label}: ${node.kind} connects to a node it did not make`);
      } else if (!own.has(target.node)) {
        problems.push(`${run.label}: ${node.kind} modulates ${target.node.kind}.${target.name}, which it did not make`);
      }
    }
  }
  if (!run.made.some((n) => n.connections.includes(run.out))) problems.push(`${run.label}: nothing connects into out`);
  if (run.out.connections.length > 0) problems.push(`${run.label}: connects out onward (out is the engine's)`);
  return problems;
}

function rampProblems(run: Run): string[] {
  return run.paramEvents
    .filter(({ event }) => event.method === "exponentialRampToValueAtTime" && !(event.value > 0))
    .map(({ param }) => `${run.label}: exponential ramp on ${param.node.kind}.${param.name} targets a value <= 0`);
}

describe("B14 the SFX table", () => {
  it("B14 SFX_IDS lists every id, in the order of the SfxId union", () => {
    expect([...SFX_IDS]).toEqual(UNION_ORDER);
  });

  it("B14 SFX has exactly one spec per id, with the design's durationMs and a gain in (0, 1]", () => {
    expect(Object.keys(SFX).sort()).toEqual([...UNION_ORDER].sort());
    for (const id of UNION_ORDER) {
      const spec = SFX[id];
      expect(typeof spec.recipe, id).toBe("function");
      expect(spec.durationMs, id).toBe(DURATION_MS[id]);
      expect(spec.gain, id).toBeGreaterThan(0);
      expect(spec.gain, id).toBeLessThanOrEqual(1);
    }
  });

  it("R5569000 packHum is one bounded low rising swell", () => {
    const run = runRecipe("packHum {}", SFX.packHum.recipe, SFX.packHum.durationMs, {});
    expect(run.threw).toBeNull();
    expect(run.returned).toBe(0.7);
    expect(run.audio.violations).toEqual([]);
    const hum = run.made.find((node) => node.kind === "oscillator" && node.type === "sawtooth");
    expect(hum).toBeDefined();
    const glides = hum
      ?.param("frequency")
      .events.filter((event) => event.method === "exponentialRampToValueAtTime" && event.value === 260);
    expect(glides).toHaveLength(1);
  });

  it("R5573000 packCharge is a short bounded riser reading variation as pitch", () => {
    expect(SFX.packCharge.durationMs).toBe(PACK_CHARGE_GRAIN_MS);
    const startFreqOf = (run: Run): number | undefined =>
      run.made
        .find((node) => node.kind === "oscillator" && node.type === "sawtooth")
        ?.param("frequency")
        .events.find((event) => event.method === "setValueAtTime")?.value;
    const endFreqOf = (run: Run): number | undefined =>
      run.made
        .find((node) => node.kind === "oscillator" && node.type === "sawtooth")
        ?.param("frequency")
        .events.find((event) => event.method === "exponentialRampToValueAtTime")?.value;
    const low = runRecipe("packCharge 0", SFX.packCharge.recipe, SFX.packCharge.durationMs, { variation: 0 });
    const high = runRecipe("packCharge 1", SFX.packCharge.recipe, SFX.packCharge.durationMs, { variation: 1 });
    for (const run of [low, high]) {
      expect(run.threw).toBeNull();
      expect(run.returned).toBe(0.15);
      expect(run.audio.violations).toEqual([]);
      expect(endFreqOf(run) ?? 0).toBeGreaterThan(startFreqOf(run) ?? 0);
    }
    expect(startFreqOf(high) ?? 0).toBeGreaterThan(startFreqOf(low) ?? 0);
    expect(endFreqOf(high) ?? 0).toBeGreaterThan(endFreqOf(low) ?? 0);
  });

  it("R9967004 a coin paid clinks once, and gold coming back twice, rising", () => {
    const clinks = (mine: boolean): number[] => {
      const run = runRecipe(`coin {mine: ${String(mine)}}`, SFX.coin.recipe, SFX.coin.durationMs, { mine });
      expect(run.threw).toBeNull();
      expect(run.audio.violations).toEqual([]);
      const starts = run.made.filter((node) => node.kind === "oscillator").map((node) => node.startTime ?? 0);
      return [...new Set(starts)];
    };
    expect(clinks(false)).toHaveLength(1);
    expect(clinks(true)).toHaveLength(2);
  });

  it("R5571000 packStamp is a short bounded slam", () => {
    expect(SFX.packStamp.durationMs).toBe(220);
    const run = runRecipe("packStamp {}", SFX.packStamp.recipe, SFX.packStamp.durationMs, {});
    expect(run.threw).toBeNull();
    expect(run.returned).toBe(0.22);
    expect(run.audio.violations).toEqual([]);
    const thud = run.made.find((node) => node.kind === "oscillator" && node.type === "sine");
    expect(thud).toBeDefined();
    const glide = thud
      ?.param("frequency")
      .events.find((event) => event.method === "exponentialRampToValueAtTime");
    expect(glide?.value ?? 0).toBeLessThan(
      thud?.param("frequency").events.find((event) => event.method === "setValueAtTime")?.value ?? 0,
    );
  });

  it("gives Big and GIGA impacts different escalating low-end recipes", () => {
    const big = runRecipe("big impact", SFX.impact.recipe, SFX.impact.durationMs, { impactTier: "big", variation: 0.5 });
    const giga = runRecipe("giga impact", SFX.impact.recipe, SFX.impact.durationMs, { impactTier: "giga", variation: 0.5 });
    const bigThump = big.made.find((node) => node.kind === "oscillator");
    const gigaThump = giga.made.find((node) => node.kind === "oscillator");

    expect(big.returned as number).toBeLessThan(giga.returned as number);
    expect(bigThump?.param("frequency").events.at(0)).not.toEqual(gigaThump?.param("frequency").events.at(0));
  });
});

describe("B14 every recipe keeps the recipe contract on the fake context", () => {
  const runs = everyRun();

  it("B14 covers every id with {}, {amount: 1}, {amount: 25} and {mine: true}", () => {
    expect(runs).toHaveLength(UNION_ORDER.length * PARAM_SETS.length);
  });

  it("B14 no recipe throws or reaches outside the permitted Web Audio subset", () => {
    expect(runs.flatMap(subsetProblems)).toEqual([]);
  });

  it("B14 every recipe returns a length in (0, durationMs / 1000]", () => {
    expect(runs.flatMap(lengthProblems)).toEqual([]);
  });

  it("B14 every recipe starts a source, and schedules no start, stop or automation before at", () => {
    expect(runs.flatMap(scheduleProblems)).toEqual([]);
  });

  it("B14 every source a recipe starts is stopped by at + its returned length", () => {
    expect(runs.flatMap(stopProblems)).toEqual([]);
  });

  it("B14 every recipe connects into out, and only into out or its own nodes, never the destination", () => {
    expect(runs.flatMap(wiringProblems)).toEqual([]);
  });

  it("B14 exponential ramps always target a value above 0", () => {
    expect(runs.flatMap(rampProblems)).toEqual([]);
  });

  it("B14 the checks reject a recipe that breaks each clause", () => {
    const bad: SfxRecipe = (ctx, out, at) => {
      const early = ctx.createOscillator();
      early.connect(ctx.destination); // wiring: straight to the speakers
      early.start(); // schedule: "now", before at
      const unstopped = ctx.createOscillator();
      unstopped.connect(out);
      unstopped.start(at); // stop: never stopped
      const late = ctx.createOscillator();
      late.connect(out);
      late.start(at);
      late.stop(at + 30); // stop: long after at + returned
      try {
        ctx.createWaveShaper(); // subset: not permitted
      } catch {
        // The fake throws; the violation is recorded anyway.
      }
      return 9; // length: longer than its durationMs
    };
    const run = runRecipe("bad", bad, 100, {});

    expect(subsetProblems(run)).not.toEqual([]);
    expect(lengthProblems(run)).not.toEqual([]);
    expect(scheduleProblems(run)).not.toEqual([]);
    expect(stopProblems(run)).not.toEqual([]);
    expect(wiringProblems(run)).not.toEqual([]);
  });

  it("B14 the fake refuses an exponential ramp to 0, as Web Audio does", () => {
    const zeroRamp: SfxRecipe = (ctx, out, at) => {
      const gain = ctx.createGain();
      gain.connect(out);
      gain.gain.exponentialRampToValueAtTime(0, at + 0.1);
      return 0.1;
    };
    const run = runRecipe("zero-ramp", zeroRamp, 100, {});

    expect(run.threw).toBeInstanceOf(RangeError);
    expect(subsetProblems(run)).not.toEqual([]);
  });
});

// Integration (docs/polish/reference.md, audio x cards): a family's summon and spell (`timbre`) and a
// Legendary's or Mythic's entrance keep the plain recipe's contract.
describe("B14 the card families and the entrance keep the recipe contract", () => {
  const runs: Run[] = [
    ...SFX_TIMBRES.flatMap((timbre) => [
      runRecipe(`summon {timbre: ${timbre}}`, SFX.summon.recipe, SFX.summon.durationMs, { timbre }),
      runRecipe(`summon {amount: 25, timbre: ${timbre}}`, SFX.summon.recipe, SFX.summon.durationMs, { amount: 25, timbre }),
      runRecipe(`spell {timbre: ${timbre}}`, SFX.spell.recipe, SFX.spell.durationMs, { timbre }),
    ]),
    runRecipe("entrance {mythic: true}", SFX.entrance.recipe, SFX.entrance.durationMs, { mythic: true }),
    runRecipe("notify {urgent: true}", SFX.notify.recipe, SFX.notify.durationMs, { urgent: true }),
  ];

  it("covers every family on summon and spell, the Mythic entrance and the urgent notify", () => {
    expect(runs).toHaveLength(SFX_TIMBRES.length * 3 + 2);
  });

  it("no family breaks a clause of the contract", () => {
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("a family changes the sound: a summon with an accent builds more than the plain thud", () => {
    const plain = runRecipe("summon {}", SFX.summon.recipe, SFX.summon.durationMs, {});
    for (const timbre of SFX_TIMBRES.filter((t) => t !== "field")) {
      const colored = runs.find((run) => run.label === `summon {timbre: ${timbre}}`);
      expect(colored?.made.length ?? 0, timbre).toBeGreaterThan(plain.made.length);
    }
  });

  it("an urgent notify (a draw offer to answer) is not the routine one", () => {
    const plain = runRecipe("notify {}", SFX.notify.recipe, SFX.notify.durationMs, {});
    const urgent = runs.find((run) => run.label === "notify {urgent: true}");
    expect(urgent?.made.length ?? 0).toBeGreaterThan(plain.made.length);
  });

  it("a Mythic entrance is not a Legendary one", () => {
    const legendary = runRecipe("entrance {}", SFX.entrance.recipe, SFX.entrance.durationMs, {});
    const mythic = runs.find((run) => run.label === "entrance {mythic: true}");
    expect(mythic?.made.length ?? 0).toBeGreaterThan(legendary.made.length);
  });
});

describe("B14 the shared noise buffer", () => {
  it("B14 noiseBuffer is one second of mono noise, cached per context", () => {
    for (const sampleRate of [44_100, 48_000]) {
      const audio = new FakeAudio({ sampleRate });
      const noise = noiseBuffer(audio.context);

      expect(noiseBuffer(audio.context), "the same buffer for the same context").toBe(noise);
      expect(noise.numberOfChannels).toBe(1);
      expect(noise.length).toBe(sampleRate);
      const data = audio.bufferOf(noise).channel(0);
      expect(data.every((x) => Number.isFinite(x) && x >= -1 && x <= 1)).toBe(true);
      expect(data.some((x) => x !== 0), "not silence").toBe(true);
      expect(audio.violations).toEqual([]);
    }
  });

  it("B14 noiseBuffer fills every context with the same samples (a fixed seed)", () => {
    const a = new FakeAudio();
    const b = new FakeAudio();
    const first = noiseBuffer(a.context);
    const second = noiseBuffer(b.context);

    expect(second).not.toBe(first);
    const da = a.bufferOf(first).channel(0);
    const db = b.bufferOf(second).channel(0);
    expect(da.length).toBe(db.length);
    expect(da.findIndex((x, i) => x !== db[i])).toBe(-1);
  });
});

/* R506: the families and card moments keep the recipe contract, and vary as they say */

describe("R506 the new families and moments keep the recipe contract", () => {
  const variants: Run[] = [
    ...[0, 1, 2, 3, 25].map((amount) => runRecipe(`chaosRoll {amount: ${String(amount)}}`, SFX.chaosRoll.recipe, SFX.chaosRoll.durationMs, { amount })),
    runRecipe("brand {release: true}", SFX.brand.recipe, SFX.brand.durationMs, { release: true }),
    ...Array.from({ length: IMPACT_AMOUNT_CAP }, (_, i) =>
      runRecipe(`clockTick {amount: ${String(i + 1)}}`, SFX.clockTick.recipe, SFX.clockTick.durationMs, { amount: i + 1 }),
    ),
    ...(["book", "pancake", "ai"] as const).flatMap((timbre) => [
      runRecipe(`summon {timbre: ${timbre}, amount: 1}`, SFX.summon.recipe, SFX.summon.durationMs, { timbre, amount: 1 }),
      runRecipe(`spell {timbre: ${timbre}}`, SFX.spell.recipe, SFX.spell.durationMs, { timbre }),
    ]),
  ];

  it("no variant breaks a clause of the contract", () => {
    expect([
      ...variants.flatMap(subsetProblems),
      ...variants.flatMap(lengthProblems),
      ...variants.flatMap(scheduleProblems),
      ...variants.flatMap(stopProblems),
      ...variants.flatMap(wiringProblems),
      ...variants.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("SFX_TIMBRES carries the Book, Pancake and AI families", () => {
    expect(SFX_TIMBRES).toEqual(expect.arrayContaining(["book", "pancake", "ai"]));
  });

  it("a Book, Pancake or AI spell lays its family's texture under the chimes: more than the plain spell", () => {
    const plain = runRecipe("spell {}", SFX.spell.recipe, SFX.spell.durationMs, {});
    for (const timbre of ["book", "pancake", "ai"] as const) {
      const colored = runRecipe(`spell {timbre: ${timbre}}`, SFX.spell.recipe, SFX.spell.durationMs, { timbre });
      expect(colored.made.length, timbre).toBeGreaterThan(plain.made.length);
    }
  });

  it("the AI family's blips play a bit-crushed wavetable: a looped buffer of a few stepped levels", () => {
    const run = runRecipe("summon {timbre: ai}", SFX.summon.recipe, SFX.summon.durationMs, { timbre: "ai" });
    const crushed = run.made.filter((n) => n.kind === "bufferSource" && n.buffer !== null && n.buffer.length < 1000);
    expect(crushed.length, "two blips").toBe(2);
    for (const blip of crushed) {
      expect(blip.loop).toBe(true);
      const levels = new Set(blip.buffer?.channel(0) ?? []);
      expect(levels.size, "stepped to a handful of levels").toBeLessThanOrEqual(7);
      expect(levels.size).toBeGreaterThan(2);
    }
  });

  it("Call to Chaos's roll dings once for each effect named, up to CHAOS_REVEAL_MAX, and lasts longer for each", () => {
    const made = (amount: number): Run => runRecipe(`chaosRoll ${String(amount)}`, SFX.chaosRoll.recipe, SFX.chaosRoll.durationMs, { amount });
    const lengths = [0, 1, 2, 3].map((amount) => returnedSeconds(made(amount)));
    expect([...lengths].sort((a, b) => a - b)).toEqual(lengths);
    expect(new Set(lengths).size).toBe(4);
    // A ding is an FM bell: two oscillators. Each effect named adds one.
    const oscillators = (amount: number): number => made(amount).made.filter((n) => n.kind === "oscillator").length;
    expect(oscillators(1) - oscillators(0)).toBe(2);
    expect(oscillators(3) - oscillators(0)).toBe(2 * CHAOS_REVEAL_MAX);
    expect(oscillators(25), "clamped").toBe(oscillators(CHAOS_REVEAL_MAX));
    expect(returnedSeconds(made(25))).toBe(returnedSeconds(made(CHAOS_REVEAL_MAX)));
  });

  it("a mark lifting is a soft release, not the brand landing", () => {
    const landing = runRecipe("brand {}", SFX.brand.recipe, SFX.brand.durationMs, {});
    const lifting = runRecipe("brand {release: true}", SFX.brand.recipe, SFX.brand.durationMs, { release: true });
    expect(returnedSeconds(lifting)).toBeLessThan(returnedSeconds(landing));
    expect(lifting.made.some((n) => n.kind === "bufferSource"), "no searing hiss").toBe(false);
    expect(landing.made.some((n) => n.kind === "bufferSource")).toBe(true);
  });

  it("the clock's tick grows sharper each second: higher and shorter as amount climbs from 1 to 10", () => {
    const tick = (amount: number): Run => runRecipe(`clockTick ${String(amount)}`, SFX.clockTick.recipe, SFX.clockTick.durationMs, { amount });
    const pitch = (run: Run): number => {
      const set = run.made.find((n) => n.kind === "oscillator")?.param("frequency").events.find((e) => e.method === "setValueAtTime");
      return set?.method === "setValueAtTime" ? set.value : 0;
    };
    const pitches = Array.from({ length: IMPACT_AMOUNT_CAP }, (_, i) => pitch(tick(i + 1)));
    const lengths = Array.from({ length: IMPACT_AMOUNT_CAP }, (_, i) => returnedSeconds(tick(i + 1)));
    for (let i = 1; i < IMPACT_AMOUNT_CAP; i += 1) {
      expect(pitches[i] ?? 0, `amount ${String(i + 1)} is higher`).toBeGreaterThan(pitches[i - 1] ?? Infinity);
      expect(lengths[i] ?? Infinity, `amount ${String(i + 1)} is shorter`).toBeLessThan(lengths[i - 1] ?? 0);
    }
  });
});

describe("R655 a recipe pitched for a card's effect", () => {
  /** `id`'s recipe through `renderSfx` at `pitch`, as the engine plays a card's effect. */
  const pitchedRun = (id: SfxId, pitch: number, params: SfxParams = {}): Run =>
    runRecipe(`${id} ${JSON.stringify(params)} at pitch ${String(pitch)}`, (c, out, at, p) => renderSfx(id, c, out, at, p, pitch), SFX[id].durationMs, params);
  const allProblems = (runs: readonly Run[]): string[] => [
    ...runs.flatMap(subsetProblems),
    ...runs.flatMap(lengthProblems),
    ...runs.flatMap(scheduleProblems),
    ...runs.flatMap(stopProblems),
    ...runs.flatMap(wiringProblems),
    ...runs.flatMap(rampProblems),
  ];
  const detunes = (run: Run): number[] =>
    run.made.filter((n) => n.kind === "oscillator" || n.kind === "biquad").map((n) => n.param("detune").settled());

  it("R655 every recipe keeps the recipe contract at the bank's lowest and highest pitch", () => {
    expect(allProblems(SFX_IDS.flatMap((id) => [pitchedRun(id, 0.25), pitchedRun(id, 4)]))).toEqual([]);
  });

  it("R655 every effect in the shipped bank keeps the contract at its own pitch and params, varied either way", () => {
    const effects = Object.entries(CARD_AUDIO.effects);
    expect(effects.length, "the bank has effects").toBeGreaterThan(0);
    const runs = effects.flatMap(([, effect]) =>
      [1 - EFFECT_PITCH_JITTER, 1 + EFFECT_PITCH_JITTER].map((jitter) => pitchedRun(effect.sfx, effect.pitch * jitter, effect.params ?? {})),
    );
    expect(allProblems(runs)).toEqual([]);
  });

  it("R655 renderSfx detunes every oscillator and filter by the pitch in cents and keeps the recipe's length", () => {
    const plain = pitchedRun("impact", 1, { amount: 8 });
    const up = pitchedRun("impact", 2, { amount: 8 });
    expect(detunes(plain).length).toBeGreaterThan(0);
    expect(new Set(detunes(plain))).toEqual(new Set([0]));
    expect(detunes(up)).toEqual(detunes(plain).map(() => 1200));
    expect(returnedSeconds(up)).toBe(returnedSeconds(plain));
    // The same nodes, at the same frequencies: only the detune differs.
    expect(up.made.map((n) => n.kind)).toEqual(plain.made.map((n) => n.kind));
  });

  it("R655 the crushed wavetable, which has no detune, plays as much faster as the pitch is higher", () => {
    const rate = (run: Run): number[] =>
      run.made.filter((n) => n.kind === "bufferSource" && n.buffer !== null && n.buffer.length < 1000).map((n) => n.param("playbackRate").settled());
    const plain = rate(pitchedRun("summon", 1, { timbre: "ai" }));
    const down = rate(pitchedRun("summon", 0.5, { timbre: "ai" }));
    expect(plain).toHaveLength(2);
    down.forEach((value, i) => expect(value).toBeCloseTo((plain[i] ?? 0) * 0.5, 9));
  });

  it("R655 the pitch is the one run's: a recipe run after a pitched one, or straight from SFX, is not detuned", () => {
    pitchedRun("death", 0.5);
    const after = runRecipe("death after a pitched run", SFX.death.recipe, SFX.death.durationMs, {});
    expect(new Set(detunes(after))).toEqual(new Set([0]));
  });
});

describe("R669 the play sting", () => {
  const stingRun = (params: SfxParams): Run => runRecipe(`sting ${JSON.stringify(params)}`, SFX.sting.recipe, SFX.sting.durationMs, params);

  it("R669 each tier keeps the recipe contract, and a rarer card's sting is longer and fuller", () => {
    const runs = [stingRun({}), stingRun({ tier: "rare" }), stingRun({ tier: "epic" })];
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
    const lengths = runs.map(returnedSeconds);
    expect(lengths[0]).toBeLessThan(lengths[1] ?? 0);
    expect(lengths[1]).toBeLessThan(lengths[2] ?? 0);
    const voices = runs.map((run) => run.made.filter((n) => n.kind === "oscillator").length);
    expect(voices[0]).toBeLessThan(voices[1] ?? 0);
    expect(voices[1]).toBeLessThan(voices[2] ?? 0);
  });

  it("R669 the pan param changes nothing in a recipe: the engine pans", () => {
    const plain = stingRun({ tier: "rare" });
    const panned = stingRun({ tier: "rare", pan: 0.6 });
    expect(panned.made.map((n) => n.kind)).toEqual(plain.made.map((n) => n.kind));
    expect(returnedSeconds(panned)).toBe(returnedSeconds(plain));
  });
});

describe("R3346000 the play impact and the trap snap", () => {
  const TYPES: readonly PlayType[] = ["unit", "spell", "field"];
  const impactRun = (playTier: (typeof PLAY_TIERS_ASCENDING)[number], playType: PlayType): Run =>
    runRecipe(`playImpact ${playTier} ${playType}`, SFX.playImpact.recipe, SFX.playImpact.durationMs, { playTier, playType });
  const runs = [
    ...TYPES.flatMap((type) => PLAY_TIERS_ASCENDING.map((tier) => impactRun(tier, type))),
    runRecipe("playImpact {}", SFX.playImpact.recipe, SFX.playImpact.durationMs, {}),
    runRecipe("trapSnap", SFX.trapSnap.recipe, SFX.trapSnap.durationMs, {}),
  ];

  it("R3346000 every tier of every type, and the trap snap, keep every clause of the recipe contract", () => {
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("R3346000 each type grows with the tier: a longer sound, and from medium up no fewer voices, a boom or sub at the top", () => {
    for (const type of TYPES) {
      const tiers = PLAY_TIERS_ASCENDING.map((tier) => impactRun(tier, type));
      const lengths = tiers.map(returnedSeconds);
      for (let i = 1; i < lengths.length; i += 1) {
        expect(lengths[i], `${type}: ${PLAY_TIERS_ASCENDING[i] ?? ""} outlasts the tier below`).toBeGreaterThan(lengths[i - 1] ?? Infinity);
      }
      // A light Spell's bell (two voices) is dropped at medium for a longer charge.
      const voices = tiers.map((run) => run.made.filter((n) => n.started).length);
      for (let i = 2; i < voices.length; i += 1) {
        expect(voices[i], `${type}: ${PLAY_TIERS_ASCENDING[i] ?? ""} has no fewer voices`).toBeGreaterThanOrEqual(voices[i - 1] ?? Infinity);
      }
      // Heavy booms and a massive Field Spell's sub are voices medium lacks.
      expect(voices[3], `${type}: a massive play has more voices than a medium one`).toBeGreaterThan(voices[1] ?? Infinity);
    }
  });

  it("R3346000 the three types are three different sounds at the same tier", () => {
    for (const tier of PLAY_TIERS_ASCENDING) {
      const shapes = TYPES.map((type) => {
        const run = impactRun(tier, type);
        return JSON.stringify({ kinds: run.made.map((n) => n.kind), length: returnedSeconds(run) });
      });
      expect(new Set(shapes).size, `${tier}: no two types build the same graph`).toBe(TYPES.length);
    }
  });

  it("R3346000 a missing tier or type is a light Unit", () => {
    const plain = runRecipe("playImpact {}", SFX.playImpact.recipe, SFX.playImpact.durationMs, {});
    const light = impactRun("light", "unit");
    expect(plain.made.map((n) => n.kind)).toEqual(light.made.map((n) => n.kind));
    expect(returnedSeconds(plain)).toBe(returnedSeconds(light));
  });

  it("R3346000 gain and pan change nothing in the recipe: the engine trims and pans", () => {
    const plain = impactRun("heavy", "spell");
    const trimmed = runRecipe("trimmed", SFX.playImpact.recipe, SFX.playImpact.durationMs, { playTier: "heavy", playType: "spell", gain: 0.6, pan: 0.5 });
    expect(trimmed.made.map((n) => n.kind)).toEqual(plain.made.map((n) => n.kind));
    expect(returnedSeconds(trimmed)).toBe(returnedSeconds(plain));
  });

  it("R3346000 every tier of every type fits the 500 ms row", () => {
    for (const run of runs) expect(returnedSeconds(run), run.label).toBeLessThanOrEqual(SFX.playImpact.durationMs / 1000);
  });
});

describe("R1345 MN03's fourteen emoji sounds", () => {
  const NEW_EMOJI: readonly SfxId[] = [
    "emoteWave", "emoteClap", "emoteThumbsUp", "emoteFacepalm", "emoteShrug", "emoteThinking", "emoteHeart",
    "emoteFire", "emoteSkull", "emoteSweat", "emoteCool", "emoteGasp", "emoteSalute", "emoteParty",
  ];
  const runs = NEW_EMOJI.map((id) => runRecipe(id, SFX[id].recipe, SFX[id].durationMs, {}));

  it("R1345 each keeps every clause of the recipe contract", () => {
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("R1345 each is a sound of its own: no two build the same graph", () => {
    const shapes = runs.map((run) =>
      JSON.stringify([
        run.made.map((node) => node.kind),
        run.paramEvents.map(({ event }) => [event.method, "value" in event ? event.value : null]),
      ]),
    );
    expect(new Set(shapes).size).toBe(NEW_EMOJI.length);
  });

  it("R1345 each is a short reaction, a second at most, at the five's level in the mix", () => {
    for (const id of NEW_EMOJI) {
      expect(SFX[id].durationMs, id).toBeLessThanOrEqual(1000);
      expect(SFX[id].gain, id).toBe(SFX.emoteSob.gain);
    }
  });
});

describe("R10041003 the collected emotes' sounds", () => {
  const COLLECTED = COLLECTED_EMOTE_IDS.map((emote) => ({ id: EMOJI_SFX[emote], chase: chaseRarityOf(emote) !== null }));
  const runs = COLLECTED.map(({ id }) => runRecipe(id, SFX[id].recipe, SFX[id].durationMs, {}));

  it("R10041003 each keeps every clause of the recipe contract and is a sound of its own", () => {
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
    const shapes = runs.map((run) =>
      JSON.stringify([
        run.made.map((node) => node.kind),
        run.paramEvents.map(({ event }) => [event.method, "value" in event ? event.value : null]),
      ]),
    );
    expect(new Set(shapes).size).toBe(COLLECTED.length);
  });

  it("R10041003 an Epic one is a second at most, a Legendary or Mythic one longer but within its sticker's show", () => {
    for (const { id, chase } of COLLECTED) {
      expect(SFX[id].durationMs > 1000, id).toBe(chase);
      expect(SFX[id].durationMs, id).toBeLessThanOrEqual(EMOTE_EMOJI_MS);
      expect(SFX[id].gain, id).toBe(SFX.emoteSob.gain);
    }
  });
});

describe("#1954 the playmat taps", () => {
  const NEW_TAPS: readonly SfxId[] = ["tapWood", "tapFelt", "tapStone", "tapNeon", "tapParchment", "tapAstral"];

  it("#1954 every clause of the recipe contract holds at each variant and build", () => {
    const runs: Run[] = [];
    for (const id of NEW_TAPS) {
      for (const sandVariant of [0, 1, 2, 3]) {
        for (const sandBuild of [1, 6]) {
          for (const variation of [0, 1]) {
            runs.push(
              runRecipe(`${id} ${JSON.stringify({ sandVariant, sandBuild, variation })}`, SFX[id].recipe, SFX[id].durationMs, {
                sandVariant,
                sandBuild,
                variation,
              }),
            );
          }
        }
      }
    }
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("#1954 no two build the same graph", () => {
    const shapes = NEW_TAPS.map((id) => {
      const run = runRecipe(id, SFX[id].recipe, SFX[id].durationMs, {});
      return JSON.stringify([
        run.made.map((node) => node.kind),
        run.paramEvents.map(({ event }) => [event.method, "value" in event ? event.value : null]),
      ]);
    });
    expect(new Set(shapes).size).toBe(NEW_TAPS.length);
  });

  it("#1954 each is as short and as quiet as sand", () => {
    for (const id of NEW_TAPS) {
      expect(SFX[id].durationMs, id).toBeLessThanOrEqual(SFX.sand.durationMs);
      expect(SFX[id].gain, id).toBe(SFX.sand.gain);
    }
  });

  it("#1954 variation, variant and build each change the graph", () => {
    const shapeOf = (params: SfxParams): string =>
      JSON.stringify(
        runRecipe("tap", SFX.tapWood.recipe, SFX.tapWood.durationMs, params).paramEvents.map(({ event }) => [
          event.method,
          "value" in event ? event.value : null,
        ]),
      );
    const base = { sandVariant: 1, sandBuild: 2, variation: 0.5 };
    expect(shapeOf({ ...base, variation: 0.9 })).not.toBe(shapeOf({ ...base, variation: 0.1 }));
    expect(shapeOf({ ...base, sandVariant: 3 })).not.toBe(shapeOf({ ...base, sandVariant: 0 }));
    expect(shapeOf({ ...base, sandBuild: 6 })).not.toBe(shapeOf({ ...base, sandBuild: 1 }));
  });
});

describe("R3338000 the Terminus organ", () => {
  const organRun = (params: SfxParams): Run => runRecipe(`organ ${JSON.stringify(params)}`, SFX.organ.recipe, SFX.organ.durationMs, params);
  /** Every pipe's pitch, lowest first. */
  const pitches = (run: Run): number[] =>
    run.made
      .filter((n) => n.kind === "oscillator")
      .map((n) => n.param("frequency").settled())
      .sort((a, b) => a - b);
  const ROOTS = 9;

  it("R3338000 every root, and an amount out of range, keeps every clause of the recipe contract", () => {
    const runs = [
      ...Array.from({ length: ROOTS }, (_, i) => organRun({ amount: i + 1 })),
      ...[0, -4, 2.4, ROOTS + 1, Number.NaN].map((amount) => organRun({ amount })),
    ];
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);
  });

  it("R3338000 each amount from 1 to 9 is a minor triad on a root of its own, each tone sine pipes at 1 to 4 times its pitch", () => {
    const roots: number[] = [];
    for (let amount = 1; amount <= ROOTS; amount += 1) {
      const run = organRun({ amount });
      const pipes = run.made.filter((n) => n.kind === "oscillator");
      expect(pipes, `amount ${String(amount)}`).toHaveLength(12);
      expect(new Set(pipes.map((n) => n.type)), `amount ${String(amount)}`).toEqual(new Set(["sine"]));
      const heard = pitches(run);
      const root = heard[0] ?? 0;
      // The root, its minor third and its fifth (0, 3 and 7 semitones up), each at harmonics 1 to 4.
      const triad = [0, 3, 7].flatMap((semitones) => [1, 2, 3, 4].map((harmonic) => root * 2 ** (semitones / 12) * harmonic)).sort((a, b) => a - b);
      heard.forEach((hz, i) => expect(hz, `amount ${String(amount)} pipe ${String(i)}`).toBeCloseTo(triad[i] ?? 0, 1));
      roots.push(root);
    }
    expect(new Set(roots).size).toBe(ROOTS);
  });

  it("R3338000 an amount outside 1 to 9 clamps to the nearest root, and no amount plays the first", () => {
    const first = pitches(organRun({ amount: 1 }));
    const last = pitches(organRun({ amount: ROOTS }));
    for (const amount of [undefined, 0, -4, Number.NaN]) expect(pitches(organRun(amount === undefined ? {} : { amount })), String(amount)).toEqual(first);
    for (const amount of [ROOTS + 1, 25, Number.POSITIVE_INFINITY]) expect(pitches(organRun({ amount })), String(amount)).toEqual(last);
  });

  it("R3338000 the organ swells in over 0.25 s, holds 1.6 s and is let go within its durationMs", () => {
    const run = organRun({ amount: 5 });
    // The one envelope every pipe feeds, the gain wired into out.
    const wind = run.made.filter((n) => n.kind === "gain" && n.connections.includes(run.out));
    expect(wind).toHaveLength(1);
    const events = wind[0]?.param("gain").events ?? [];
    expect(events.map((e) => e.method)).toEqual(["setValueAtTime", "linearRampToValueAtTime", "linearRampToValueAtTime", "exponentialRampToValueAtTime"]);
    const [silent, swelled, held, released] = events.flatMap((e) => ("time" in e && "value" in e ? [e] : []));
    expect(silent?.value).toBe(0);
    expect(silent?.time).toBeCloseTo(AT, 9);
    expect(swelled?.time).toBeCloseTo(AT + 0.25, 9);
    expect(held?.time).toBeCloseTo(AT + 0.25 + 1.6, 9);
    expect(held?.value, "a level hold").toBe(swelled?.value);
    expect(released?.time ?? Infinity).toBeLessThanOrEqual(AT + SFX.organ.durationMs / 1000 + EPS);
    expect(returnedSeconds(run)).toBeLessThanOrEqual(SFX.organ.durationMs / 1000);
  });
});

describe("R3334000 the Starship's moments", () => {
  /** The design's gain column for the ten, in the SfxId union's order. */
  const STARSHIP_GAIN = {
    starshipDock: 0.8,
    starshipIgnite: 0.8,
    starshipRoar: 0.9,
    starshipBeam: 0.6,
    starshipRepeater: 0.6,
    starshipCannon: 0.85,
    starshipFlak: 0.7,
    starshipLauncher: 0.6,
    starshipRam: 0.85,
    starshipWreck: 0.85,
  } as const satisfies Partial<Record<SfxId, number>>;
  const IDS = Object.keys(STARSHIP_GAIN) as (keyof typeof STARSHIP_GAIN)[];
  const SHIP_SIZE_MAX = 8;
  const starshipRun = (id: SfxId, params: SfxParams): Run => runRecipe(`${id} ${JSON.stringify(params)}`, SFX[id].recipe, SFX[id].durationMs, params);
  /** The dock's hum: its one triangle, the pitch it holds. */
  const hum = (amount: number): number =>
    starshipRun("starshipDock", { amount }).made.find((n) => n.kind === "oscillator" && n.type === "triangle")?.param("frequency").settled() ?? 0;

  it("R3334000 ten sounds keep the contract and differ", () => {
    expect(IDS).toHaveLength(10);
    // Registered as one run in the union's order, wherever later sounds join it.
    const first = UNION_ORDER.indexOf(IDS[0] ?? "starshipDock");
    expect(UNION_ORDER.slice(first, first + IDS.length)).toEqual(IDS);
    const runs: Run[] = [];
    for (const id of IDS) {
      expect(SFX[id].durationMs, id).toBe(DURATION_MS[id]);
      expect(SFX[id].gain, id).toBe(STARSHIP_GAIN[id]);
      for (const params of [...PARAM_SETS, { amount: SHIP_SIZE_MAX }, { amount: Number.NaN }, { pan: -0.6 }]) runs.push(starshipRun(id, params));
    }
    // Every count of pieces a dock may name, and past it.
    for (let amount = 0; amount <= SHIP_SIZE_MAX + 1; amount += 1) runs.push(starshipRun("starshipDock", { amount }));
    expect([
      ...runs.flatMap(subsetProblems),
      ...runs.flatMap(lengthProblems),
      ...runs.flatMap(scheduleProblems),
      ...runs.flatMap(stopProblems),
      ...runs.flatMap(wiringProblems),
      ...runs.flatMap(rampProblems),
    ]).toEqual([]);

    // Each is a sound of its own: no two build the same graph.
    const shapes = IDS.map((id) => {
      const run = starshipRun(id, {});
      return JSON.stringify([run.made.map((node) => node.kind), run.paramEvents.map(({ event }) => [event.method, "value" in event ? event.value : null])]);
    });
    expect(new Set(shapes).size).toBe(IDS.length);

    // The dock's hum rises with the ship's pieces, a step for each, held past the largest.
    expect(hum(SHIP_SIZE_MAX)).toBeGreaterThan(hum(1));
    const hums = Array.from({ length: SHIP_SIZE_MAX }, (_, i) => hum(i + 1));
    for (let i = 1; i < SHIP_SIZE_MAX; i += 1) expect(hums[i] ?? 0, `${String(i + 1)} pieces hum higher`).toBeGreaterThan(hums[i - 1] ?? Infinity);
    expect(hum(SHIP_SIZE_MAX + 4)).toBe(hum(SHIP_SIZE_MAX));
    expect(hum(0)).toBe(hum(1));
    expect(hum(Number.NaN)).toBe(hum(1));
  });
});

describe("R3337003 each Anomaly's sting", () => {
  /** `code`'s sting through `renderSfx` at `pitch`, as the engine plays it. */
  const stingOf = (code: AnomalyCode, pitch = 1): Run =>
    runRecipe(
      `anomaly ${code} at pitch ${String(pitch)}`,
      (c, out, at, p) => renderSfx("anomaly", c, out, at, p, pitch),
      SFX.anomaly.durationMs,
      { anomaly: code },
    );
  const problems = (runs: readonly Run[]): string[] => [
    ...runs.flatMap(subsetProblems),
    ...runs.flatMap(lengthProblems),
    ...runs.flatMap(scheduleProblems),
    ...runs.flatMap(stopProblems),
    ...runs.flatMap(wiringProblems),
    ...runs.flatMap(rampProblems),
  ];
  const shapeOf = (run: Run): string =>
    JSON.stringify([
      run.made.map((node) => [node.kind, node.type]),
      run.paramEvents.map(({ event }) => [event.method, "value" in event ? event.value : null]),
    ]);
  const plainWhoosh = (): string => shapeOf(runRecipe("whoosh", SFX.whoosh.recipe, SFX.whoosh.durationMs, {}));
  /** Every frequency the run's oscillators are set to or glide to. */
  const pitchesOf = (run: Run): number[] =>
    run.made
      .filter((node) => node.kind === "oscillator")
      .flatMap((node) =>
        node.param("frequency").events.flatMap((e) => (e.method === "setValueAtTime" || e.method === "exponentialRampToValueAtTime" ? [e.value] : [])),
      );

  it("R3337003 every code keeps every clause of the recipe contract, as written and at the bank's lowest and highest pitch", () => {
    expect(problems(ANOMALY_CODES.flatMap((code) => [stingOf(code), stingOf(code, 0.25), stingOf(code, 4)]))).toEqual([]);
  });

  it("R3337003 no two codes build the same graph, and none is the plain whoosh", () => {
    const shapes = ANOMALY_CODES.map((code) => shapeOf(stingOf(code)));
    expect(new Set(shapes).size).toBe(ANOMALY_CODES.length);
    expect(shapes).not.toContain(plainWhoosh());
  });

  it("R3337003 with no code, or one this build does not know, it plays the plain whoosh and never throws", () => {
    for (const params of [{}, { anomaly: "ZZ" }, { anomaly: "wh" }] as unknown as SfxParams[]) {
      const run = runRecipe(`anomaly ${JSON.stringify(params)}`, SFX.anomaly.recipe, SFX.anomaly.durationMs, params);
      expect(run.threw, JSON.stringify(params)).toBeNull();
      expect(shapeOf(run), JSON.stringify(params)).toBe(plainWhoosh());
    }
  });

  it("R3337003 each sounds what its board is: the Wormhole's sweep, the rocks' rumble, the bell, the buzz and the chimes", () => {
    const pitches = (code: AnomalyCode): number[] => pitchesOf(stingOf(code));
    expect(pitches("WH")).toEqual(expect.arrayContaining([55, 110]));
    expect(pitches("MT")).toContain(98);
    expect(pitches("FO")).toEqual(expect.arrayContaining([523, 784]));
    expect(pitches("AN")).toContain(880);
    expect(pitches("AA")).toContain(660);
    for (const code of ["AL", "AT", "AN", "AA"] as const) {
      const run = stingOf(code);
      expect(run.made.some((node) => node.kind === "bufferSource"), `${code} rumbles on noise`).toBe(true);
      expect(run.made.some((node) => node.kind === "biquad" && node.type === "lowpass"), `${code} low-passes it`).toBe(true);
    }
    expect(stingOf("DH").made.some((node) => node.kind === "oscillator" && node.type === "sawtooth"), "the drones buzz").toBe(true);
  });
});

describe("#5190 the spell verb recipes keep the contract", () => {
  const VERB_IDS: SfxId[] = UNION_ORDER.slice(UNION_ORDER.indexOf("elementWindUp"));
  const ELEMENT_IDS: SfxId[] = ["elementWindUp", "elementBolt", "elementTail"];
  const runOf = (id: SfxId, params: SfxParams): Run => runRecipe(`${id} ${JSON.stringify(params)}`, SFX[id].recipe, SFX[id].durationMs, params);
  const problems = (run: Run): string[] => [
    ...subsetProblems(run),
    ...lengthProblems(run),
    ...scheduleProblems(run),
    ...stopProblems(run),
    ...wiringProblems(run),
    ...rampProblems(run),
  ];
  const everyElement = ELEMENT_IDS.flatMap((id) => SFX_ELEMENTS.map((element) => runOf(id, { element })));
  const everyParam = VERB_IDS.flatMap((id) => [{}, { amount: 1 }, { amount: 25 }, { mine: true }].map((p) => runOf(id, p)));

  it("#5190 the nine recipes are the last of the union, and no more than a dozen were added", () => {
    expect(VERB_IDS).toHaveLength(9);
  });

  it("#5190 every recipe keeps B14's clauses with {}, {amount: 1}, {amount: 25} and {mine: true}", () => {
    expect(everyParam.flatMap(problems)).toEqual([]);
  });

  it("#5190 the element recipes keep B14's clauses as each of the eight elements", () => {
    expect(everyElement).toHaveLength(ELEMENT_IDS.length * SFX_ELEMENTS.length);
    expect(everyElement.flatMap(problems)).toEqual([]);
  });

  it("#5190 SFX_ELEMENTS lists the eight elements", () => {
    expect([...SFX_ELEMENTS]).toEqual(["fire", "frost", "lightning", "arcane", "shadow", "poison", "holy", "physical"]);
  });

  it.each(ELEMENT_IDS)("#5190 %s builds a different graph for each element", (id) => {
    const signature = (element: SfxParams["element"]): string => {
      const made = runOf(id, { element }).made;
      const first = made.find((node) => node.kind === "oscillator");
      const event = first?.params.get("frequency")?.events[0];
      const hz = event !== undefined && event.method !== "cancelScheduledValues" ? event.value : undefined;
      return `${made.map((node) => node.kind).join(",")} ${String(hz)}`;
    };
    const signatures = SFX_ELEMENTS.map(signature);
    expect(new Set(signatures).size, signatures.join("\n")).toBe(SFX_ELEMENTS.length);
  });

  it("#5190 no element is no different from physical", () => {
    for (const id of ELEMENT_IDS) {
      expect(runOf(id, {}).made.map((n) => n.kind), id).toEqual(runOf(id, { element: "physical" }).made.map((n) => n.kind));
    }
  });

  it.each(["windUp", "elementWindUp", "sparkleTail"] as const)("#5190 %s builds with amount: longer or more nodes", (id) => {
    const small = runOf(id, { amount: 1 });
    const large = runOf(id, { amount: 10 });
    expect(returnedSeconds(large) > returnedSeconds(small) || large.made.length > small.made.length).toBe(true);
  });
});
