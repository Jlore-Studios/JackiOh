// The Drone Core family's card intros (R5829001, after R1883000): a swarm. Two saws a few cents
// apart buzz the tune over a pulsing synth bass and hats, a whine rising in pitch opens it and
// everything cuts to silence on one stab at the end. No timpani, no cymbal, no orchestra hit and no
// brass: the orchestral wrapper is not used. A Mythic's swarm grows a third saw and a faster pulse.

import { DR, DRUMS, GM, KIT, bend, bass, createSong, instrument, melodic, note, pulse, section } from "../../compose.mjs";
import { key } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup, setGlint } from "../gestures.mjs";

/** R5829001: the swarm's opening, a whine climbing in pitch over a quickening pulse. */
export const WHINE_OPENING = "rising-whine";
/** R5829001: the swarm's ending, one stab and then nothing. */
export const SILENCE_ENDING = "cut-to-silence";

/** R5829001: the whine's length and the ending's, in beats (the ending fills the bar the whine began). */
const WHINE_BEATS = 1;
const SILENCE_BEATS = 3;
/** R5829001: how far a swarm's saws sit from true, in pitch-bend units (8192 is two semitones; this is about 17 cents). */
const DETUNE = 700;
/** R5829001: the slow wobble the second saw drifts through, in bend units and cycles per beat. */
const DRIFT_DEPTH = 350;
const DRIFT_PER_BEAT = 0.5;
/** R5829001: the buzz re-strikes a held note this often, in beats, and a Mythic's twice as often. */
const BUZZ_BEATS = 0.125;
const MYTHIC_BUZZ_BEATS = 0.0625;
/** R5829001: the stab's length in beats, before the silence. */
const STAB_BEATS = 0.35;
/** R5829001: the whine's bend range, a whole tone up from a whole tone down, in bend units. */
const WHINE_FROM = -8192;
const WHINE_TO = 8191;
/** R5829001: the Mythic's swarm climbs these chords, a bar each, and starts over past the last. */
const SWARM_PROG = ["i", "VII", "VI", "V+"];

// The channels: the lead saw, its detuned twin, the bass, a Mythic's third saw, the set's glint.
const SAW = 0;
const TWIN = 1;
const BASS = 2;
const THIRD = 3;
const GLINT = 6;

const clampBend = (v) => Math.max(-8192, Math.min(8191, Math.round(v)));

/** The saws of the swarm that sound: the lead, its twin, and a Mythic's third, each with its own detune. */
const swarmOf = (s) => (s.mythic ? [[SAW, 0], [TWIN, DETUNE], [THIRD, -DETUNE]] : [[SAW, 0], [TWIN, DETUNE]]);

/** The saws drift: the twin wobbles slowly about its detune across `sec`; the others hold theirs. */
function drift(sec) {
  for (let t = 0; t < sec.beats - 1e-9; t += 1 / 8) bend(sec, TWIN, t, clampBend(DETUNE + DRIFT_DEPTH * Math.sin(2 * Math.PI * DRIFT_PER_BEAT * t)));
}

/** Every saw's detune set back to rest where `sec` begins. */
function settle(sec, s, at = 0) {
  for (const [ch, base] of swarmOf(s)) bend(sec, ch, at, base);
}

/** A held note buzzed by every saw of the swarm: re-struck every `step` beats and fading across its length. */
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

    // The opening: one note whined up through a tone by every saw, over hats that quicken.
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

    // A Mythic's swarm: the saws droning the chords of its climb, thickened and buzzing, under a pulse twice as fast.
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

    // The melody: every saw buzzing each note in step, the bass pulsing eighths and the hats ticking sixteenths.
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

    // The ending: one stab on the tonic from every saw and the bass, and then nothing to the bar line.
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
