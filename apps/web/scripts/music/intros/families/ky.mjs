// The ky family's card intros (R1352, R5827000, R5833000): a music box wound up,
// chiming over celesta, bells and vibes, then ringing out. No timpani, cymbal riser,
// brass, choir, orchestra hit or trombone, and no drums at all: the lead walks stepwise,
// so no run of six onsets ever steps out one of INTRO_CONTOURS (every contour holds a
// leap of two degrees or more between two of its six notes).

import { GM, chordAt, createSong, instrument, line, melodic, note, pad, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5833000: the opening this family declares, a music box winding up on the celesta. */
export const KY_OPENING = "ky-wind-up";
/** R5833000: the ending this family declares, one stroke ringing out on falling music-box notes. */
export const KY_ENDING = "ky-ring-out";
/** R5833000: the accompaniment this family declares, a chime echo under bells and vibes. */
export const KY_ACCOMPANIMENT = "ky-chime-echo";

/** R5833000: the wind-up's length in seconds (CLAUDE.md rule 9; always two beats of a slow burning fuse). */
export const KY_OPEN_S = 1.3;
/** R5833000: the ring-out's length in seconds (two beats; a Mythic's rings an extra beat), rung on to the bar line (R631). */
export const KY_END_S = 1.2;

/** R5833000: the channels past the lead (the wind-up has its own celesta so its tail never joins the echo's head into a motif quote). */
export const KY_CH = { lead: 0, echo: 1, bells: 2, vibes: 3, pad: 7, windup: 5 };

/** R5833000: the wind-up's notes and the echo's lag, in beats, and the echo's velocity scale. */
const WIND_UP_NOTES = 8;
const ECHO_LAG_BEATS = 0.5;
const ECHO_VEL = 0.55;
/** R5833000: the ring-out's falling notes (degrees above the tonic) and their velocities. */
const RING_OUT_DEGREES = [4, 2, 0];
const RING_OUT_VELS = [64, 56, 48];
/** R5833000: the ring-out's beats a Mythic needs for its slower fall. */
const KY_MYTHIC_FALL_BEATS = 3;
/** R5833000: the Mythic preface's climbing chords, a bell tower rising. */
const TOWER_CLIMB = ["I", "II", "III", "IV"];

/** R5833000: the seconds of the opening and the ending, in beats of the card's tempo. */
const beatsFor = (seconds, bpm) => Math.max(1, Math.round((seconds * bpm) / 60));

/** R5833000: a whole file's seconds, its ending `end` beats and a Mythic's tower counted, ring-out included. */
const fileSeconds = (s, open, end) =>
  ((open + (s.mythic ? mythicBars(s, open, end) * s.bpb : 0) + s.bars * s.bpb + end) * 60) / s.bpm + s.limits.tailS;

/**
 * R5833000, R631: the ring-out's length in beats, its `natural` beats rung on to the next bar line
 * so the music hands off on one, or cut back to the bar line before when ringing on would push the
 * file past its cap (a Legendary's INTRO_LEGENDARY_MAX_S, a Mythic's INTRO_MAX_S).
 */
function ringToBar(s, open, natural) {
  const up = natural + ((s.bpb - ((open + natural) % s.bpb)) % s.bpb);
  const cap = s.mythic ? s.limits.maxS : s.limits.legendaryMaxS;
  return up - s.bpb >= 1 && fileSeconds(s, open, up) > cap + 1e-9 ? up - s.bpb : up;
}

/**
 * R5833000: the family's own melody, a gentle seeded walk of quarters and halves that ends
 * on the tonic. Every step is one degree (or a repeat), so no six onsets in a row can step
 * out an INTRO_CONTOURS shape: each contour holds a leap its walk never takes.
 */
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

/** R5833000: the wind-up, eight ascending celesta notes over two beats with rising velocity. */
function kyWindUp(song) {
  const sec = pickup(song, beatsFor(KY_OPEN_S, song.bpm), "I");
  for (let i = 0; i < WIND_UP_NOTES; i += 1) {
    note(sec, KY_CH.windup, (i * sec.beats) / WIND_UP_NOTES, 0.22, pitch(sec.k, i, 1), 40 + i * 6, { exact: true });
  }
}

/**
 * R5833000: the body, the music box on its melody with the celesta echoing it an octave up
 * half a beat late, long bell roots under a broken vibraphone chord, and a soft warm hold.
 * A Mythic's vibraphone joins the echo.
 */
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

/**
 * R5833000: the bell tower, a Mythic's preface of as many bars as hold its file past every
 * Legendary's: bell roots with a rising celesta arpeggio, a step higher each bar.
 */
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

/**
 * R5833000: the ring-out, one tonic stroke on bells and celesta, then falling music-box
 * notes at fading velocity, rung on to the bar line `beats` in (R631). A Mythic's, given the
 * room, falls more slowly. No chord hit.
 */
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

/** R5833000: a KY intro, wound up, chiming, and rung out, bigger by bells when Mythic. */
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
