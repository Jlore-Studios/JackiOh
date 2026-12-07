// The tripwire family's card intros (R5835007): the Field Traps, a place laid with wires, scored as
// a suspense cue. A viola over a ticking pizzicato, a bassoon and a celesta's glint; a wire tightens
// as the opening and snaps for the ending, the clock quickening toward it. No timpani, riser, crash
// or tutti.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, line, note, pad, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { introDrums, lastBarOf, mythicBars, onLastBar, pickup, setGlint } from "../../gestures.mjs";
import { endingBeats, setup } from "./_craft.mjs";

/** R5835007: the opening this family declares, a pizzicato climbing a semitone at a time. */
export const TRIPWIRE_OPENING = "wire-tighten";
/** R5835007: the ending this family declares, a snap and a dissonance held that resolves late. */
export const TRIPWIRE_ENDING = "wire-snap";
/** R5835007: the accompaniment this family declares, the teeter: a ticking pizzicato, a bassoon's creep, a celesta's glint. */
export const TRIPWIRE_ACCOMPANIMENT = "teeter";
/** The tightening's length in beats and its chromatic notes. */
const TRIPWIRE_PICKUP_BEATS = 1;
const TRIPWIRE_STEPS = 6;
/** The tick's step in beats: a Legendary's, a Mythic's, and a Mythic's last bar. */
const TRIPWIRE_TICK = { legendary: 0.5, mythic: 0.25, last: 0.125 };
/** A Mythic's preface ticks from a beat's step down to this, bar by bar. */
const TRIPWIRE_PREFACE_FROM = 1;
const TRIPWIRE_PREFACE_TO = 0.5;
/** The snap's dissonance over the tonic (a semitone) and the beats it holds before it resolves. */
const TRIPWIRE_SNAP_HOLD = 0.75;

export const FAMILY = {
  id: "tripwire",
  palette: { lead: GM.viola, second: GM.pizz, bass: GM.bassoon, color: GM.celesta, style: "teeter", modes: ["minor", "harmonic", "phrygian"], feel: "mid", center: 67 },
  descriptors: { opening: TRIPWIRE_OPENING, ending: TRIPWIRE_ENDING, accompaniment: TRIPWIRE_ACCOMPANIMENT, meters: [4, 3], forces: "low strings with ticking accompaniment" },
  build(s) {
    const song = setup(s, {
      room: 0.6, damp: 0.45, level: 0.45,
      voices: { 0: [s.palette.lead, 96, 62, 50], 1: [s.palette.second, 84, 44, 40], 2: [s.palette.bass, 84, 64, 30], 3: [s.palette.color, 60, 90, 65], 6: [s.glint, 52, 30, 65] },
      kit: KIT.standard,
    });
    // The wire tightens: a pizzicato rising a semitone at a time from the dominant, louder as it goes.
    const open = pickup(song, TRIPWIRE_PICKUP_BEATS, "V");
    for (let i = 0; i < TRIPWIRE_STEPS; i += 1) note(open, 1, (TRIPWIRE_PICKUP_BEATS * i) / TRIPWIRE_STEPS, 0.12, pitch(open.k, 4, 0) + i, 44 + 10 * i, { exact: true });
    const ending = endingBeats(s, TRIPWIRE_PICKUP_BEATS);

    // A Mythic's preface: the viola holds the tonic's fifth, the ticks quickening bar after bar, the bassoon creeping under.
    if (s.mythic) {
      const n = mythicBars(s, TRIPWIRE_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        const step = TRIPWIRE_PREFACE_FROM - ((TRIPWIRE_PREFACE_FROM - TRIPWIRE_PREFACE_TO) * bar) / Math.max(1, n - 1);
        for (let t = 0; t < s.bpb - 1e-9; t += step) note(sec, 1, bar * s.bpb + t, step * 0.4, pitch(sec.k, 0, 0), 56 + 4 * bar, { exact: true });
      }
      note(sec, 0, 0, n * s.bpb - 0.1, pitch(sec.k, 4, s.leadOctave), 62, { exact: true });
      bass(sec, { ch: 2, pattern: [[0, "R", s.bpb - 0.1, 1]], vel: 60 });
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90, legato: 0.95 });
    const tick = s.mythic ? TRIPWIRE_TICK.mythic : TRIPWIRE_TICK.legendary;
    for (let t = 0, i = 0; t < sec.beats - 1e-9; i += 1) {
      const quick = s.mythic && t >= last - 1e-9;
      const step = quick ? TRIPWIRE_TICK.last : tick;
      if (t < last - 1e-9 || s.mythic) note(sec, 1, t, step * 0.4, pitch(sec.k, 0, 0), (quick ? 62 : 52) * (i % 2 === 0 ? 1 : 0.6), { exact: true });
      t += step;
    }
    bass(sec, { ch: 2, pattern: [[0, "R", 1.4, 1], [2, "5", 1.4, 0.8]], vel: 64 });
    pad(sec, { ch: 3, center: 70, vel: 24 });
    introDrums(sec, [[0, DR.stick, 30]], { skip: onLastBar(sec) });
    setGlint(sec);

    // The wire snaps: a pizzicato slap and a stick, the viola's semitone over the tonic held, then resolving down into it.
    const snap = pickup(song, ending, "I");
    note(snap, DRUMS, 0, 0.25, DR.stick, 112, { exact: true });
    note(snap, DRUMS, 0, 0.25, DR.clap, 70, { exact: true });
    note(snap, 1, 0, 0.3, pitch(snap.k, 0, 1), 118, { exact: true });
    note(snap, 0, 0, TRIPWIRE_SNAP_HOLD, pitch(snap.k, 0, s.leadOctave) + 1, 96, { exact: true });
    note(snap, 0, TRIPWIRE_SNAP_HOLD, ending - TRIPWIRE_SNAP_HOLD - 0.05, pitch(snap.k, 0, s.leadOctave), 84, { exact: true });
    note(snap, 2, 0, ending - 0.05, pitch(snap.k, 0, -2), 80, { exact: true });
    return { song };
  },
};
