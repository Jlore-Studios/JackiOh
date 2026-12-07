// The Mindustrial family's card intros (R5829000): a factory. A square lead stutters the tune over
// a metal pad and a synth bass while anvils ring a seven-eighth ostinato (3+2+2) across the 4/4
// bars; a steam-hiss riser opens it and a piston hit ends it. No timpani, no cymbal roll, no
// orchestra hit and no brass: the orchestral wrapper is not used.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, instrument, melodic, note, pad, roots, section } from "../../compose.mjs";
import { key } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup, setGlint } from "../gestures.mjs";

/** R5829000: the factory's opening, steam hissing up into the first downbeat. */
export const STEAM_OPENING = "steam-hiss-riser";
/** R5829000: the factory's ending, a piston struck and let go. */
export const PISTON_ENDING = "piston-hit";

/** R5829000: the ostinato's cycle in beats, seven eighth notes grouped 3+2+2, which drifts across the 4/4 bar line. */
const OSTINATO_BEATS = 3.5;
/** R5829000: where each anvil of the cycle falls, in beats from its start. */
const OSTINATO_ANVILS = [0, 1.5, 2.5];
/** R5829000: the steam riser's length and the piston ending's, in beats (the ending fills the bar the riser began). */
const STEAM_BEATS = 1;
const PISTON_BEATS = 3;
/** R5829000: a stuttered lead note's second strike, in beats after the first at most, and its velocity share. */
const STUTTER_BEATS = 0.25;
const STUTTER_VEL = 0.55;
/** R5829000: the Mythic's furnace chorus climbs these chords, a bar each, and starts over past the last. */
const FURNACE_PROG = ["i", "VI", "iv", "V+"];

// The channels: a lead, a pad, a bass, an anvil ring, the pistons, the set's glint.
const LEAD = 0;
const PAD = 1;
const BASS = 2;
const RING = 3;
const PISTON = 4;
const GLINT = 6;

/** Anvils on the drum channel across the section, the 3+2+2 cycle running from its top. */
function anvils(sec, { vel = 84, double = false }) {
  for (let cycle = 0; cycle * OSTINATO_BEATS < sec.beats - 1e-9; cycle += 1) {
    OSTINATO_ANVILS.forEach((offset, i) => {
      const at = cycle * OSTINATO_BEATS + offset;
      if (at >= sec.beats - 1e-9) return;
      const accent = i === 0 ? 1 : 0.8;
      note(sec, DRUMS, at, 0.25, DR.rideBell, vel * accent, { exact: true });
      note(sec, DRUMS, at, 0.25, i === 0 ? DR.kick : DR.blockLo, vel * accent * 0.9, { exact: true });
      if (double) note(sec, DRUMS, at + 0.25, 0.25, DR.blockHi, vel * 0.6, { exact: true });
    });
  }
}

/** The steam: a shaker and an open hat hissing in sixteenths and swelling louder over `beats`. */
function steam(sec, { from = 0, beats, lo = 14, hi = 90, step = 0.125 }) {
  for (let t = 0; t < beats - 1e-9; t += step) {
    const v = lo + ((hi - lo) * t) / beats;
    note(sec, DRUMS, from + t, step, DR.shaker, v, { exact: true });
    if (Math.round(t / step) % 2 === 0) note(sec, DRUMS, from + t, step, DR.open, v * 0.6, { exact: true });
  }
}

/** The melody on the square lead, each note struck twice: the machine's stutter (a short stab, then the note itself). */
function stutter(sec, s, { vel = 90 } = {}) {
  let t = 0;
  for (const [degree, beats] of s.melody) {
    const midi = melodic(sec, degree, t, s.leadOctave);
    const gap = Math.min(STUTTER_BEATS, beats / 2);
    note(sec, LEAD, t, gap * 0.8, midi, vel);
    note(sec, LEAD, t + gap, (beats - gap) * 0.92, midi, vel * STUTTER_VEL);
    t += beats;
  }
}

