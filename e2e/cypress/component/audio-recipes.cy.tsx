// B15 and B16 render SFX in real offline Chrome, not jsdom's schedule-only fake.
// B57 measures SFX through the real mix against decoded voice lines.
// `sfx.ts` remains independently importable, and every B14 parameter render is bounded by `durationMs`.
// R506: #21 Hinder and #27 Blood Ridden Glowy Jelly Bean have conspicuous mana-crack effects.
// Run with:
//   E2E_COMPONENT_PORT=5282 pnpm --dir e2e exec cypress run --component --browser chrome \
//     --spec cypress/component/audio-recipes.cy.tsx

import { PLAY_TIERS_ASCENDING } from "../../../apps/web/src/game/damageFeel.ts";
import { buildMix } from "../../../apps/web/src/audio/mix.ts";
import { DEFAULT_AUDIO_SETTINGS } from "../../../apps/web/src/audio/settings.ts";
import { SFX, SFX_IDS, SFX_TIMBRES, type SfxRecipe } from "../../../apps/web/src/audio/sfx.ts";
import { loadSoundTables, type SoundTables } from "../../../apps/web/src/audio/soundTablesLoader.ts";
import type { CardAudioTable } from "../../../apps/web/src/audio/types.ts";
import { lineFor } from "../../../apps/web/src/audio/voiceData.ts";
import { ANOMALY_CODES } from "../../../apps/web/src/cards/anomalies.ts";

type SfxId = (typeof SFX_IDS)[number];
type SfxParams = Parameters<SfxRecipe>[3];

const SAMPLE_RATE = 44_100;
/** Render past `durationMs` to measure tails. */
const TAIL_S = 0.25;
const RENDER_TIMEOUT_MS = 30_000;

const MIN_PEAK = 0.01;
const MAX_PEAK = 1.0;
const SILENT = 0.001;
const RMS_TOLERANCE = 0.01;

/** The `SfxId` union order, checked against `SFX_IDS`. */
const EXPECTED_IDS = [
  "draw", "play", "summon", "attack", "impact", "shieldShatter", "heal", "buff", "debuff",
  "death", "burn", "trapSet", "trapSting", "spell", "mana", "turnStart", "victory",
  "defeat", "uiClick", "uiHover", "whoosh", "radiant", "lock", "poof", "sand", "endTurn", "notify", "drain",
  "cancel", "entrance", "fatigue", "refuse",
  "manaCrack", "bloodDrain", "goldBurst", "castOnDraw", "chaosRoll", "brand", "heartbeat", "clockTick",
  "emoteSob", "emoteYawn", "emoteLaugh", "emoteAngry", "emoteWahWah",
  "sting",
  "armorClank", "armorRing", "overkill", "crumble", "unlock", "steal", "give", "counterspell", "bleat", "fuse",
  "degrade", "upgrade",
  "emoteWave", "emoteClap", "emoteThumbsUp", "emoteFacepalm", "emoteShrug", "emoteThinking", "emoteHeart",
  "emoteFire", "emoteSkull", "emoteSweat", "emoteCool", "emoteGasp", "emoteSalute", "emoteParty",
  // R10041003: the collected emotes.
  "emotePopcorn", "emoteCoffee", "emoteDice", "emoteMindBlown", "emoteClover", "emoteMelting",
  "emoteSnail", "emoteVanillaNod", "emoteGaryWink", "emoteTimmyDash", "emoteDfenderBlock", "emoteShredderBeep",
  "emoteCrown", "emoteTreasure", "emoteFelinorsPurr", "emoteSilasJuggle", "emoteFienderPounce", "emoteWagtoggleRoar",
  "emoteBigMaxBoom", "emoteTyrantGlare", "emoteStarshipLaunch", "emoteDoomsayerDoom", "emoteVoidStare", "emoteYilegptThink",
  "tapWood", "tapFelt", "tapStone", "tapNeon", "tapParchment", "tapAstral",
  // #3347: cards that move like cards.
  "pickUp", "dragOver", "drop", "returnToHand", "deal", "riffle",
  "horn", "domeFlare", "bayDoor", "reactorPulse", "deckShear",
  "organ",
  "anomaly",
  "playImpact", "trapSnap",
  // R3342000: the tile aura bell.
  "auraTouch",
  "starshipDock", "starshipIgnite", "starshipRoar", "starshipBeam", "starshipRepeater", "starshipCannon",
  "starshipFlak", "starshipLauncher", "starshipRam", "starshipWreck",
  // R3400001: Meditative+'s and Training Grounds' signatures.
  "inkSummit", "plowHeave", "cursorTear", "seanceChant", "slateRap", "diceGong", "timberLash", "pencilArpeggio",
  // R3402001: the ten Core signatures.
  "silasScratch", "crucibleChoir", "hatchWeld", "pocketZip", "stadiumCheer", "jackpotReels", "pawnWaltz",
  "wishWind", "heroicFanfare", "forgeAnvil",
  // R3407001: Stinkyscape's signatures.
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
] as const;

