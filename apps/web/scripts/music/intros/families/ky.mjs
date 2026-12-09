// The ky family's card intros (R1352, R5827000, R5833000): a music box wound up, chiming, then ringing out.

import { GM, chordAt, createSong, instrument, line, melodic, note, pad, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5833000: the opening. */
export const KY_OPENING = "ky-wind-up";
/** R5833000: the ending. */
export const KY_ENDING = "ky-ring-out";
/** R5833000: the accompaniment. */
export const KY_ACCOMPANIMENT = "ky-chime-echo";

/** R5833000: the wind-up's length in seconds. */
export const KY_OPEN_S = 1.3;
/** R5833000: the ring-out's length in seconds (R631). */
export const KY_END_S = 1.2;

/** R5833000: the channels. */
export const KY_CH = { lead: 0, echo: 1, bells: 2, vibes: 3, pad: 7, windup: 5 };

/** R5833000: wind-up notes, echo lag and echo velocity. */
const WIND_UP_NOTES = 8;
const ECHO_LAG_BEATS = 0.5;
const ECHO_VEL = 0.55;
const RING_OUT_DEGREES = [4, 2, 0];
const RING_OUT_VELS = [64, 56, 48];
const KY_MYTHIC_FALL_BEATS = 3;
const TOWER_CLIMB = ["I", "II", "III", "IV"];

/** Seconds to beats at the card's tempo. */
const beatsFor = (seconds, bpm) => Math.max(1, Math.round((seconds * bpm) / 60));

/** The whole file's seconds. */
const fileSeconds = (s, open, end) =>
  ((open + (s.mythic ? mythicBars(s, open, end) * s.bpb : 0) + s.bars * s.bpb + end) * 60) / s.bpm + s.limits.tailS;

/** R631: the ring-out's beats, rung on to the next bar line unless that passes the file's cap. */
function ringToBar(s, open, natural) {
  const up = natural + ((s.bpb - ((open + natural) % s.bpb)) % s.bpb);
  const cap = s.mythic ? s.limits.maxS : s.limits.legendaryMaxS;
  return up - s.bpb >= 1 && fileSeconds(s, open, up) > cap + 1e-9 ? up - s.bpb : up;
}

/** The family's own melody, a stepwise seeded walk ending on the tonic. */
function ownMelody(s) {
  const r = rng(seedOf(`ky:${s.card.card}:melody`));
  const total = s.bars * s.bpb;
  const notes = [];
  let deg = r.int(0, 4);
  let dir = r.chance(0.5) ? 1 : -1;
  let t = 0;
  while (total - t > 1) {
    const beats = total - t >= 3 && r.chance(0.45) ? 2 : 1;
    notes.push([deg, beats]);
    t += beats;
    if (r.chance(0.25)) dir = -dir;
    deg += dir;
    if (deg < -2) {
      deg = -2;
      dir = 1;
    }
    if (deg > 7) {
      deg = 7;
      dir = -1;
    }
  }
  notes.push([0, total - t]);
  return notes;
}

/** The wind-up, rising celesta notes. */
function kyWindUp(song) {
  const sec = pickup(song, beatsFor(KY_OPEN_S, song.bpm), "I");
  for (let i = 0; i < WIND_UP_NOTES; i += 1) {
    note(sec, KY_CH.windup, (i * sec.beats) / WIND_UP_NOTES, 0.22, pitch(sec.k, i, 1), 40 + i * 6, { exact: true });
  }
}

/** The body: the melody, its celesta echo, bell roots, vibes and a pad. */
function kyBody(sec, s, melody, octave, mythic) {
  line(sec, { ch: KY_CH.lead, notes: melody, octave, vel: 88 });
  for (let i = 0, t = 0; i < melody.length; i += 1) {
    const [deg, beats] = melody[i];
    const at = t + ECHO_LAG_BEATS;
    const left = sec.beats - at;
    if (left > 0.05) {
      note(sec, KY_CH.echo, at, Math.min(beats * 0.9, left), pitch(sec.k, deg, octave + 1), 88 * ECHO_VEL);
      if (mythic) note(sec, KY_CH.vibes, at, Math.min(beats * 0.9, left), pitch(sec.k, deg, octave + 1), 40);
    }
    t += beats;
  }
  for (let bar = 0; bar < sec.bars; bar += 1) {
    const root = chordAt(sec, bar * sec.song.beatsPerBar).root;
    note(sec, KY_CH.bells, bar * sec.song.beatsPerBar, 3.8, pitch(sec.k, root, 0), 62);
    [0, 2, 4].forEach((step, j) => {
      const at = bar * sec.song.beatsPerBar + j;
      note(sec, KY_CH.vibes, at, 0.9, melodic(sec, root + step, at, 0), 50);
    });
  }
  pad(sec, { ch: KY_CH.pad, center: 60, vel: 30 });
}

/** A Mythic's bell-tower preface. */
function kyTower(song, s, bars) {
  const sec = section(song, "intro", bars, Array.from({ length: bars }, (_, bar) => TOWER_CLIMB[bar % TOWER_CLIMB.length]));
  for (let bar = 0; bar < bars; bar += 1) {
    const root = sec.spans[bar].chord.root;
    note(sec, KY_CH.bells, bar * s.bpb, 3.8, pitch(sec.k, root, 0), 66);
    [0, 2, 4, 7, 9, 11, 14, 16].forEach((step, i) => {
      note(sec, KY_CH.windup, bar * s.bpb + i * 0.5, 0.45, pitch(sec.k, root + step, 1), 44 + i * 4);
    });
  }
}

/** The ring-out: a tonic stroke, then falling notes (R631). */
function kyRingOut(song, s, last, beats) {
  const sec = pickup(song, beats, "I");
  const tonic = pitch(sec.k, 0, 1);
  note(sec, KY_CH.bells, 0, 1.5, tonic, 80, { exact: true });
  note(sec, KY_CH.echo, 0, 1.5, tonic, 72, { exact: true });
  const gaps = s.mythic && beats >= KY_MYTHIC_FALL_BEATS ? [0.5, 0.75, 1] : [0.5, 0.5, 0.5];
  let at = 0;
  RING_OUT_DEGREES.forEach((deg, i) => {
    at += gaps[i];
    note(sec, KY_CH.lead, at, 0.45, pitch(sec.k, deg, last), RING_OUT_VELS[i]);
  });
}

/** R5833000: builds a ky intro. */
export function kyBuild(s) {
  if (s.bpb !== 4) throw new Error(`intro ${s.card.card}: the ky family plays in 4, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { room: 0.85, damp: 0.3, width: 1, level: 0.6 } : { room: 0.8, damp: 0.35, width: 1, level: 0.5 };
  instrument(song, KY_CH.lead, s.palette.lead, { volume: 96, pan: 62, reverb: 55 });
  instrument(song, KY_CH.echo, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, KY_CH.windup, GM.celesta, { volume: 78, pan: 50, reverb: 60 });
  instrument(song, KY_CH.bells, GM.bells, { volume: 84, pan: 64, reverb: 60 });
  instrument(song, KY_CH.vibes, s.palette.color, { volume: 70, pan: 84, reverb: 60 });
  instrument(song, KY_CH.pad, GM.warmPad, { volume: 40, pan: 64, reverb: 70 });

  kyWindUp(song);
  const openBeats = beatsFor(KY_OPEN_S, s.bpm);
  const endBeats = ringToBar(s, openBeats, beatsFor(KY_END_S, s.bpm) + (s.mythic ? 1 : 0));
  if (s.mythic) kyTower(song, s, mythicBars(s, openBeats, endBeats));
  const melody = s.tune.melody ?? ownMelody(s);
  const octave = octaveFor(song.key, melody, s.palette.center);
  const sec = section(song, "intro", s.bars, s.prog);
  kyBody(sec, s, melody, octave, s.mythic);
  kyRingOut(song, s, octave, endBeats);
  return { song };
}

export const FAMILY = {
  id: "ky",
  palette: { lead: GM.musicBox, second: GM.celesta, bass: GM.bells, color: GM.vibes, style: "ky-chime", modes: ["lydian", "major"], feel: "slow", center: 72 },
  descriptors: { opening: KY_OPENING, ending: KY_ENDING, accompaniment: KY_ACCOMPANIMENT, meters: [4], forces: "music box, celesta, bells and vibes" },
  build: kyBuild,
};
