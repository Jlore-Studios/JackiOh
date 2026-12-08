// The Drone Core family's card intros (R5829001): a swarm of detuned saws.

import { DR, DRUMS, GM, KIT, bend, bass, createSong, instrument, melodic, note, pulse, section } from "../../compose.mjs";
import { key } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup, setGlint } from "../gestures.mjs";

/** R5829001: the opening, a rising whine. */
export const WHINE_OPENING = "rising-whine";
/** R5829001: the ending, one stab then silence. */
export const SILENCE_ENDING = "cut-to-silence";

/** Opening and ending lengths, in beats. */
const WHINE_BEATS = 1;
const SILENCE_BEATS = 3;
/** The saws' detune, in bend units (about 17 cents). */
const DETUNE = 700;
const DRIFT_DEPTH = 350;
const DRIFT_PER_BEAT = 0.5;
/** Buzz re-strike step, in beats. */
const BUZZ_BEATS = 0.125;
const MYTHIC_BUZZ_BEATS = 0.0625;
const STAB_BEATS = 0.35;
const WHINE_FROM = -8192;
const WHINE_TO = 8191;
/** The Mythic's chords, a bar each. */
const SWARM_PROG = ["i", "VII", "VI", "V+"];

const SAW = 0;
const TWIN = 1;
const BASS = 2;
const THIRD = 3;
const GLINT = 6;

const clampBend = (v) => Math.max(-8192, Math.min(8191, Math.round(v)));

/** The sounding saws and their detunes. */
const swarmOf = (s) => (s.mythic ? [[SAW, 0], [TWIN, DETUNE], [THIRD, -DETUNE]] : [[SAW, 0], [TWIN, DETUNE]]);

/** The twin saw wobbles about its detune. */
function drift(sec) {
  for (let t = 0; t < sec.beats - 1e-9; t += 1 / 8) bend(sec, TWIN, t, clampBend(DETUNE + DRIFT_DEPTH * Math.sin(2 * Math.PI * DRIFT_PER_BEAT * t)));
}

function settle(sec, s, at = 0) {
  for (const [ch, base] of swarmOf(s)) bend(sec, ch, at, base);
}

/** A held note re-struck every `step` beats by every saw, fading. */
function buzz(sec, s, t, beats, midi, vel, step) {
  for (const [ch] of swarmOf(s)) {
    for (let k = 0; k * step < beats - 1e-9; k += 1) note(sec, ch, t + k * step, step * 0.9, midi, vel * (1 - (0.45 * k * step) / beats), { exact: true });
  }
}

export const FAMILY = {
  id: "drone",
  palette: { lead: GM.saw, second: GM.saw, bass: GM.synthBass1, color: GM.crystal, style: "synth", modes: ["minor", "phrygian"], feel: "fast", center: 65 },
  descriptors: { opening: WHINE_OPENING, ending: SILENCE_ENDING, accompaniment: "detuned-swarm", meters: [4], forces: "detuned-saws" },
  build(s) {
    const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
    song.reverb = { room: 0.35, damp: 0.7, width: 0.9, level: 0.28 };
    s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
    const buzzStep = s.mythic ? MYTHIC_BUZZ_BEATS : BUZZ_BEATS;
    instrument(song, SAW, s.palette.lead, { volume: 90, pan: 54, reverb: 15 });
    instrument(song, TWIN, s.palette.second, { volume: 90, pan: 74, reverb: 15 });
    instrument(song, BASS, s.palette.bass, { volume: 94, pan: 64, reverb: 5 });
    if (s.mythic) instrument(song, THIRD, s.palette.lead, { volume: 84, pan: 64, reverb: 15 });
    instrument(song, GLINT, s.glint, { volume: 60, pan: 30, reverb: 30 });
    instrument(song, DRUMS, KIT.electronic, { volume: 80, reverb: 10 });

    const whine = pickup(song, WHINE_BEATS, "V");
    const whined = melodic(whine, 4, 0, s.leadOctave);
    const steps = 16;
    for (const [ch, base] of swarmOf(s)) {
      for (let i = 0; i < steps; i += 1) bend(whine, ch, (WHINE_BEATS * i) / steps, clampBend(WHINE_FROM + base + ((WHINE_TO - WHINE_FROM) * i) / steps));
      note(whine, ch, 0, WHINE_BEATS - 0.02, whined, 70, { exact: true });
    }
    let t = 0;
    for (let k = 0; t < WHINE_BEATS - 1e-9; k += 1) {
      note(whine, DRUMS, t, 0.1, DR.hat, 30 + 50 * (t / WHINE_BEATS), { exact: true });
      t += 0.25 / (1 + k);
    }

    if (s.mythic) {
      const bars = mythicBars(s, WHINE_BEATS, SILENCE_BEATS);
      const swarm = section(song, "intro", bars, Array.from({ length: bars }, (_, bar) => SWARM_PROG[bar % SWARM_PROG.length]));
      settle(swarm, s);
      drift(swarm);
      for (const span of swarm.spans) {
        const midi = melodic(swarm, span.chord.root, span.t, s.leadOctave - 1);
        buzz(swarm, s, span.t, span.beats, midi, 88, buzzStep);
      }
      pulse(swarm, { ch: BASS, step: 0.25, octave: -2, vel: 90, accent: [1, 0.6, 0.8, 0.6] });
      for (let at = 0; at < swarm.beats - 1e-9; at += 0.125) note(swarm, DRUMS, at, 0.1, DR.hat, at % 0.25 === 0 ? 80 : 46, { exact: true });
    }

    const sec = section(song, "intro", s.bars, s.prog);
    settle(sec, s);
    drift(sec);
    let at = 0;
    for (const [degree, beats] of s.melody) {
      buzz(sec, s, at, beats, melodic(sec, degree, at, s.leadOctave), 88, buzzStep);
      at += beats;
    }
    pulse(sec, { ch: BASS, step: 0.5, octave: -2, vel: 88, accent: [1, 0.6] });
    for (let h = 0; h < sec.beats - 1e-9; h += 0.25) note(sec, DRUMS, h, 0.1, DR.hat, h % 1 === 0 ? 72 : 44, { exact: true });
    setGlint(sec);
    s.extra?.(sec, s);

    const end = pickup(song, SILENCE_BEATS, "I");
    settle(end, s);
    const tonic = s.melody[s.melody.length - 1][0];
    const stab = melodic(end, tonic, 0, s.leadOctave);
    for (const [ch] of swarmOf(s)) note(end, ch, 0, STAB_BEATS, stab, 100, { exact: true });
    bass(end, { ch: BASS, pattern: [[0, "R", STAB_BEATS, 1]], vel: 96 });
    note(end, DRUMS, 0, 0.1, DR.hat, 90, { exact: true });

    return { song };
  },
};
