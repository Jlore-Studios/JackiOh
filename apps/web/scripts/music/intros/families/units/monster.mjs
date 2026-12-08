// The monster family's card intros (R1352, R5834002): low brass and taiko.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, roots, section } from "../../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../../theory.mjs";
import { droop, mythicBars, octaveFor, pickup } from "../../gestures.mjs";

/** The stomp's and crush's lengths in beats, one bar together. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** The phrase's contours, rhythms and anchors; it sinks. */
const CONTOURS = [[0, -3, -5, -4, -3, 0], [0, -2, -5, -3, -2, 0]];
const RHYTHMS = [[1, 0.5, 0.5, 0.5, 0.5, 1], [0.5, 0.5, 1, 1, 0.5, 0.5]];
const ANCHORS = [4, 3, 5];
/** The closing bar. */
const ANSWER = [[1, 1], [-1, 0.5], [-3, 0.5], [0, 2]];
/** A Mythic's chords, a step higher each bar. */
const CLIMB = ["I", "III", "IV", "V"];
/** The lurch's tom figure. */
const LURCH = [[0, DR.floorTom, 92], [1.5, DR.tomLo, 76], [2.25, DR.tomMid, 70], [3.5, DR.floorTom, 80]];
const LURCH_HEAVY = [...LURCH, [1, DR.floorTom, 70], [2, DR.floorTom, 84], [3, DR.tomLo, 70]];

/** The card's own phrase and its answer. */
function phrase(s) {
  const r = rng(seedOf(`intro:${s.card.card}:monster`));
  const contour = r.pick(CONTOURS);
  const rhythm = r.pick(RHYTHMS);
  const anchor = r.pick(ANCHORS);
  const motif = contour.map((step, i) => [anchor + step, rhythm[i]]);
  return { motif, notes: [...motif, ...ANSWER] };
}

export function monsterIntro(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: the monster family plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.8, damp: 0.5, width: 0.9, level: 0.6 };
  const { motif, notes } = phrase(s);
  const octave = octaveFor(song.key, notes, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 45 });
  instrument(song, 1, s.palette.second, { volume: 84, pan: 52, reverb: 50 });
  instrument(song, 2, s.palette.bass, { volume: 92, pan: 64, reverb: 30 });
  instrument(song, 3, s.palette.color, { volume: 64, pan: 70, reverb: 40 });
  instrument(song, 4, GM.taiko, { volume: 96, pan: 64, reverb: 60 });
  instrument(song, DRUMS, KIT.room, { volume: 90, reverb: 55 });
  if (s.mythic) instrument(song, 5, GM.tuba, { volume: 86, pan: 58, reverb: 45 });

  const stomp = pickup(song, OPEN_BEATS, "I");
  const root = pitch(stomp.k, 0, -2);
  note(stomp, 4, 0, 0.5, root, 100, { exact: true });
  note(stomp, 4, 0.5, 0.5, root, 88, { exact: true });
  note(stomp, 2, 0, 1, root, 90);
  note(stomp, DRUMS, 0, 0.25, DR.floorTom, 96);

  if (s.mythic) {
    const bars = mythicBars(s, OPEN_BEATS, END_BEATS);
    const sec = section(song, "intro", bars, CLIMB);
    const climbing = [];
    for (let bar = 0; bar < bars; bar += 1) for (const [degree, beats] of motif) climbing.push([degree + (bar % CLIMB.length), beats]);
    line(sec, { ch: 0, notes: climbing, octave: octave - 1, vel: 98 });
    line(sec, { ch: 5, notes: climbing, octave: octave - 2, vel: 80 });
    comp(sec, { ch: 1, hits: [[0, 0.6, 1], [1.5, 0.3, 0.7], [2.25, 0.3, 0.7], [3.5, 0.4, 0.6]], center: 50, vel: 70 });
    roots(sec, { ch: 4, octave: -2, vel: 90, hits: [[0, 0.5, 1], [1, 0.5, 0.8], [2, 0.5, 0.9], [3, 0.5, 0.8]] });
    bass(sec, { ch: 2, pattern: [[0, "R", 1.4, 1], [1.5, "R", 0.4, 0.8], [2.25, "5", 1.5, 0.9]], vel: 84, octave: -2 });
    drums(sec, { pattern: LURCH_HEAVY });
  }

  const body = section(song, "intro", s.bars, s.prog);
  line(body, { ch: 0, notes, octave, vel: 94 });
  comp(body, { ch: 1, hits: [[0, 0.6, 1], [1.5, 0.3, 0.7], [2.25, 0.3, 0.7], [3.5, 0.4, 0.6]], center: 52, vel: 62 });
  bass(body, { ch: 2, pattern: [[0, "R", 1.4, 1], [1.5, "R", 0.4, 0.8], [2.25, "5", 1.5, 0.9]], vel: 78, octave: -2 });
  roots(body, { ch: 3, octave: -2, vel: 38 });
  drums(body, { pattern: LURCH });

  const crush = pickup(song, END_BEATS, "I");
  note(crush, 0, 0, 2.5, pitch(crush.k, 0, octave), 98, { exact: true });
  note(crush, 2, 0, 2.5, root, 92, { exact: true });
  note(crush, 4, 0, 1.5, root, 104, { exact: true });
  note(crush, DRUMS, 0, 0.25, DR.kick, 104);
  droop(crush, 0, 0.5);

  return { song };
}

export const FAMILY = {
  id: "monster",
  palette: { lead: GM.bassoon, second: GM.trombone, bass: GM.contrabass, color: GM.bassLead, style: "lurch", modes: ["phrygian", "minor"], feel: "slow", center: 50 },
  descriptors: { opening: "stomp", ending: "crush", accompaniment: "lurch", meters: [4], forces: "low brass and taiko" },
  build: monsterIntro,
};