export const FAMILY = {
  id: "mindustrial",
  palette: { lead: GM.square, second: GM.metalPad, bass: GM.synthBass1, color: GM.glock, style: "synth", modes: ["dorian", "minor"], feel: "fast", center: 64 },
  descriptors: { opening: STEAM_OPENING, ending: PISTON_ENDING, accompaniment: "factory-percussion", meters: [4], forces: "industrial-percussion" },
  build(s) {
    const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
    song.reverb = s.mythic ? { room: 0.55, damp: 0.6, width: 0.8, level: 0.4 } : { room: 0.45, damp: 0.65, width: 0.8, level: 0.32 };
    s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
    instrument(song, LEAD, s.palette.lead, { volume: 98, pan: 64, reverb: 25 });
    instrument(song, PAD, s.palette.second, { volume: 78, pan: 50, reverb: 30 });
    instrument(song, BASS, s.palette.bass, { volume: 92, pan: 64, reverb: 10 });
    instrument(song, RING, s.palette.color, { volume: 70, pan: 84, reverb: 35 });
    instrument(song, PISTON, GM.taiko, { volume: 96, pan: 64, reverb: 30 });
    instrument(song, GLINT, s.glint, { volume: 64, pan: 30, reverb: 40 });
    instrument(song, DRUMS, KIT.electronic, { volume: 92, reverb: 20 });

    // The opening: steam hissing up under the pad, a beat long, into the first downbeat.
    const hiss = pickup(song, STEAM_BEATS, "V");
    steam(hiss, { beats: STEAM_BEATS });
    comp(hiss, { ch: PAD, hits: [[0, STEAM_BEATS - 0.05, 0.7]], center: 55, vel: 60 });

    // A Mythic's furnace chorus: doubled anvils, a piston on every beat and the bass on the roots, a step higher each bar.
    if (s.mythic) {
      const bars = mythicBars(s, STEAM_BEATS, PISTON_BEATS);
      const furnace = section(song, "intro", bars, Array.from({ length: bars }, (_, bar) => FURNACE_PROG[bar % FURNACE_PROG.length]));
      anvils(furnace, { vel: 96, double: true });
      roots(furnace, { ch: PISTON, octave: -2, vel: 96, hits: [[0, 0.4, 1], [1, 0.4, 0.7], [2, 0.4, 0.8], [3, 0.4, 0.7]] });
      bass(furnace, { ch: BASS, pattern: [[0, "R", 0.5, 1], [0.5, "R", 0.5, 0.8], [1, "R", 0.5, 0.9], [1.5, "R", 0.5, 0.8], [2, "5", 0.5, 0.9], [2.5, "R", 0.5, 0.8], [3, "R", 0.5, 0.9], [3.5, "8", 0.5, 0.8]], vel: 90 });
      comp(furnace, { ch: PAD, hits: [[0, s.bpb - 0.05, 1]], center: 55, vel: 70 });
      comp(furnace, { ch: LEAD, hits: [[0, 0.4, 1], [1.5, 0.4, 0.8], [2.5, 0.4, 0.8]], center: 64, vel: 84 });
    }

    // The melody: the square lead stuttering over the metal pad, the bass on its roots, the anvils' 3+2+2.
    const sec = section(song, "intro", s.bars, s.prog);
    stutter(sec, s);
    pad(sec, { ch: PAD, center: 55, vel: 62 });
    bass(sec, { ch: BASS, pattern: [[0, "R", 0.4, 1], [1.5, "R", 0.4, 0.8], [2.5, "5", 0.4, 0.85]], vel: 88 });
    anvils(sec, { vel: 82 });
    for (const at of OSTINATO_ANVILS) {
      note(sec, RING, at, 0.4, melodic(sec, 0, at, s.leadOctave + 1), 46, { exact: true });
    }
    setGlint(sec);
    s.extra?.(sec, s);

    // The ending: the piston struck, the steam let go, the piston settling, the metal chord held to the bar line.
    const end = pickup(song, PISTON_BEATS, "I");
    const tonic = s.melody[s.melody.length - 1][0];
    note(end, LEAD, 0, PISTON_BEATS - 0.05, melodic(end, tonic, 0, s.leadOctave), 90, { exact: true });
    comp(end, { ch: PAD, hits: [[0, PISTON_BEATS - 0.05, 1]], center: 55, vel: 70 });
    bass(end, { ch: BASS, pattern: [[0, "R", PISTON_BEATS - 0.05, 1]], vel: 90 });
    roots(end, { ch: PISTON, octave: -2, vel: 110, hits: [[0, 0.5, 1], [2, 0.5, 0.64]] });
    note(end, DRUMS, 0, 0.25, DR.kick, 110, { exact: true });
    note(end, DRUMS, 2, 0.25, DR.kick, 70, { exact: true });
    note(end, DRUMS, 0, 0.25, DR.rideBell, 100, { exact: true });
    steam(end, { from: 1, beats: 0.75, lo: 70, hi: 8 });

    return { song };
  },
};
