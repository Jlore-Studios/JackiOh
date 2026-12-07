// The robot family's card intros (R1352, R5834003): saws and a drum machine. It boots with a beat of
// crystal sixteenths over a kick, runs a servo's arpeggio, pulse and four-on-the-floor under its own
// phrase, and powers down in a falling run of blips into one last stab. No timpani, cymbal or orchestra hit.
// A Mythic restates its phrase a step higher each bar with the arpeggio at double time and a second saw.

import { DR, DRUMS, GM, KIT, arp, createSong, drums, instrument, line, note, pad, pulse, section } from "../../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../../gestures.mjs";

/** The boot-up's length and the power-down's, in beats: together one bar, so the music ends on a bar line. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** The contours, rhythms and anchors a robot's phrase takes (degrees of the key, six notes to a bar of 4/4). */
const CONTOURS = [[0, 3, 5, 3, 2, 0], [0, 2, 5, 4, 2, 1]];
const RHYTHMS = [[0.5, 0.5, 1, 0.5, 0.5, 1], [0.75, 0.25, 1, 0.5, 0.5, 1]];
const ANCHORS = [0, 2, -1];
/** The closing bar: a short descent onto the tonic. */
const ANSWER = [[5, 0.5], [3, 0.5], [1, 1], [0, 2]];
/** A Mythic's bars climb through these chords, a step higher in the phrase each bar. */
const CLIMB = ["I", "VI", "IV", "V"];
/** The drum machine: four on the floor, claps on two and four, hats between. */
const MACHINE = [
  [0, DR.kick, 90], [1, DR.kick, 82], [2, DR.kick, 90], [3, DR.kick, 82],
  [1, DR.clap, 66], [3, DR.clap, 66],
  [0.5, DR.hat, 46], [1.5, DR.hat, 46], [2.5, DR.hat, 46], [3.5, DR.hat, 46],
];
/** A Mythic's machine doubles its hats. */
const MACHINE_FAST = [...MACHINE, ...[0.25, 0.75, 1.25, 1.75, 2.25, 2.75, 3.25, 3.75].map((t) => [t, DR.hat, 30])];

/** The card's own phrase: a bar of its contour and rhythm, then the answer. */
function phrase(s) {
  const r = rng(seedOf(`intro:${s.card.card}:robot`));
  const contour = r.pick(CONTOURS);
  const rhythm = r.pick(RHYTHMS);
  const anchor = r.pick(ANCHORS);
  const motif = contour.map((step, i) => [anchor + step, rhythm[i]]);
  return { motif, notes: [...motif, ...ANSWER] };
}

export function robotIntro(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: the robot family plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode), humanize: 0 });
  song.reverb = { room: 0.3, damp: 0.55, width: 0.7, level: 0.4 };
  const { motif, notes } = phrase(s);
  const octave = octaveFor(song.key, notes, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 25 });
  instrument(song, 1, s.palette.second, { volume: 70, pan: 44, reverb: 30 });
  instrument(song, 2, s.palette.bass, { volume: 90, pan: 64, reverb: 10 });
  instrument(song, 3, s.palette.color, { volume: 74, pan: 84, reverb: 40 });
  instrument(song, DRUMS, KIT.tr808, { volume: 88, reverb: 15 });
  if (s.mythic) instrument(song, 5, GM.saw, { volume: 66, pan: 30, reverb: 30 });

  // Boot-up: one beat of crystal sixteenths climbing the dominant chord over a kick.
  const boot = pickup(song, OPEN_BEATS, "V");
  arp(boot, { ch: 3, step: 0.25, pattern: [0, 1, 2, 3], center: s.palette.center, vel: 60, accent: [0.5, 0.65, 0.8, 1], gate: 0.5 });
  note(boot, DRUMS, 0, 0.25, DR.kick, 92);

  if (s.mythic) {
    const bars = mythicBars(s, OPEN_BEATS, END_BEATS);
    const sec = section(song, "intro", bars, CLIMB);
    const climbing = [];
    for (let bar = 0; bar < bars; bar += 1) for (const [degree, beats] of motif) climbing.push([degree + (bar % CLIMB.length), beats]);
    line(sec, { ch: 0, notes: climbing, octave, vel: 96 });
    line(sec, { ch: 5, notes: climbing, octave: octave + 1, vel: 58 });
    arp(sec, { ch: 3, step: 0.125, pattern: [0, 2, 1, 3, 2, 4, 3, 5], center: s.palette.center - 5, vel: 46, accent: [1, 0.6, 0.8, 0.6], gate: 0.5 });
    pulse(sec, { ch: 2, step: 0.25, octave: -2, vel: 72, accent: [1, 0.6, 0.8, 0.6], gate: 0.5 });
    pad(sec, { ch: 1, center: 58, vel: 36 });
    drums(sec, { pattern: MACHINE_FAST });
  }

  // The servo: the phrase over a sixteenth arpeggio, an eighth-note pulse and the machine.
  const body = section(song, "intro", s.bars, s.prog);
  line(body, { ch: 0, notes, octave, vel: 92 });
  arp(body, { ch: 3, step: 0.25, pattern: [0, 2, 1, 2, 3, 2, 1, 2], center: s.palette.center - 5, vel: 44, accent: [1, 0.6, 0.8, 0.6], gate: 0.5 });
  pulse(body, { ch: 2, step: 0.5, octave: -2, vel: 70, accent: [1, 0.6], gate: 0.5 });
  pad(body, { ch: 1, center: 58, vel: 34 });
  drums(body, { pattern: MACHINE });

  // Power-down: a run of blips falling the scale, then one stab on the lead and the bass root, and silence.
  const down = pickup(song, END_BEATS, "I");
  for (let i = 0; i < 8; i += 1) note(down, 3, i * 0.25, 0.2, pitch(down.k, 7 - i, 1), 64 - i * 4, { exact: true });
  note(down, 0, 2, 0.9, pitch(down.k, 0, octave), 94, { exact: true });
  note(down, 2, 2, 0.9, pitch(down.k, 0, -2), 86, { exact: true });
  note(down, DRUMS, 2, 0.25, DR.kick, 84);

  return { song };
}

export const FAMILY = {
  id: "robot",
  palette: { lead: GM.square, second: GM.polysynth, bass: GM.synthBass2, color: GM.crystal, style: "servo", modes: ["dorian", "minor"], feel: "fast", center: 70 },
  descriptors: { opening: "boot-up", ending: "power-down", accompaniment: "servo", meters: [4], forces: "saws and drum machine" },
  build: robotIntro,
};