const DURATION_MS: Readonly<Record<(typeof EXPECTED_IDS)[number], number>> = {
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
  // R506 variants.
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
  // R669: sting by rarity.
  sting: 800,
  // MN05: Armor and niche moments (R1363, R1364, R1365, R1366).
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
  // MN03 emotes (R1345).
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
  // R3338000: the Terminus set pieces' organ.
  organ: 2000,
  // R3337003: an Anomaly's sting, one voice per board.
  anomaly: 1200,
  // R3346000: a play's cost impact and a firing trap's snap.
  playImpact: 500,
  trapSnap: 200,
  // R3342000: the tile aura bell.
  auraTouch: 200,
  // R3334000–R3334003: the Starship's moments.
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
  // R3402001: the ten Core signatures.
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
  // R3407001: Stinkyscape's signatures.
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
  // R5573000.
  packCharge: 150,
  // R5571000.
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

/** B14 parameter sets used here too. */
const PARAM_SETS: readonly { label: string; params: SfxParams }[] = [
  { label: "{}", params: {} },
  { label: "{amount: 1}", params: { amount: 1 } },
  { label: "{amount: 25}", params: { amount: 25 } },
  { label: "{mine: true}", params: { mine: true } },
];

type Render = { label: string; samples: Float32Array };

async function render(id: SfxId, params: SfxParams): Promise<Float32Array> {
  const seconds = SFX[id].durationMs / 1000 + TAIL_S;
  const ctx = new OfflineAudioContext(1, Math.round(SAMPLE_RATE * seconds), SAMPLE_RATE);
  const out = ctx.createGain();
  out.gain.value = 1;
  out.connect(ctx.destination);
  SFX[id].recipe(ctx, out, 0, params);
  const buffer = await ctx.startRendering();
  return buffer.getChannelData(0);
}

function nonFiniteCount(samples: Float32Array): number {
  let count = 0;
  for (const sample of samples) if (!Number.isFinite(sample)) count += 1;
  return count;
}

function peak(samples: Float32Array, from = 0): number {
  let max = 0;
  for (let index = from; index < samples.length; index += 1) {
    const magnitude = Math.abs(samples[index] ?? 0);
    if (magnitude > max) max = magnitude;
  }
  return max;
}

function rms(samples: Float32Array): number {
  let sum = 0;
  for (const sample of samples) sum += sample * sample;
  return Math.sqrt(sum / samples.length);
}

describe("polish 2 — SFX recipes rendered by a real browser", () => {
  it("B15 renders every SfxId, each with a recipe and the Surface's durationMs", () => {
    expect([...SFX_IDS], "SFX_IDS, in the order of the SfxId union").to.deep.eq([...EXPECTED_IDS]);
    for (const id of EXPECTED_IDS) {
      const spec = SFX[id];
      expect(spec, `SFX.${id}`).to.be.an("object");
      expect(spec.recipe, `SFX.${id}.recipe`).to.be.a("function");
      expect(spec.durationMs, `SFX.${id}.durationMs`).to.eq(DURATION_MS[id]);
    }
  });

  for (const id of EXPECTED_IDS) {
    it(`B15 ${id}: finite samples, peak within [${MIN_PEAK}, ${MAX_PEAK}], silent after durationMs`, () => {
      const durationMs = DURATION_MS[id];
      const tailFrom = Math.ceil((SAMPLE_RATE * durationMs) / 1000);
      const renders: Promise<Render[]> = Promise.all(
        PARAM_SETS.map(async ({ label, params }) => ({ label, samples: await render(id, params) })),
      );

      cy.wrap<Promise<Render[]>, Render[]>(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then((results) => {
        expect(results, `${id}: one render per params set`).to.have.length(PARAM_SETS.length);
        for (const { label, samples } of results) {
          const where = `${id} ${label}`;
          expect(samples.length, `${where}: rendered past durationMs`).to.be.greaterThan(tailFrom);
          expect(nonFiniteCount(samples), `${where}: every sample is finite`).to.eq(0);
          const loudest = peak(samples);
          expect(loudest, `${where}: peak is audible`).to.be.at.least(MIN_PEAK);
          expect(loudest, `${where}: peak never clips`).to.be.at.most(MAX_PEAK);
          expect(peak(samples, tailFrom), `${where}: silent after ${durationMs} ms`).to.be.below(SILENT);
        }
      });
    });
  }

  it("B15 every card family's summon and spell, the Mythic entrance and R506's variants: finite, unclipped, silent after durationMs", () => {
    const cases: { id: SfxId; params: SfxParams }[] = [
      ...SFX_TIMBRES.flatMap((timbre): { id: SfxId; params: SfxParams }[] => [
        { id: "summon", params: { timbre } },
        { id: "summon", params: { amount: 25, timbre } },
        { id: "spell", params: { timbre } },
      ]),
      { id: "entrance", params: { mythic: true } },
      // R3346000: a play's impact at every cost tier, in each type's colour.
      ...PLAY_TIERS_ASCENDING.flatMap((playTier): { id: SfxId; params: SfxParams }[] =>
        (["unit", "spell", "field"] as const).map((playType) => ({ id: "playImpact", params: { playTier, playType } })),
      ),
      // R506 variants outside PARAM_SETS.
      { id: "chaosRoll", params: { amount: 3 } },
      { id: "brand", params: { release: true } },
      { id: "clockTick", params: { amount: 10 } },
      // R3337003: each Anomaly's own sting.
      ...ANOMALY_CODES.map((anomaly): { id: SfxId; params: SfxParams } => ({ id: "anomaly", params: { anomaly } })),
    ];
    const renders = Promise.all(cases.map(async ({ id, params }) => ({ id, params, samples: await render(id, params) })));
    cy.wrap(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then((results) => {
      for (const { id, params, samples } of results as { id: SfxId; params: SfxParams; samples: Float32Array }[]) {
        const where = `${id} ${JSON.stringify(params)}`;
        const tailFrom = Math.ceil((SAMPLE_RATE * DURATION_MS[id]) / 1000);
        expect(nonFiniteCount(samples), `${where}: every sample is finite`).to.eq(0);
        expect(peak(samples), `${where}: peak is audible`).to.be.at.least(MIN_PEAK);
        expect(peak(samples), `${where}: peak never clips`).to.be.at.most(MAX_PEAK);
        expect(peak(samples, tailFrom), `${where}: silent after durationMs`).to.be.below(SILENT);
      }
    });
  });

  it("B16 impact RMS strictly increases across amount 1, 4 and 10", () => {
    const amounts = [1, 4, 10] as const;
    const renders = Promise.all(amounts.map((amount) => render("impact", { amount })));

    cy.wrap<Promise<Float32Array[]>, Float32Array[]>(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then((results) => {
      const [one, four, ten] = results.map((samples) => rms(samples));
      expect(one, "impact {amount: 1} is audible").to.be.greaterThan(0);
      expect(four, "impact {amount: 4} is louder than {amount: 1}").to.be.greaterThan(one ?? Infinity);
      expect(ten, "impact {amount: 10} is louder than {amount: 4}").to.be.greaterThan(four ?? Infinity);
    });
  });

  it("B16 impact at amount 25 renders the RMS of amount 10 within 1% (IMPACT_AMOUNT_CAP)", () => {
    const renders = Promise.all([render("impact", { amount: 10 }), render("impact", { amount: 25 })]);

    type Pair = [Float32Array, Float32Array];
    cy.wrap<Promise<Pair>, Pair>(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then(([atCap, beyondCap]) => {
      const cap = rms(atCap);
      const beyond = rms(beyondCap);
      expect(cap, "impact {amount: 10} is audible").to.be.greaterThan(0);
      expect(Math.abs(beyond - cap) / cap, `RMS ${beyond} at 25 vs ${cap} at 10`).to.be.at.most(RMS_TOLERANCE);
    });
  });
});

/** Dialogue reference across five personas. */
const REFERENCE_LINES = ["core-013-play", "core-011-play", "core-005-cast", "core-081-play", "core-009-death"] as const;
const MIX_LEAD_S = 0.01;
const MIX_TAIL_S = 0.3;
/** Active RMS excludes low-tail windows. */
const WINDOW_S = 0.01;
const GATE = 100; // power ratio: 20 dB

type Level = { activeDb: number; peak: number };

function level(samples: Float32Array): Level {
  const win = Math.round(SAMPLE_RATE * WINDOW_S);
  const powers: number[] = [];
  let loudest = 0;
  for (let i = 0; i + win <= samples.length; i += win) {
    let sum = 0;
    for (let j = i; j < i + win; j += 1) {
      const x = samples[j] ?? 0;
      sum += x * x;
      loudest = Math.max(loudest, Math.abs(x));
    }
    powers.push(sum / win);
  }
  const top = Math.max(...powers);
  const kept = powers.filter((p) => p >= top / GATE);
  const mean = kept.reduce((a, b) => a + b, 0) / kept.length;
  return { activeDb: 10 * Math.log10(mean), peak: loudest };
}

type Cue = { id: SfxId; params: SfxParams; at?: number };

async function renderMix(cues: readonly Cue[], lines: readonly { buffer: AudioBuffer; gain: number; at: number }[] = []): Promise<Float32Array> {
  const ends = [
    ...cues.map((c) => (c.at ?? 0) + SFX[c.id].durationMs / 1000),
    ...lines.map((l) => l.at + l.buffer.duration),
  ];
  const ctx = new OfflineAudioContext(1, Math.round(SAMPLE_RATE * (MIX_LEAD_S + Math.max(...ends) + MIX_TAIL_S)), SAMPLE_RATE);
  const mix = buildMix(ctx, DEFAULT_AUDIO_SETTINGS);
  for (const cue of cues) {
    const gain = ctx.createGain();
    gain.gain.value = SFX[cue.id].gain;
    gain.connect(mix.sfx);
    SFX[cue.id].recipe(ctx, gain, MIX_LEAD_S + (cue.at ?? 0), cue.params);
  }
  for (const line of lines) {
    const source = ctx.createBufferSource();
    source.buffer = line.buffer;
    const trim = ctx.createGain();
    trim.gain.value = line.gain;
    source.connect(trim);
    trim.connect(mix.voice);
    source.start(MIX_LEAD_S + line.at);
  }
  return (await ctx.startRendering()).getChannelData(0);
}

/**
 * #4270: the card audio table, loaded in B57's `before`: the tables parse against the module's
 * catalog (#4215), which loads only in the support file's `before`, so a static import throws.
 */
let cardAudio: CardAudioTable | null = null;

function personaGain(key: string): number {
  if (cardAudio === null) throw new Error("the sound tables are not loaded");
  const at = key.lastIndexOf("-");
  const line = key.slice(at + 1) as Parameters<typeof lineFor>[2];
  return lineFor(cardAudio, key.slice(0, at), line)?.persona.gain ?? 1;
}

async function decode(b64: string): Promise<AudioBuffer> {
  const text = atob(b64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i += 1) bytes[i] = text.charCodeAt(i);
  return new OfflineAudioContext(1, SAMPLE_RATE, SAMPLE_RATE).decodeAudioData(bytes.buffer);
}

const LOUD: readonly Cue[] = [
  { id: "impact", params: { amount: 10 } },
  { id: "death", params: {} },
  { id: "trapSting", params: {} },
  { id: "turnStart", params: { mine: true } },
  { id: "defeat", params: {} },
  { id: "drain", params: { amount: 10 } },
  { id: "summon", params: { amount: 14 } },
  { id: "entrance", params: {} },
  { id: "entrance", params: { mythic: true } },
  // R506: Hinder's mana crack is a big moment.
  { id: "manaCrack", params: {} },
];
const LOUD_BAND = [-5, 1] as const;
const ROUTINE: readonly Cue[] = [
  ...(["draw", "play", "summon", "attack", "shieldShatter", "heal", "buff", "debuff", "burn", "trapSet", "spell", "whoosh", "radiant", "lock", "poof", "notify", "cancel", "fatigue", "refuse"] as const).map(
    (id): Cue => ({ id, params: {} }),
  ),
  { id: "mana", params: { mine: true } },
  { id: "impact", params: { amount: 1 } },
  { id: "drain", params: { amount: 1 } },
  ...(["bloodDrain", "goldBurst", "castOnDraw", "chaosRoll", "brand", "heartbeat"] as const).map((id): Cue => ({ id, params: {} })),
  { id: "chaosRoll", params: { amount: 3 } },
  { id: "clockTick", params: { amount: 1 } },
  { id: "clockTick", params: { amount: 10 } },
  { id: "sting", params: {} },
  { id: "sting", params: { tier: "rare" } },
  { id: "sting", params: { tier: "epic" } },
  ...(["armorClank", "armorRing", "overkill", "crumble", "unlock", "steal", "give", "counterspell", "bleat", "fuse", "degrade", "upgrade"] as const).map(
    (id): Cue => ({ id, params: {} }),
  ),
  // R3400001: the signatures, each a card's own moment at a routine level.
  ...(["inkSummit", "plowHeave", "cursorTear", "seanceChant", "slateRap", "diceGong", "timberLash", "pencilArpeggio"] as const).map((id): Cue => ({ id, params: {} })),
  // R3402001: the ten Core signatures.
  ...(["silasScratch", "crucibleChoir", "hatchWeld", "pocketZip", "stadiumCheer", "jackpotReels", "pawnWaltz", "wishWind", "heroicFanfare", "forgeAnvil"] as const).map(
    (id): Cue => ({ id, params: {} }),
  ),
  // R3407001: Stinkyscape's signatures, at the same routine level.
  ...(
    [
      "ballotBeep", "lullabySigh", "compactTut", "glitchDrop", "levelUpArp", "markerThunder", "stampTrill", "tillRattle",
      "gavelSlam", "dockingChime", "keyboardPing", "synthSnap", "blobDrum", "warpSparkle", "tearChoir", "cackleThunder",
      "kazooRatchet", "thrusterSniff", "marbleGong", "sanctumBell", "cashWhistle", "whisperClink", "crystalRise",
    ] as const
  ).map((id): Cue => ({ id, params: {} })),
  // R3405001: Meditative's signatures, at the same level.
  ...(
    [
      "bowlBreath", "peakFlute", "ticketHorn", "forgeQuench", "brushGuzheng", "wellGush", "minePick", "jadeZither",
      "windChime", "marketGong", "chalkHush", "porcelainRoar", "bronzeGulp", "modemGuqin", "serverChoir", "dialupStutter",
      "holoBow", "synthPops", "skullMutter", "keyJangle", "caneCrack", "caneThunder", "rootCreak", "chalkGasp",
      "frostPages", "coinCheer", "totemDrums", "templeDie", "golemStomp", "klaxonSlam", "cellSlam", "hangarRev",
    ] as const
  ).map((id): Cue => ({ id, params: {} })),
  // R3395000: Stinkyscape 001 to 090's signatures, at the same level.
  ...(
    [
      "vaultHiss", "safeChirp", "stoneChime", "magiChord", "lectureRumble", "pressStamp", "corvetteRoar", "popGasp",
      "geigerHum", "wireRatchet", "beamWhine", "rattleSteam", "breechBoom", "flakWind", "crunchJackpot", "choirHulls",
      "hornEcho", "jetSnap", "whiteRing", "hullDrills", "klaxonSputter", "moltenSnarl", "shutterPurr", "venomDrip",
    ] as const
  ).map((id): Cue => ({ id, params: {} })),
];
const ROUTINE_BAND = [-12, -4] as const;
const UI_BANDS: Readonly<Record<"uiClick" | "uiHover", readonly [number, number]>> = { uiClick: [-15, -9], uiHover: [-22, -15] };
const VICTORY_BAND = [-4, 3] as const;
const EFFECT_PEAK_MAX = 0.7;

describe("polish 2 — B57 the mix at the default settings", () => {
  let reference = 0;
  const buffers: Record<string, AudioBuffer> = {};

  before(() => {
    cy.wrap(loadSoundTables(), { timeout: 60_000, log: false }).then((tables) => {
      cardAudio = (tables as SoundTables).cardAudio;
    });
    for (const key of REFERENCE_LINES) {
      cy.readFile(`../apps/web/public/audio/voice/${key}.m4a`, "base64", { log: false }).then((b64) => {
        cy.wrap(decode(b64 as string), { log: false }).then((buffer) => {
          buffers[key] = buffer as AudioBuffer;
        });
      });
    }
    cy.then(() => {
      const levels = Promise.all(
        REFERENCE_LINES.map(async (key) => level(await renderMix([], [{ buffer: buffers[key] as AudioBuffer, gain: personaGain(key), at: 0 }]))),
      );
      cy.wrap(levels, { timeout: RENDER_TIMEOUT_MS, log: false }).then((all) => {
        const list = all as Level[];
        reference = list.reduce((sum, l) => sum + l.activeDb, 0) / list.length;
        cy.task("layout:report", { b57: "reference", activeDb: Number(reference.toFixed(1)), lines: list.map((l) => Number(l.activeDb.toFixed(1))) }, { log: false });
      });
    });
  });

  const check = (label: string, cues: readonly Cue[], band: readonly [number, number]) => {
    it(`B57 ${label}: every one within [${String(band[0])}, ${String(band[1])}] dB of a voice line, and none near full scale`, () => {
      const renders = Promise.all(cues.map(async (cue) => ({ cue, level: level(await renderMix([cue])) })));
      cy.wrap(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then((results) => {
        const rows = (results as { cue: Cue; level: Level }[]).map(({ cue, level: l }) => ({
          sfx: `${cue.id} ${JSON.stringify(cue.params)}`,
          relDb: Number((l.activeDb - reference).toFixed(1)),
          peak: Number(l.peak.toFixed(3)),
        }));
        // Report before assertions so all rows are measured.
        cy.task("layout:report", { b57: label, rows }, { log: false }).then(() => {
          for (const row of rows) {
            expect(row.relDb, `${row.sfx} against the voice lines`).to.be.within(band[0], band[1]);
            expect(row.peak, `${row.sfx} peak through the mix`).to.be.at.most(EFFECT_PEAK_MAX);
          }
        });
      });
    });
  };

  check("the maximum hit and the big moments", LOUD, LOUD_BAND);
  check("routine card and board sounds", ROUTINE, ROUTINE_BAND);
  check("uiClick", [{ id: "uiClick", params: {} }], UI_BANDS.uiClick);
  check("uiHover", [{ id: "uiHover", params: {} }], UI_BANDS.uiHover);
  check("victory", [{ id: "victory", params: {} }], VICTORY_BAND);
  check(
    "summon and spell in every card family",
    SFX_TIMBRES.flatMap((timbre): Cue[] => [
      { id: "summon", params: { timbre } },
      { id: "spell", params: { timbre } },
    ]),
    ROUTINE_BAND,
  );

  it("B57 victory plays louder than defeat", () => {
    const renders = Promise.all([renderMix([{ id: "victory", params: {} }]), renderMix([{ id: "defeat", params: {} }])]);
    cy.wrap(renders, { timeout: RENDER_TIMEOUT_MS, log: false }).then((pair) => {
      const [win, lose] = (pair as Float32Array[]).map((samples) => level(samples).activeDb);
      expect(win, `victory ${String(win)} dB vs defeat ${String(lose)} dB`).to.be.greaterThan((lose ?? 0) + 1);
    });
  });

  // Each id is used once because the engine rejects retriggers within `SFX_RETRIGGER_MS`.
  it("B57 a dense scene (a trade under a death line and a trap) stays under full scale through the limiter", () => {
    const scene: Cue[] = [
      { id: "attack", params: {} },
      { id: "impact", params: { amount: 10 }, at: 0.05 },
      { id: "shieldShatter", params: {}, at: 0.07 },
      { id: "death", params: {}, at: 0.1 },
      { id: "trapSting", params: {}, at: 0.1 },
      { id: "burn", params: {}, at: 0.12 },
      { id: "summon", params: { amount: 14 }, at: 0.12 },
      { id: "entrance", params: { mythic: true }, at: 0.12 },
    ];
    const loudest = REFERENCE_LINES.reduce((a, b) => (personaGain(a) >= personaGain(b) ? a : b));
    const render = renderMix(scene, [{ buffer: buffers[loudest] as AudioBuffer, gain: personaGain(loudest), at: 0.1 }]);
    cy.wrap(render, { timeout: RENDER_TIMEOUT_MS, log: false }).then((samples) => {
      const s = samples as Float32Array;
      expect(nonFiniteCount(s)).to.eq(0);
      expect(peak(s), "the sum never clips").to.be.at.most(1);
    });
  });
});
