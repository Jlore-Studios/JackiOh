// The heist family's card intros (R1352, R5834000): a crew on brushes. It slips in on a swirl of brush
// snare, sneaks along a walking bass with muted offbeat chicks and brushes under its own muted-trumpet
// phrase, and ends with the vault shutting: a low thump, one chick and a hat tick, then silence. A Mythic
// restates its phrase a step higher each bar with a whistle doubling it and the hats at double time.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../../gestures.mjs";

/** The brush-roll's length and the vault's, in beats: together one bar, so the music ends on a bar line. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** The contours, rhythms and anchors a heist's phrase takes: a creep down and back. */
const CONTOURS = [[0, -2, -4, -3, -2, 0], [0, -1, -4, -2, -1, 0]];
const RHYTHMS = [[0.5, 0.5, 1, 0.5, 0.5, 1], [1, 0.5, 0.5, 0.5, 0.5, 1]];
const ANCHORS = [4, 5, 3];
/** The closing bar: a slink onto the tonic. */
const ANSWER = [[2, 0.5], [1, 0.5], [-1, 1], [0, 2]];
/** A Mythic's bars climb through these chords, a step higher in the phrase each bar. */
const CLIMB = ["I", "IV", "VI", "V"];
/** The brushes: a soft kick, a swish on the off-beats, the snare brushed on two and four. */
const BRUSH = [
  [0, DR.kick, 36], [0.5, DR.pedal, 34], [1, DR.snare, 48], [1.5, DR.pedal, 34],
  [2, DR.kick, 30], [2.5, DR.pedal, 34], [3, DR.snare, 48], [3.5, DR.pedal, 34],
];
/** A Mythic's hats at double time, between the same snare. */
const BRUSH_FAST = [
  [0, DR.kick, 38], [1, DR.snare, 50], [2, DR.kick, 32], [3, DR.snare, 50],
  ...Array.from({ length: 16 }, (_, i) => [i * 0.25, DR.pedal, i % 2 === 0 ? 38 : 28]),
];

/** The card's own phrase: a bar of its contour and rhythm, then the answer. */
function phrase(s) {
  const r = rng(seedOf(`intro:${s.card.card}:heist`));
  const contour = r.pick(CONTOURS);
  const rhythm = r.pick(RHYTHMS);
  const anchor = r.pick(ANCHORS);
  const motif = contour.map((step, i) => [anchor + step, rhythm[i]]);
  return { motif, notes: [...motif, ...ANSWER] };
}

export function heistIntro(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: the heist family plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode), swing: 0.06 });
  song.reverb = { room: 0.35, damp: 0.6, width: 0.7, level: 0.4 };
  const { motif, notes } = phrase(s);
  const octave = octaveFor(song.key, notes, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 30 });
  instrument(song, 1, s.palette.second, { volume: 78, pan: 40, reverb: 30 });
  instrument(song, 2, s.palette.bass, { volume: 90, pan: 64, reverb: 15 });
  instrument(song, 3, s.palette.color, { volume: 62, pan: 86, reverb: 50 });
  instrument(song, DRUMS, KIT.brush, { volume: 84, reverb: 25 });
  if (s.mythic) instrument(song, 4, GM.whistle, { volume: 66, pan: 80, reverb: 40 });

  // Brush-roll: a swirl of brushed snare swelling over a beat, two hat ticks.
  const roll = pickup(song, OPEN_BEATS, "V");
  for (let i = 0; i < 4; i += 1) note(roll, DRUMS, i * 0.25, 0.25, DR.snare, 22 + i * 12, { exact: true });
  note(roll, DRUMS, 0, 0.25, DR.pedal, 40);
  note(roll, DRUMS, 0.5, 0.25, DR.pedal, 40);

  if (s.mythic) {
    const bars = mythicBars(s, OPEN_BEATS, END_BEATS);
    const sec = section(song, "intro", bars, CLIMB);
    const climbing = [];
    for (let bar = 0; bar < bars; bar += 1) for (const [degree, beats] of motif) climbing.push([degree + (bar % CLIMB.length), beats]);
    line(sec, { ch: 0, notes: climbing, octave, vel: 96 });
    line(sec, { ch: 4, notes: climbing, octave: octave + 1, vel: 60 });
    sneak(sec);
    drums(sec, { pattern: BRUSH_FAST });
  }

  // The sneak: the phrase over a walking bass, muted chicks on the off-beats and the brushes.
  const body = section(song, "intro", s.bars, s.prog);
  line(body, { ch: 0, notes, octave, vel: 92 });
  sneak(body);
  drums(body, { pattern: BRUSH });

  // Vault-shut: a low thump with one chick and a hat tick, then silence.
  const vault = pickup(song, END_BEATS, "I");
  note(vault, 2, 0, 1.2, pitch(vault.k, 0, -2), 92, { exact: true });
  comp(vault, { ch: 1, hits: [[0, 0.2, 1]], center: 60, vel: 62 });
  note(vault, DRUMS, 0, 0.25, DR.pedal, 54);

  return { song };
}

/** The crew's body: a walking bass in quarters and muted chicks on every off-beat. */
function sneak(sec) {
  bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "3", 0.9, 0.8], [2, "5", 0.9, 0.85], [3, "A", 0.9, 0.8]], vel: 74, octave: -2 });
  comp(sec, { ch: 1, hits: [[0.5, 0.2, 0.9], [1.5, 0.2, 0.8], [2.5, 0.2, 0.9], [3.5, 0.2, 0.8]], center: 60, vel: 54 });
}

export const FAMILY = {
  id: "heist",
  palette: { lead: GM.mutedTrumpet, second: GM.nylon, bass: GM.fingerBass, color: GM.bells, style: "sneak", modes: ["dorian", "minor"], feel: "fast", center: 66 },
  descriptors: { opening: "brush-roll", ending: "vault-shut", accompaniment: "sneak", meters: [4], forces: "muted guitars and brushes" },
  build: heistIntro,
};
