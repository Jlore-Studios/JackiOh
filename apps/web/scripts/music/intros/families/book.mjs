// The book family's card intros (R1352, R5827000, R5833003): two-voice harpsichord
// counterpoint. A subject stated alone, a sixteenth-note countersubject against its answer
// a fifth up over a walking bassoon, opened by a trill flourish and closed by a spread
// tonic with a Picardy third. No timpani, cymbal riser, brass, choir, orchestra hit,
// trombone or crash2 anywhere: the loudest stroke is a quill plucking twice.

import { GM, chordAt, createSong, instrument, melodic, note, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5833003: the opening this family declares, a rising scale into a trill. */
export const BOOK_OPENING = "book-trill-flourish";
/** R5833003: the ending this family declares, a spread tonic with a Picardy third. */
export const BOOK_ENDING = "book-picardy-spread";
/** R5833003: the accompaniment this family declares, subject against answer over bass. */
export const BOOK_ACCOMPANIMENT = "book-two-voice-counterpoint";

/** R5833003: the flourish's and the spread's lengths in seconds (CLAUDE.md rule 9). */
export const BOOK_OPEN_S = 1.2;
export const BOOK_END_S = 1.2;

/** R5833003: the channels, one voice each. */
export const BOOK_CH = { lead: 0, answer: 1, bass: 2, organ: 3 };

/**
 * R5833003: the subjects, four beats each of [degree, beats]. No six of their onsets in a
 * row match an INTRO_CONTOURS shape, and the answer is the same shape a fifth up.
 */
const SUBJECTS = [
  [[0, 0.5], [2, 0.5], [4, 0.5], [2, 0.5], [5, 1], [4, 0.5], [3, 0.5]],
  [[4, 1], [3, 0.5], [2, 0.5], [1, 0.5], [2, 0.5], [0, 1]],
  [[0, 0.25], [1, 0.25], [2, 0.25], [3, 0.25], [4, 0.5], [0, 0.5], [4, 0.5], [2, 0.5], [0, 1]],
  [[0, 1], [4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [2, 0.5], [0, 0.5]],
];
/** R5833003: the countersubject, sixteen sixteenths cadencing on the tonic. */
const COUNTERSUBJECT = [7, 6, 5, 6, 4, 5, 3, 4, 2, 3, 1, 2, 3, 1, 2, 0];

/** R5833003: the seconds of the opening and the ending, in beats of the card's tempo. */
const beatsFor = (seconds, bpm) => Math.max(1, Math.round((seconds * bpm) / 60));

/** R5833003: a whole file's seconds, its ending `end` beats and a Mythic's preface counted, ring-out included. */
const fileSeconds = (s, open, end) =>
  ((open + (s.mythic ? mythicBars(s, open, end) * s.bpb : 0) + s.bars * s.bpb + end) * 60) / s.bpm + s.limits.tailS;

/**
 * R5833003, R631: the ending's length in beats, its `natural` beats held on to the next bar line so
 * the music hands off on one, or cut back to the bar line before when holding would push the file
 * past its cap (a Legendary's INTRO_LEGENDARY_MAX_S, a Mythic's INTRO_MAX_S).
 */
function heldToBar(s, open, natural) {
  const up = natural + ((s.bpb - ((open + natural) % s.bpb)) % s.bpb);
  const cap = s.mythic ? s.limits.maxS : s.limits.legendaryMaxS;
  return up - s.bpb >= 1 && fileSeconds(s, open, up) > cap + 1e-9 ? up - s.bpb : up;
}

/** R5833003: one voice stating notes of [degree, beats] from beat `at`. */
function voice(sec, ch, notes, octave, vel, at = 0) {
  let t = at;
  for (const [deg, beats] of notes) {
    note(sec, ch, t, beats * 0.92, melodic(sec, deg, t, octave), vel);
    t += beats;
  }
}

/** R5833003: the opening, a rising thirty-second scale into a trill on the tonic. */
function bookFlourish(song, octave) {
  const beats = beatsFor(BOOK_OPEN_S, song.bpm);
  const sec = pickup(song, beats, "I");
  for (let i = 0; i < 8; i += 1) {
    note(sec, BOOK_CH.lead, i * 0.125, 0.11, melodic(sec, i, 0, octave), 56 + i * 4, { exact: true });
  }
  for (let t = 1; t < beats - 1e-9; t += 0.125) {
    const high = Math.round((t - 1) / 0.125) % 2 === 0;
    note(sec, BOOK_CH.lead, t, 0.11, melodic(sec, high ? 1 : 0, t, octave), 72, { exact: true });
  }
}

/**
 * R5833003: the body, the subject alone in bar 0, then the countersubject against the
 * answer a fifth up (an octave lower) over a walking bassoon of eighths ending on the
 * tonic. A Mythic's organ holds the subject in augmentation through both bars.
 */
function bookBody(sec, s, subject, octave, mythic) {
  voice(sec, BOOK_CH.lead, subject, octave, 90);
  voice(sec, BOOK_CH.lead, COUNTERSUBJECT.map((deg) => [deg, 0.25]), octave, 70, s.bpb);
  voice(sec, BOOK_CH.answer, subject.map(([deg, beats]) => [deg + 4, beats]), octave - 1, 76, s.bpb);
  const bar = s.bpb;
  [0, 2].forEach((half, h) => {
    const root = chordAt(sec, bar + half).root;
    [root, root + 2, root + 4, h === 1 ? 0 : root + 2].forEach((deg, i) => {
      note(sec, BOOK_CH.bass, bar + half + i * 0.5, 0.45, melodic(sec, deg, bar + half + i * 0.5, -1), 72);
    });
  });
  if (mythic) {
    voice(sec, BOOK_CH.organ, subject.map(([deg, beats]) => [deg, beats * 2]), octave, 54);
  }
}

/**
 * R5833003: a Mythic's preface of as many bars as hold its file past every Legendary's, a
 * fugue exposition: the voice alone, then the answer a fifth up.
 */
function bookPreface(song, s, bars, subject, octave) {
  const sec = section(song, "intro", bars, Array.from({ length: bars }, () => "I"));
  for (let bar = 0; bar < bars; bar += 1) {
    if (bar % 2 === 0) voice(sec, BOOK_CH.lead, subject, octave, 84, bar * s.bpb);
    else voice(sec, BOOK_CH.answer, subject.map(([deg, beats]) => [deg + 4, beats]), octave - 1, 76, bar * s.bpb);
  }
}

/**
 * R5833003: the ending, a spread arpeggiated tonic with a Picardy third in a minor key,
 * over a pedal tonic when Mythic, held on to the bar line `e` beats in (R631).
 */
function bookEnding(song, s, octave, e) {
  const sec = pickup(song, e, "I");
  const minor = sec.k.mode !== "major";
  const tones = [pitch(sec.k, 0, octave), pitch(sec.k, 2, octave) + (minor ? 1 : 0), pitch(sec.k, 4, octave), pitch(sec.k, 7, octave)];
  tones.forEach((midi, i) => {
    note(sec, BOOK_CH.lead, i * 0.25, 0.3, midi, 76, { exact: true });
  });
  note(sec, BOOK_CH.lead, 0.75, e - 0.8, tones[3], 70);
  if (s.mythic) note(sec, BOOK_CH.bass, 0, e - 0.05, pitch(sec.k, 0, -1), 66);
}

/** R5833003: a book intro, counterpoint stated, answered, and closed with a Picardy third. */
export function bookBuild(s) {
  if (s.bpb !== 4) throw new Error(`intro ${s.card.card}: the book family plays in 4, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { room: 0.7, damp: 0.4, width: 0.9, level: 0.5 } : { room: 0.65, damp: 0.45, width: 0.9, level: 0.42 };
  const r = rng(seedOf(`book:${s.card.card}`));
  const subject = r.pick(SUBJECTS);
  const octave = octaveFor(song.key, subject, s.palette.center);
  instrument(song, BOOK_CH.lead, s.palette.lead, { volume: 92, pan: 64, reverb: 45 });
  instrument(song, BOOK_CH.answer, s.palette.second, { volume: 80, pan: 44, reverb: 45 });
  instrument(song, BOOK_CH.bass, s.palette.bass, { volume: 78, pan: 64, reverb: 35 });
  if (s.mythic) instrument(song, BOOK_CH.organ, GM.churchOrgan, { volume: 62, pan: 72, reverb: 60 });

  bookFlourish(song, octave);
  const openBeats = beatsFor(BOOK_OPEN_S, s.bpm);
  const endBeats = heldToBar(s, openBeats, beatsFor(BOOK_END_S, s.bpm));
  if (s.mythic) bookPreface(song, s, mythicBars(s, openBeats, endBeats), subject, octave);
  const sec = section(song, "intro", s.bars, s.prog);
  bookBody(sec, s, subject, octave, s.mythic);
  bookEnding(song, s, octave, endBeats);
  return { song };
}

export const FAMILY = {
  id: "book",
  palette: { lead: GM.harpsichord, second: GM.harpsichord, bass: GM.bassoon, color: GM.churchOrgan, style: "book-counterpoint", modes: ["harmonic", "dorian", "major"], feel: "mid", center: 69 },
  descriptors: { opening: BOOK_OPENING, ending: BOOK_ENDING, accompaniment: BOOK_ACCOMPANIMENT, meters: [4], forces: "harpsichord, bassoon and organ" },
  build: bookBuild,
};
