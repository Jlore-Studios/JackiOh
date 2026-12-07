import { DR, DRUMS, GM, KIT, alterOf, chordAt, createSong, instrument, line, note, pad, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";

// R5830000, the Starship family's own style (issue #5830; amends R5827000): a synthwave launch. An
// arpeggiated countdown over gated toms and a rising sweep ignites the engines; a saw lead over a
// gated bass and an electronic kit is the burn; a hyperspace sweep, one hit and a hard cut are the
// jump. A Mythic adds a second stage, not an orchestra. It uses neither the riser nor the tutti hold.

/** R5830000: the tempo range, in beats per minute: the launch is fast, which keeps four bars under a Legendary's limit. */
const STARSHIP_BPM = [124, 140];
/** R5830000: bars of the intro: a Legendary's ignition, two of burn and a jump; a Mythic's second stage makes five. */
const STARSHIP_BARS = { legendary: 4, mythic: 5 };
/** R5830000: the bars of the burn, whose theme fills them exactly. */
const BURN_BARS = 2;
/** R5830000: one four-bar progression is drawn per card; a Mythic's repeats the first chord for its second stage. */
const STARSHIP_PROGS = [
  ["i", "VI", "III", "VII"],
  ["i", "VII", "VI", "VII"],
  ["i", "iv", "VII", "III"],
  ["i", "VI", "iv", "VII"],
];
/** R5830000: the burn's lead, as [degree, beats] filling two bars: leaps and repeated notes, never the motif's rise and fall. */
const STARSHIP_THEMES = [
  [[0, 0.5], [0, 0.5], [4, 1], [2, 0.5], [4, 0.5], [7, 1.5], [4, 0.5], [2, 0.5], [0, 2.5]],
  [[4, 0.5], [4, 0.5], [7, 0.5], [4, 0.5], [9, 1], [7, 0.5], [4, 0.5], [2, 1], [0, 0.5], [2, 0.5], [0, 2]],
  [[0, 0.75], [0, 0.25], [2, 0.5], [4, 0.5], [7, 1], [6, 0.5], [4, 0.5], [7, 1], [9, 0.5], [7, 0.5], [4, 0.5], [0, 1.5]],
  [[7, 1], [4, 0.5], [4, 0.5], [2, 1], [4, 1], [0, 0.5], [2, 0.5], [4, 1], [7, 0.5], [9, 0.5], [7, 1]],
  [[0, 0.5], [4, 0.5], [0, 0.5], [5, 0.5], [0, 0.5], [6, 0.5], [0, 0.5], [7, 0.5], [4, 1], [2, 0.5], [4, 0.5], [0, 2]],
];
/** R5830000: the launch arpeggio's degrees from the tonic: a minor chord's tones climbing past two octaves. */
const LAUNCH_ARP = [0, 2, 4, 7, 9, 11, 14, 16];
/** R5830000: the arpeggio's step in beats, and a jump's step (double speed). */
const ARP_STEP = 0.25;
const JUMP_ARP_STEP = 0.125;
/** R5830000: the arpeggio's velocity ramp, and its notes' gate. */
const ARP_VEL = [40, 100];
const ARP_GATE = 0.8;
/** R5830000: the launch's toms, low to high, each struck this many times in a sixteenth fill; a second stage doubles it. */
const TOM_LADDER = [DR.floorTom, DR.tomLo, DR.tomMid, DR.tomHi];
const TOM_STRIKES = 2;
const TOM_FILL_FROM = 2;
const TOM_STAGE_FROM = 1;
const TOM_VEL = [60, 112];
const TOM_DUR = 0.15;
/** R5830000: the whoosh: sixteenths up this many semitones from the sweep's base, its velocity swelling. */
const WHOOSH_SEMITONES = 24;
const WHOOSH_VEL = [30, 90];
const WHOOSH_STEP = 0.25;
const WHOOSH_DUR = 0.3;
/** R5830000: the jump's whoosh runs this many beats and the hit lands on the beat after it. */
const JUMP_WHOOSH_BEATS = 3;
const JUMP_LEAD_BEATS = 2;
/** R5830000: the burn's gated bass (sixteenths with this accent cycle and gate) and the voices' velocities. */
const BASS_ACCENT = [1, 0.55, 0.8, 0.55];
const BASS_STEP = 0.25;
const BASS_GATE = 0.5;
const BASS_VEL = 80;
const LEAD_VEL = 90;
const DOUBLE_VEL = 60;
const PAD_VEL = 50;
const HALO_VEL = 40;
const HIT_VEL = 112;
const KICK_VEL = 100;
const CLAP_VEL = 90;
const HAT_VEL = 60;
/** R5830000: the hall: a launch bay, not a cathedral. */
const STARSHIP_REVERB = { room: 0.5, damp: 0.5, width: 1, level: 0.4 };
/** R5830000: the sweep and a Mythic's doubles sit on channels of their own. */
const CH = { lead: 0, pad: 1, bass: 2, arp: 3, double: 5, whoosh: 6, halo: 8 };

export const FAMILY = {
  id: "starship",
  palette: { lead: GM.saw, second: GM.sweepPad, bass: GM.synthBass1, color: GM.polysynth, style: "gated", modes: ["dorian", "minor"], feel: "fast", center: 72 },
  descriptors: { opening: "launch-arpeggio", ending: "hyperspace-jump", accompaniment: "gated-synthwave", meters: [4], forces: "synthwave: saw lead, gated bass and toms, sweep pad" },
  build: starshipIntro,
};

/** A value `i` of `n` steps into `[lo, hi]`. */
const ramp = ([lo, hi], i, n) => lo + ((hi - lo) * i) / Math.max(1, n - 1);

/** One climb of the launch arpeggio on bar `bar`: two passes, the second an octave over the first, velocity ramping. */
function ignition(sec, bar, octave) {
  const base = bar * sec.song.beatsPerBar;
  const per = LAUNCH_ARP.length;
  const total = per * 2;
  for (let pass = 0; pass < 2; pass += 1) {
    LAUNCH_ARP.forEach((degree, i) => {
      const n = pass * per + i;
      note(sec, CH.arp, base + n * ARP_STEP, ARP_STEP * ARP_GATE, pitch(sec.k, degree, octave + pass), ramp(ARP_VEL, n, total), { exact: true });
    });
  }
}

/** A rising fill of toms on bar `bar`, sixteenths from beat `from`: each tom of the ladder struck `strikes` times. */
function tomFill(sec, bar, from, strikes) {
  const base = bar * sec.song.beatsPerBar;
  const hits = TOM_LADDER.length * strikes;
  for (let i = 0; i < hits; i += 1) {
    const tom = TOM_LADDER[Math.floor(i / strikes)];
    note(sec, DRUMS, base + from + (i * (sec.song.beatsPerBar - from)) / hits, TOM_DUR, tom, ramp(TOM_VEL, i, hits));
  }
}

/** The whoosh: sixteenths climbing two octaves on the sweep's channel for `beats` beats from beat `from` of bar `bar`. */
function whoosh(sec, bar, from, beats) {
  const base = bar * sec.song.beatsPerBar + from;
  const count = Math.round(beats / WHOOSH_STEP);
  const low = pitch(sec.k, 0, -1);
  for (let i = 0; i < count; i += 1) {
    note(sec, CH.whoosh, base + i * WHOOSH_STEP, WHOOSH_DUR, low + Math.round((i * WHOOSH_SEMITONES) / Math.max(1, count - 1)), ramp(WHOOSH_VEL, i, count), { exact: true });
  }
}

/** The burn's gated bass on bar `bar`: sixteenths on the chord's root, accents cycling, each gated short. */
function gatedBass(sec, bar) {
  const bpb = sec.song.beatsPerBar;
  const c = chordAt(sec, bar * bpb).root;
  const midi = pitch(sec.k, c, -2, alterOf(chordAt(sec, bar * bpb), c));
  for (let i = 0; i < bpb / BASS_STEP; i += 1) {
    note(sec, CH.bass, bar * bpb + i * BASS_STEP, BASS_STEP * BASS_GATE, midi, BASS_VEL * BASS_ACCENT[i % BASS_ACCENT.length], { exact: true });
  }
}

/** The burn's electronic kit on bar `bar`: a kick on every beat, a clap on the backbeats, hats on the eighths. */
function burnKit(sec, bar) {
  const bpb = sec.song.beatsPerBar;
  for (let beat = 0; beat < bpb; beat += 1) {
    note(sec, DRUMS, bar * bpb + beat, 0.25, DR.kick, KICK_VEL);
    if (beat % 2 === 1) note(sec, DRUMS, bar * bpb + beat, 0.25, DR.clap, CLAP_VEL);
    note(sec, DRUMS, bar * bpb + beat, 0.25, DR.hat, HAT_VEL);
    note(sec, DRUMS, bar * bpb + beat + 0.5, 0.25, DR.hat, HAT_VEL);
  }
}

function starshipIntro(s) {
  const r = rng(seedOf(`starship:${s.card.card}`));
  const bpm = r.int(...STARSHIP_BPM);
  const theme = r.pick(STARSHIP_THEMES);
  const p = r.pick(STARSHIP_PROGS);
  const bars = s.mythic ? STARSHIP_BARS.mythic : STARSHIP_BARS.legendary;
  const prog = s.mythic ? [p[0], p[0], p[1], p[2], p[3]] : p;
  const song = createSong({ id: s.track, bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  song.reverb = { ...STARSHIP_REVERB };
  instrument(song, CH.lead, s.palette.lead, { volume: 100 });
  instrument(song, CH.pad, s.palette.second, { volume: 80 });
  instrument(song, CH.bass, s.palette.bass, { volume: 100 });
  instrument(song, CH.arp, s.palette.color, { volume: 90 });
  instrument(song, CH.whoosh, GM.sweepPad, { volume: 90 });
  instrument(song, DRUMS, KIT.electronic, { volume: 100 });
  if (s.mythic) {
    instrument(song, CH.double, GM.saw, { volume: 80 });
    instrument(song, CH.halo, GM.haloPad, { volume: 70 });
  }
  const sec = section(song, "intro", bars, prog);
  const bpb = song.beatsPerBar;
  const stage = s.mythic ? 1 : 0;
  const burnAt = 1 + stage;
  const jumpAt = bars - 1;

  // The ignition: the arpeggio climbing, the toms rising, the whoosh swelling.
  ignition(sec, 0, -2);
  tomFill(sec, 0, TOM_FILL_FROM, TOM_STRIKES);
  whoosh(sec, 0, 0, bpb);
  // A Mythic's second stage: the same climb an octave higher, the fill doubled.
  if (s.mythic) {
    ignition(sec, 1, -1);
    tomFill(sec, 1, TOM_STAGE_FROM, TOM_STRIKES * 2);
    whoosh(sec, 1, 0, bpb);
    pad(sec, { ch: CH.halo, center: 72, vel: HALO_VEL });
  }
  pad(sec, { ch: CH.pad, center: s.palette.center, vel: PAD_VEL });

  // The burn: the theme over the gated bass and the kit, the launch struck on its first beat.
  note(sec, DRUMS, burnAt * bpb, 1, DR.crash, HIT_VEL);
  note(sec, DRUMS, burnAt * bpb, 1, DR.kick, HIT_VEL);
  for (let bar = burnAt; bar < burnAt + BURN_BARS; bar += 1) {
    gatedBass(sec, bar);
    burnKit(sec, bar);
  }
  line(sec, { ch: CH.lead, notes: theme, vel: LEAD_VEL, at: burnAt * bpb });
  if (s.mythic) line(sec, { ch: CH.double, notes: theme, octave: 1, vel: DOUBLE_VEL, at: burnAt * bpb });

  // The jump: the tonic held under a whoosh and a double-speed climb, one hit, then the hard cut at the bar line.
  const from = jumpAt * bpb;
  const tonic = pitch(sec.k, 0);
  note(sec, CH.lead, from, JUMP_LEAD_BEATS, tonic, LEAD_VEL, { exact: true });
  whoosh(sec, jumpAt, 0, JUMP_WHOOSH_BEATS);
  for (let i = 0; i < JUMP_WHOOSH_BEATS / JUMP_ARP_STEP; i += 1) {
    const degree = LAUNCH_ARP[i % LAUNCH_ARP.length];
    note(sec, CH.arp, from + i * JUMP_ARP_STEP, JUMP_ARP_STEP * ARP_GATE, pitch(sec.k, degree, -1 + Math.floor(i / LAUNCH_ARP.length)), ramp(ARP_VEL, i, JUMP_WHOOSH_BEATS / JUMP_ARP_STEP), { exact: true });
  }
  const hit = from + JUMP_WHOOSH_BEATS;
  note(sec, DRUMS, hit, bpb - JUMP_WHOOSH_BEATS, DR.kick, HIT_VEL);
  note(sec, DRUMS, hit, bpb - JUMP_WHOOSH_BEATS, DR.crash, HIT_VEL);
  note(sec, CH.lead, hit, bpb - JUMP_WHOOSH_BEATS, tonic, HIT_VEL, { exact: true });
  note(sec, CH.bass, hit, bpb - JUMP_WHOOSH_BEATS, pitch(sec.k, 0, -2), HIT_VEL, { exact: true });
  return { song };
}
