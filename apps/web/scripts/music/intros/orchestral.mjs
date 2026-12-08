// The orchestral wrapper (R2722000, R5827000, R5825000): the fanfare around the melody, which only
// the epic station builds with now; every other family writes its own build in its family file.
// See README.md for who owns what.

import { DRUMS, GM, KIT, createSong, instrument, line, pad, section } from "../compose.mjs";
import { key } from "../theory.mjs";
import { INTRO_STYLES } from "./styles.mjs";
import { glintRun, introEnding, introRiser, introTutti, lastBarOf, mythicBars, mythicMotif, octaveFor, setGlint, INTRO_LEGENDARY_RISER_BEATS, INTRO_MYTHIC_RISER_S, INTRO_TUTTI_VEL, TUTTI_CH } from "./gestures.mjs";

/**
 * An intro's score: the riser, a Mythic's own motif, the lead on the melody with its style's
 * accompaniment, the set's glint and a Mythic's shimmer under the full ensemble, and the ending.
 */
export function orchestralIntro(s) {
  const card = s.card;
  const style = INTRO_STYLES[s.palette.style];
  if (style === undefined) throw new Error(`intro ${card.card}: no style ${s.palette.style}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = s.mythic ? { room: 0.85, damp: 0.3, width: 1, level: 0.66 } : { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  // The lead sits where its instrument sings: the melody's middle near the palette's center.
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, 4, GM.timpani, { volume: 88, pan: 64, reverb: 60 });
  instrument(song, 6, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 74, pan: 76, reverb: 60 });
  instrument(song, 10, GM.glock, { volume: 62, pan: 92, reverb: 55 });
  if (s.mythic) {
    instrument(song, 5, GM.choir, { volume: 62, pan: 64, reverb: 85 });
    instrument(song, 8, GM.crystal, { volume: 70, pan: 96, reverb: 80 });
    instrument(song, TUTTI_CH.choir, GM.choir, { volume: 84, pan: 72, reverb: 80 });
  }
  instrument(song, TUTTI_CH.brass, GM.brass, { volume: 88, pan: 56, reverb: 60 });
  instrument(song, TUTTI_CH.tremolo, GM.tremolo, { volume: 78, pan: 44, reverb: 65 });
  instrument(song, TUTTI_CH.hit, GM.orchHit, { volume: 84, pan: 64, reverb: 55 });
  instrument(song, TUTTI_CH.trombone, GM.trombone, { volume: 84, pan: 70, reverb: 50 });
  // A style that names no kit still takes the orchestra's, for the riser's cymbal and the hits.
  instrument(song, DRUMS, style.kit ?? KIT.orchestra, { volume: 84, reverb: 45 });

  const vel = s.mythic ? INTRO_TUTTI_VEL.mythic : INTRO_TUTTI_VEL.legendary;
  const riser = s.mythic ? Math.max(1, Math.round((INTRO_MYTHIC_RISER_S * s.bpm) / 60)) : INTRO_LEGENDARY_RISER_BEATS;
  // The ending fills the bar the riser began, so the music still ends on a bar line.
  const ending = s.bpb - (riser % s.bpb) || s.bpb;
  introRiser(song, s, riser, vel);
  if (s.mythic) mythicMotif(song, s, mythicBars(s, riser, ending), vel);

  const sec = section(song, "intro", s.bars, s.prog);
  const last = lastBarOf(sec);
  line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90 });
  style.build(sec, s);
  // The set's glint sweeps up into the cadence; a Mythic's prism rings out of it over a soft choir.
  setGlint(sec);
  if (s.mythic) {
    pad(sec, { ch: 5, center: 64, vel: 34 });
    glintRun(sec, 8, last, { count: 8, step: 0.25, center: 76, vel: 44 });
  }
  s.extra?.(sec, s);
  introTutti(sec, s, vel);
  introEnding(song, s, ending, vel);

  return { song };
}
