// The cosmos family's card intros (R5835003): the Spells that end a map, step off it or answer from the
// dark, scored as the void. A synth voice over a halo pad, a deep synth pulse and a crystal's glint, a
// sparse electronic kit; a signal bleeds in for the opening and the lights cut for the ending.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, arp, bend, cc, line, note, pad, pulse, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { introDrums, lastBarOf, mythicBars, onLastBar, pickup, setGlint } from "../../gestures.mjs";
import { endingBeats, setup } from "./_craft.mjs";

/** R5835003: the opening this family declares, a sweep rising out of static. */
export const COSMOS_OPENING = "signal-bleed";
/** R5835003: the ending this family declares, everything cut to one low pulse that dies. */
export const COSMOS_ENDING = "blackout";
/** R5835003: the accompaniment this family declares, the void: a halo pad, a deep pulse, a crystal's shimmer. */
export const COSMOS_ACCOMPANIMENT = "void";
/** The bleed's length in beats, the sweep's bend range (of 8192) and the crystal's rising steps. */
const COSMOS_PICKUP_BEATS = 1;
const COSMOS_SWEEP_FROM = -6144;
const COSMOS_SWEEP_TO = 2048;
const COSMOS_SWEEP_STEPS = 12;
const COSMOS_SHIMMER_STEP = 0.125;
const COSMOS_SWEEP_CH = 7;
/** How many beats the blackout's pulse lasts, and how many times it beats, softer each time. */
const COSMOS_PULSE_BEATS = 1.5;
const COSMOS_PULSE_STEP = 0.5;

export const FAMILY = {
  id: "cosmos",
  palette: { lead: GM.synthVoice, second: GM.haloPad, bass: GM.synthBass1, color: GM.crystal, style: "void", modes: ["phrygian", "harmonic", "minor"], feel: "slow", center: 74 },
  descriptors: { opening: COSMOS_OPENING, ending: COSMOS_ENDING, accompaniment: COSMOS_ACCOMPANIMENT, meters: [4], forces: "synth choir and deep pulse" },
  build(s) {
    const song = setup(s, {
      room: 0.9, damp: 0.25, level: 0.62,
      voices: { 0: [s.palette.lead, 94, 62, 75], 1: [s.palette.second, 68, 44, 80], 2: [s.palette.bass, 90, 64, 20], 3: [s.palette.color, 62, 90, 80], 6: [s.glint, 56, 30, 80], [COSMOS_SWEEP_CH]: [GM.sweepPad, 64, 70, 70] },
      kit: KIT.electronic,
    });
    // The signal bleeds in: a sweep pad bending up from below its pitch, a crystal climbing chromatically.
    const open = pickup(song, COSMOS_PICKUP_BEATS, "V");
    pad(open, { ch: COSMOS_SWEEP_CH, center: 60, vel: 60 });
    for (let i = 0; i <= COSMOS_SWEEP_STEPS; i += 1) {
      const at = (COSMOS_PICKUP_BEATS * i) / COSMOS_SWEEP_STEPS;
      bend(open, COSMOS_SWEEP_CH, at, COSMOS_SWEEP_FROM + ((COSMOS_SWEEP_TO - COSMOS_SWEEP_FROM) * i) / COSMOS_SWEEP_STEPS);
      cc(open, COSMOS_SWEEP_CH, at, 11, 30 + (97 * i) / COSMOS_SWEEP_STEPS);
    }
    bend(open, COSMOS_SWEEP_CH, COSMOS_PICKUP_BEATS + 0.25, 0);
    for (let i = 0; i < 6; i += 1) note(open, 3, 0.5 + i * COSMOS_SHIMMER_STEP * 0.5, 0.2, pitch(open.k, 7, 1) + i, 34 + 8 * i, { exact: true });
    const ending = endingBeats(s, COSMOS_PICKUP_BEATS);

    // A Mythic's preface: the voice sings the melody at half speed, bar after bar of it, over the deep pulse and a crystal shimmer.
    if (s.mythic) {
      const n = mythicBars(s, COSMOS_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      const slow = [];
      for (let bar = 0; bar < n; bar += 1) slow.push(...s.melody.map(([d, b]) => [d, b * 2]));
      line(sec, { ch: 0, notes: fitTo(slow, n * s.bpb), octave: s.leadOctave, vel: 82, legato: 1 });
      pad(sec, { ch: 1, center: 58, vel: 44 });
      pulse(sec, { ch: 2, step: COSMOS_PULSE_STEP, octave: -2, vel: 62, accent: [1, 0.55], gate: 0.8 });
      arp(sec, { ch: 3, step: COSMOS_SHIMMER_STEP, pattern: [4, 5, 6, 5, 4, 3], center: 80, vel: 26, gate: 0.9 });
      introDrums(sec, [[0, DR.kick, 70]]);
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90, legato: 1 });
    pad(sec, { ch: 1, center: 58, vel: 46 });
    pulse(sec, { ch: 2, step: COSMOS_PULSE_STEP, octave: -2, vel: 66, accent: [1, 0.55], gate: 0.8 });
    arp(sec, { ch: 3, step: 1, pattern: [4, 6, 5, 7], center: 78, vel: 30, gate: 1.6, until: last });
    introDrums(sec, [[0, DR.kick, 72], [2.5, DR.tomLo, 44]], { skip: onLastBar(sec) });
    setGlint(sec);

    // The blackout: the voice stops, the pad stops, one low pulse beats on and fades into the dark.
    const dark = pickup(song, ending, "I");
    for (let t = 0; t < COSMOS_PULSE_BEATS - 1e-9; t += COSMOS_PULSE_STEP) note(dark, 2, t, 0.4, pitch(dark.k, 0, -3), 84 * (1 - t / COSMOS_PULSE_BEATS), { exact: true });
    note(dark, DRUMS, 0, 0.25, DR.kick, 90, { exact: true });
    return { song };
  },
};

/** `notes` cut at `beats` in all (the last one shortened to fit). */
function fitTo(notes, beats) {
  const out = [];
  let at = 0;
  for (const [d, b] of notes) {
    if (at >= beats - 1e-9) break;
    out.push([d, Math.min(b, beats - at)]);
    at += b;
  }
  return out;
}
