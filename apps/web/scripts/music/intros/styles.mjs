// The card intros' accompaniments (R1352, R5827000): one per style, each ending on the cadence
// held. A family uses its style's build for its melody's body; the wrapper adds the rest. See
// README.md for who owns what.

import {
  DR, DRUMS, KIT,
  alterOf, arp, bass, cc, chordAt, comp, line, note, pad, pulse, roots,
} from "../compose.mjs";
import { pitch } from "../theory.mjs";
import {
  beforeLastBar, glintRun, holdCadence, introDrums, lastBarOf, onLastBar, onlyBar, timpaniRoll,
} from "./gestures.mjs";

/**
 * The accompaniment under the lead, one per style: channel 1 the second, 2 the bass, 3 the color,
 * 4 timpani, and the drum kit each style names (`kit`). Every style ends on the cadence held.
 */
export const INTRO_STYLES = {
  /** Brass stabs, timpani, a harp's sweep up into the first chord: a herald. */
  fanfare: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.45, 1], [1.5, 0.4, 0.75], [2, 1.9, 0.9]], center: 58, vel: 60, until: last });
      holdCadence(sec, 1, 58, 62);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.85]], vel: 72 });
      timpaniRoll(sec, 4, 0, 0.75, 66);
      timpaniRoll(sec, 4, last - 0.5, 0.5, 74);
      glintRun(sec, 3, 0, { count: 7, center: s.palette.center - 10, vel: 48 });
      introDrums(sec, [[0, DR.crash, 62]], { skip: onLastBar(sec) });
    },
  },
  /** Pizzicato: plucked chords on the off-beats over a walking bass, a triangle at either end. */
  pizz: {
    kit: KIT.standard,
    build(sec, s) {
      const bpb = sec.song.beatsPerBar;
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: bpb === 3 ? [[1, 0.3, 0.8], [2, 0.3, 0.7]] : [[1, 0.3, 0.8], [3, 0.3, 0.7]], center: 62, vel: 50, until: last });
      holdCadence(sec, 1, 62, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1, "5", 0.45, 0.8], [2, "8", 0.45, 0.85], [3, "5", 0.45, 0.8]], vel: 70 });
      glintRun(sec, 3, last, { count: 5, step: 0.25, center: s.palette.center + 4, vel: 44 });
      introDrums(sec, [[0, DR.triOpen, 46]], { skip: (bar) => bar !== 0 && bar !== sec.bars - 1 });
      introDrums(sec, [[0.5, DR.claves, 26], [1.5, DR.claves, 22], [2.5, DR.claves, 26], [3.5, DR.claves, 22]], { skip: onlyBar(0) });
    },
  },
  /** Chimes over a warm hold: slow broken chords on the second, the color holding the cadence. */
  chime: {
    kit: null,
    build(sec, s) {
      arp(sec, { ch: 1, step: 1, pattern: [0, 2, 1, 3], center: s.palette.center, vel: 44, gate: 1.6 });
      bass(sec, { ch: 2, pattern: [[0, "R", 2.9, 1]], vel: 60 });
      pad(sec, { ch: 7, center: 60, vel: 32 });
      holdCadence(sec, 3, s.palette.center - 5, 40);
    },
  },
  /** A baroque hall: sixteenth broken chords, a walking bass of eighths, a soft string hold. */
  baroque: {
    kit: null,
    build(sec, s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.25, pattern: [0, 2, 1, 2, 0, 2, 1, 2, 3, 2, 1, 2, 0, 2, 1, 2], center: 62, vel: 46, until: last });
      holdCadence(sec, 1, 62, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [0.5, "5", 0.45, 0.75], [1, "8", 0.45, 0.85], [1.5, "5", 0.45, 0.75]], octave: -1, vel: 62 });
      pad(sec, { ch: 3, center: s.palette.center - 7, vel: 30 });
    },
  },
  /** The fairground: oom-pah under the lead, a snare roll into the last bar and a cymbal on it. */
  carnival: {
    kit: KIT.standard,
    build(sec, s) {
      const bpb = sec.song.beatsPerBar;
      const last = lastBarOf(sec);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "5", 0.45, 0.9]], vel: 76 });
      comp(sec, { ch: 1, hits: bpb === 3 ? [[1, 0.25, 0.9], [2, 0.25, 0.8]] : [[1, 0.25, 0.9], [3, 0.25, 0.8]], center: 64, vel: 52, until: last });
      holdCadence(sec, 1, 64, 50);
      glintRun(sec, 3, last - 0.75, { count: 6, center: s.palette.center, vel: 46 });
      for (let t = last - 1; t < last - 1e-9; t += 0.125) note(sec, DRUMS, t, 0.1, DR.snare, 30 + 40 * (t - last + 1), { exact: true });
      introDrums(sec, [[0, DR.crash, 66], [0, DR.kick, 70]], { skip: onLastBar(sec) });
    },
  },
  /** Synths: a pad, a sixteenth arpeggio, a pulsing bass, a kick on every beat. */
  synth: {
    kit: KIT.electronic,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 60, vel: 44 });
      arp(sec, { ch: 3, step: 0.25, pattern: [0, 1, 2, 3, 2, 1, 2, 3], center: s.palette.center, vel: 38, gate: 0.5, until: last });
      pulse(sec, { ch: 2, step: 0.5, octave: -2, vel: 68, accent: [1, 0.7] });
      introDrums(sec, [[0, DR.kick, 84], [1, DR.kick, 78], [1, DR.clap, 56], [2, DR.kick, 84], [3, DR.kick, 78], [3, DR.clap, 56], [0.5, DR.hat, 40], [1.5, DR.hat, 36], [2.5, DR.hat, 40], [3.5, DR.hat, 36]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.kick, 88], [0, DR.open, 50]], { skip: onLastBar(sec) });
    },
  },
  /** Bright brass: punchy section stabs, a tuba, the color doubling the lead an octave up. */
  brass: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.4, 1], [1, 0.25, 0.7], [1.5, 0.4, 0.85]], center: 62, vel: 60, until: last });
      holdCadence(sec, 1, 62, 64);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "5", 0.45, 0.8], [1.5, "5", 0.45, 0.8]], vel: 74 });
      line(sec, { ch: 3, notes: s.melody, octave: s.leadOctave + 1, vel: 44 });
      roots(sec, { ch: 4, octave: -2, vel: 66, hits: [[0, 0.5, 1]] });
      introDrums(sec, [[0, DR.crash, 60]], { skip: onLastBar(sec) });
    },
  },
  /** A bouncing groove: a plucked broken chord, a skipping bass, hand drums. */
  bounce: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.5, pattern: [0, 2, 1, 2, 3, 2, 1, 2], center: s.palette.center - 5, vel: 46, until: last });
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1.5, "5", 0.45, 0.8], [2, "8", 0.45, 0.9], [3, "5", 0.45, 0.8]], vel: 70 });
      holdCadence(sec, 3, s.palette.center - 7, 42);
      introDrums(sec, [[0, DR.bongoLo, 62], [0.5, DR.bongoHi, 42], [1, DR.congaHi, 50], [1.5, DR.bongoHi, 40], [2, DR.bongoLo, 58], [2.5, DR.shaker, 34], [3, DR.congaHi, 48], [3.5, DR.bongoHi, 40]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.congaLo, 64], [0, DR.shaker, 36]], { skip: onLastBar(sec) });
    },
  },
  /** A gallop: strummed chords on the long-short beat, an alternating bass, woodblock hooves. */
  gallop: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.2, 1], [0.75, 0.2, 0.6], [1, 0.2, 0.8], [2, 0.2, 0.9], [2.75, 0.2, 0.6], [3, 0.2, 0.8]], center: 60, vel: 50, until: last });
      holdCadence(sec, 1, 60, 46);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1, "5", 0.45, 0.8], [2, "R", 0.45, 0.9], [3, "5", 0.45, 0.8]], vel: 70 });
      arp(sec, { ch: 3, step: 0.125, pattern: [0, 1, 2, 3, 4, 5, 4, 3], center: s.palette.center - 8, vel: 40, from: last, until: last + 1 });
      introDrums(sec, [[0, DR.blockLo, 54], [0.75, DR.blockHi, 40], [1, DR.blockLo, 48], [2, DR.blockLo, 54], [2.75, DR.blockHi, 40], [3, DR.blockLo, 48]], { skip: beforeLastBar(sec) });
    },
  },
  /** A march: chords on every beat, a snare's ruff and tap, timpani on the strong beats, bells to close. */
  march: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      comp(sec, { ch: 1, hits: [[0, 0.4, 1], [1, 0.4, 0.7], [2, 0.4, 0.85], [3, 0.4, 0.7]], center: 58, vel: 56, until: last });
      holdCadence(sec, 1, 58, 58);
      bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.85]], vel: 72 });
      roots(sec, { ch: 4, octave: -2, vel: 64, hits: [[0, 0.5, 1], [2, 0.5, 0.8]] });
      holdCadence(sec, 3, s.palette.center + 2, 40);
      introDrums(sec, [[0, DR.snare, 62], [0.75, DR.snare, 38], [1, DR.snare, 50], [2, DR.snare, 62], [2.75, DR.snare, 38], [3, DR.snare, 50], [3.5, DR.snare, 42]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.crash, 58]], { skip: onLastBar(sec) });
    },
  },
  /** A blast: an orchestra hit on each downbeat, low stabs, a tom fill into the cadence. */
  boom: {
    kit: KIT.power,
    build(sec, _s) {
      const last = lastBarOf(sec);
      const bpb = sec.song.beatsPerBar;
      for (let bar = 0; bar < sec.bars; bar += 1) {
        const c = chordAt(sec, bar * bpb);
        note(sec, 3, bar * bpb, 0.9, pitch(sec.k, c.root, -1, alterOf(c, c.root)), 80, { exact: true });
      }
      comp(sec, { ch: 1, hits: [[0, 0.5, 1], [1.5, 0.3, 0.7]], center: 55, vel: 62, until: last });
      holdCadence(sec, 1, 55, 64);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.9]], vel: 76 });
      timpaniRoll(sec, 4, last - 1, 1, 78);
      introDrums(sec, [[0, DR.kick, 96], [0, DR.crash, 74], [2.5, DR.tomHi, 70], [3, DR.tomMid, 76], [3.5, DR.floorTom, 84]], { skip: beforeLastBar(sec) });
      introDrums(sec, [[0, DR.kick, 100], [0, DR.crash2, 76]], { skip: onLastBar(sec) });
    },
  },
  /** The orchestra: a string ostinato, the choir held, timpani strokes and a roll into the cadence. */
  orchestral: {
    kit: KIT.orchestra,
    build(sec, _s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.5, pattern: [0, 1, 2, 1, 0, 2, 3, 2], center: 52, vel: 52, gate: 0.6, until: last });
      holdCadence(sec, 1, 55, 58);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.8]], vel: 72 });
      pad(sec, { ch: 3, center: 62, vel: 44 });
      roots(sec, { ch: 4, octave: -2, vel: 62, hits: [[0, 1, 1]] });
      timpaniRoll(sec, 4, last - 1, 1, 74);
      introDrums(sec, [[0, DR.crash, 56]], { skip: onLastBar(sec) });
    },
  },
  /** A spell's sparkle: strings held under a harp or celesta's rippling chord, a finger cymbal to close. */
  sparkle: {
    kit: KIT.standard,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 60, vel: 42 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "5", 1.9, 0.8]], octave: -1, vel: 58 });
      arp(sec, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 4, 3, 2, 1], center: s.palette.center - 12, vel: 42, until: last });
      glintRun(sec, 3, last, { count: 7, center: s.palette.center - 12, vel: 46 });
      introDrums(sec, [[0, DR.triOpen, 40]], { skip: onLastBar(sec) });
    },
  },
  /** A field opening out: a choir and strings swelling in (expression), the harp walking, a soft roll. */
  swell: {
    kit: null,
    build(sec, s) {
      pad(sec, { ch: 1, center: 62, vel: 46 });
      pad(sec, { ch: 7, center: 55, vel: 34 });
      for (let t = 0; t < sec.song.beatsPerBar; t += 0.25) {
        const v = 70 + (57 * t) / sec.song.beatsPerBar;
        cc(sec, 1, t, 11, v);
        cc(sec, 7, t, 11, v);
      }
      arp(sec, { ch: 3, step: 1, pattern: [0, 2, 4, 2], center: s.palette.center - 10, vel: 44 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], octave: -1, vel: 58 });
      timpaniRoll(sec, 4, lastBarOf(sec) - 1, 1, 56);
    },
  },
  /** A trap springing: tremolo strings, a low drone, a timpani stroke and a roll, a glint falling. */
  dark: {
    kit: KIT.orchestra,
    build(sec, s) {
      const last = lastBarOf(sec);
      pad(sec, { ch: 1, center: 57, vel: 52 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 70 });
      note(sec, 4, 0, 1.5, pitch(sec.k, 0, -2), 76, { exact: true });
      timpaniRoll(sec, 4, last - 0.75, 0.75, 70);
      glintRun(sec, 3, last, { count: 6, center: s.palette.center + 5, vel: 40, down: true });
      introDrums(sec, [[0, DR.kick2, 58]], { skip: onlyBar(0) });
    },
  },
  /** A chant: an organ held, the choir under the lead, a timpani stroke on every beat of the first bar. */
  chant: {
    kit: null,
    build(sec, _s) {
      pad(sec, { ch: 1, center: 57, vel: 46 });
      pad(sec, { ch: 3, center: 62, vel: 40 });
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1]], vel: 64 });
      for (let t = 0; t < sec.song.beatsPerBar; t += 1) note(sec, 4, t, 0.5, pitch(sec.k, 0, -2), t === 0 ? 78 : 60, { exact: true });
      timpaniRoll(sec, 4, lastBarOf(sec) - 0.5, 0.5, 68);
    },
  },
};
