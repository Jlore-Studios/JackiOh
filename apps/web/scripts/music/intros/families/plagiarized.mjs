// The plagiarized family's card intros (R1352, R5827000, R5833002): a quotation collage
// that gets caught. A borrowed voice states a stolen public-domain phrase, a second
// borrowed voice doubles it, and halfway through the second bar a police whistle cuts it
// off; a trombone then droops the tonic. No timpani, cymbal riser, brass, choir,
// orchestra hit, or crash2 anywhere: the only crash is the gong that never comes.

import { GM, bend, createSong, instrument, melodic, note, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5833002: the opening this family declares, the needle sticking on the first note. */
export const PLAG_OPENING = "plagiarized-copy-stutter";
/** R5833002: the ending this family declares, the trombone caught mid-theft and sagging. */
export const PLAG_ENDING = "plagiarized-caught-droop";
/** R5833002: the accompaniment this family declares, stolen phrases in borrowed voices. */
export const PLAG_ACCOMPANIMENT = "plagiarized-collage-quote";

/** R5833002: the stutter's and the droop's lengths in seconds (CLAUDE.md rule 9). */
export const PLAG_OPEN_S = 1.2;
export const PLAG_END_S = 1.2;

/** R5833002: the channels, one voice each. */
export const PLAG_CH = { lead: 0, double: 1, bass: 2, whistle: 3, trombone: 4 };

/**
 * R5833002: the stolen phrases, each eight beats of [degree, beats] in the mode they were
 * written in. All five are public domain: an anthem, a lullaby, a round, a canon's
 * ground and a fateful knock. No six of their onsets in a row match an INTRO_CONTOURS shape.
 */
const STOLEN = [
  { name: "joy", mode: "major", notes: [[2, 1], [2, 1], [3, 1], [4, 1], [4, 1], [3, 1], [2, 1], [1, 1]] },
  { name: "twinkle", mode: "major", notes: [[0, 1], [0, 1], [4, 1], [4, 1], [5, 1], [5, 1], [4, 2]] },
  { name: "jacques", mode: "major", notes: [[0, 1], [1, 1], [2, 1], [0, 1], [0, 1], [1, 1], [2, 1], [0, 1]] },
  { name: "pachelbel", mode: "major", notes: [[0, 1], [4, 1], [5, 1], [2, 1], [3, 1], [0, 1], [3, 1], [4, 1]] },
  { name: "fifth", mode: "minor", notes: [[4, 0.5], [4, 0.5], [4, 0.5], [2, 2.5], [3, 0.5], [3, 0.5], [3, 0.5], [1, 2.5]] },
];
/** R5833002: the borrowed voices the seed picks the collage double (and a Mythic's second theft) from. */
const BORROWED = [GM.harpsichord, GM.musicBox, GM.dulcimer, GM.fiddle, GM.vibes];

/** R5833002: the stutter's step and a Mythic's longer stutter, in beats and notes. */
const STUTTER_STEP = 0.125;
const STUTTER_NOTES = 3;
const STUTTER_NOTES_MYTHIC = 6;
/** R5833002: where the cut lands in the body, in beats, and the whistle's notes. */
const CUT_BEAT = 6;
const WHISTLE_AT = [0, 0.25];
const WHISTLE_DUR = 0.2;
/** R5833002: the droop's depth, in bend units, and its steps back to rest. */
const DROOP_BEND = -4096;
const DROOP_STEPS = 12;

/** R5833002: the seconds of the opening and the ending, in beats of the card's tempo. */
const beatsFor = (seconds, bpm) => Math.max(1, Math.round((seconds * bpm) / 60));

/** R5833002: a whole file's seconds, its ending `end` beats and a Mythic's preface counted, ring-out included. */
const fileSeconds = (s, open, end) =>
  ((open + (s.mythic ? mythicBars(s, open, end) * s.bpb : 0) + s.bars * s.bpb + end) * 60) / s.bpm + s.limits.tailS;

/**
 * R5833002, R631: the droop's length in beats, its `natural` beats held on to the next bar line so
 * the music hands off on one, or cut back to the bar line before when holding would push the file
 * past its cap (a Legendary's INTRO_LEGENDARY_MAX_S, a Mythic's INTRO_MAX_S).
 */
function droopToBar(s, open, natural) {
  const up = natural + ((s.bpb - ((open + natural) % s.bpb)) % s.bpb);
  const cap = s.mythic ? s.limits.maxS : s.limits.legendaryMaxS;
  return up - s.bpb >= 1 && fileSeconds(s, open, up) > cap + 1e-9 ? up - s.bpb : up;
}

/** R5833002: the hardcoded progression under the theft, major or minor by the song's key. */
const theftProg = (mode) => (mode === "minor" ? ["i", ["V+", "i"]] : ["I", ["V", "I"]]);

/** R5833002: a whistle blast, two short notes of one pitch. */
function whistle(sec, at, deg, octave) {
  for (const off of WHISTLE_AT) {
    note(sec, PLAG_CH.whistle, at + off, WHISTLE_DUR, melodic(sec, deg, at, octave + 1), 95, { exact: true });
  }
}

/** R5833002: the opening, the needle sticking on the phrase's first note. */
function plagStutter(song, first, octave, mythic) {
  const sec = pickup(song, beatsFor(PLAG_OPEN_S, song.bpm), "I");
  const count = mythic ? STUTTER_NOTES_MYTHIC : STUTTER_NOTES;
  for (let i = 0; i < count; i += 1) {
    note(sec, PLAG_CH.lead, i * STUTTER_STEP, STUTTER_STEP * 0.8, melodic(sec, first, 0, octave), 70 + i * 8, { exact: true });
  }
}

/**
 * R5833002: one stolen phrase written into a section from its beat 0, stopping at `until`
 * (the cut shortens every note crossing it). Returns the body's last degree for the droop.
 */
function stolenLine(sec, phrase, ch, octave, vel, until) {
  let t = 0;
  let last = phrase[0][0];
  for (const [deg, beats] of phrase) {
    if (t >= until - 1e-9) break;
    note(sec, ch, t, Math.min(beats * 0.92, until - t), melodic(sec, deg, t, octave), vel);
    t += beats;
    last = deg;
  }
  return last;
}

/**
 * R5833002: the body, the stolen bar in the borrowed lead with its collage double, the
 * second half cut off at the second beat, the whistle catching it and a rest after.
 * A Mythic's body first blows the whistle on the preface's theft.
 */
function plagBody(sec, s, phrase, octave, caughtPreface) {
  if (caughtPreface) whistle(sec, 0, 7, octave);
  stolenLine(sec, phrase, PLAG_CH.lead, octave, 92, CUT_BEAT);
  stolenLine(sec, phrase, PLAG_CH.double, octave, 60, CUT_BEAT);
  for (let b = 0; b < CUT_BEAT - 1e-9; b += 1) {
    note(sec, PLAG_CH.bass, b, 0.9, melodic(sec, 0, b, -2), 70);
  }
  whistle(sec, CUT_BEAT, 7, octave);
}

/**
 * R5833002: a Mythic's preface of as many bars as hold its file past every Legendary's,
 * quoting a second stolen phrase in a different borrowed voice. Both get caught.
 */
function plagPreface(song, bars, phrase, voice, octave) {
  const sec = section(song, "intro", bars, theftProg(song.key.mode));
  instrument(song, PLAG_CH.double, voice, { volume: 72, pan: 50, reverb: 45 });
  stolenLine(sec, phrase, PLAG_CH.double, octave, 84, bars * song.beatsPerBar);
}

/**
 * R5833002: the ending, the trombone holding the tonic and sagging a semitone down
 * where the theft gives out, ending soft. A Mythic's droop is twice as long. The sag
 * takes its `natural` beats (or all of `held`, when that is shorter) and the low note
 * holds on to the bar line `held` beats in (R631).
 */
function plagDroop(song, last, octave, natural, held) {
  const sag = Math.min(natural, held);
  const sec = pickup(song, held, "I");
  note(sec, PLAG_CH.trombone, 0, held - 0.05, pitch(sec.k, last, octave - 1), 78);
  for (let i = 0; i <= DROOP_STEPS; i += 1) {
    bend(sec, PLAG_CH.trombone, (sag * i) / DROOP_STEPS, (DROOP_BEND * i) / DROOP_STEPS);
  }
  bend(sec, PLAG_CH.trombone, held + 0.5, 0);
}

/** R5833002: a plagiarized intro, stealing a tune in borrowed voices and getting caught. */
export function plagBuild(s) {
  if (s.bpb !== 4) throw new Error(`intro ${s.card.card}: the plagiarized family plays in 4, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { room: 0.6, damp: 0.45, width: 0.9, level: 0.5 } : { room: 0.55, damp: 0.5, width: 0.9, level: 0.42 };
  const r = rng(seedOf(`plag:${s.card.card}`));
  const first = r.int(0, STOLEN.length - 1);
  const phrase = STOLEN[first].notes;
  const lead = s.card.type === "Spell" ? GM.celesta : GM.trumpet;
  const octave = octaveFor(song.key, phrase, 68);
  instrument(song, PLAG_CH.lead, lead, { volume: 96, pan: 62, reverb: 40 });
  instrument(song, PLAG_CH.double, BORROWED[(first + r.int(0, BORROWED.length - 1)) % BORROWED.length], { volume: 72, pan: 50, reverb: 45 });
  instrument(song, PLAG_CH.bass, GM.contrabass, { volume: 82, pan: 64, reverb: 25 });
  instrument(song, PLAG_CH.whistle, GM.whistle, { volume: 90, pan: 76, reverb: 30 });
  instrument(song, PLAG_CH.trombone, GM.trombone, { volume: 84, pan: 70, reverb: 40 });

  plagStutter(song, phrase[0][0], octave, s.mythic);
  const openBeats = beatsFor(PLAG_OPEN_S, s.bpm);
  const droopBeats = beatsFor(PLAG_END_S, s.bpm) * (s.mythic ? 2 : 1);
  const endBeats = droopToBar(s, openBeats, droopBeats);
  let second = -1;
  if (s.mythic) {
    second = (first + 1 + r.int(0, STOLEN.length - 2)) % STOLEN.length;
    let voice = BORROWED[(second + 1 + r.int(0, BORROWED.length - 2)) % BORROWED.length];
    if (voice === song.channels[PLAG_CH.double].program) voice = BORROWED[(BORROWED.indexOf(voice) + 1) % BORROWED.length];
    plagPreface(song, mythicBars(s, openBeats, endBeats), STOLEN[second].notes, voice, octave);
  }
  const sec = section(song, "intro", s.bars, theftProg(s.mode));
  plagBody(sec, s, phrase, octave, second !== -1);
  plagDroop(song, phrase[phrase.length - 1][0], octave, droopBeats, endBeats);
  return { song };
}

export const FAMILY = {
  id: "plagiarized",
  palette: { lead: GM.trumpet, second: GM.harpsichord, bass: GM.contrabass, color: GM.whistle, style: "plagiarized-collage", modes: ["major", "minor"], feel: "mid", center: 68 },
  descriptors: { opening: PLAG_OPENING, ending: PLAG_ENDING, accompaniment: PLAG_ACCOMPANIMENT, meters: [4], forces: "borrowed voices and a police whistle" },
  build: plagBuild,
};
