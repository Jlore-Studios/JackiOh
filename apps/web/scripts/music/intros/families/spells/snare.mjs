// The snare family's card intros (R5835006): the Traps that spring, scored as a horror sting. A
// screeching reed over tremolo strings, a contrabass and a piano's low thud; no pickup at all, a stab
// on the first downbeat, and a cut that leaves one low note for the ending and silence to the bar line
// (R631: a sting hands off on a bar line). No timpani, riser, crash, tutti or hold.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, arp, bass, cc, line, note, pad, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { lastBarOf, mythicBars, pickup, setGlint } from "../../gestures.mjs";
import { setup } from "./_craft.mjs";

/** R5835006: the opening this family declares, a stab chord on the first downbeat with no pickup before it. */
export const SNARE_OPENING = "knife-flash";
/** R5835006: the ending this family declares, everything stopped dead and one low piano thud. */
export const SNARE_ENDING = "sting-cut";
/** R5835006: the accompaniment this family declares, the stab: tremolo strings whispering under a screech, a creeping bass. */
export const SNARE_ACCOMPANIMENT = "stab";
/** The thud's length in beats: the cut is a whole bar, the thud on its downbeat and silence after it. */
const SNARE_THUD_BEATS = 1;
/** The stab's cluster, in semitones over the tonic of its octave (a tritone and a minor ninth), its length and velocity. */
const SNARE_STAB = [0, 6, 7, 13];
const SNARE_STAB_BEATS = 0.35;
const SNARE_STAB_VEL = 118;
/** How far above the tonic the stab sits, in semitones, and how far below a Mythic's first stab sits (a semitone). */
const SNARE_STAB_CENTER = 12;
const SNARE_FIRST_STAB_DROP = 1;

/** A stab: the cluster on the tremolo strings and the piano, the reed screaming the tonic's octave over it. */
function stab(sec, tonic, at, shift) {
  for (const semis of SNARE_STAB) {
    note(sec, 1, at, SNARE_STAB_BEATS, tonic + SNARE_STAB_CENTER + semis + shift, SNARE_STAB_VEL, { exact: true });
    note(sec, 3, at, SNARE_STAB_BEATS * 1.5, tonic - 12 + semis + shift, SNARE_STAB_VEL - 14, { exact: true });
  }
  note(sec, 0, at, SNARE_STAB_BEATS * 2, tonic + 24 + shift, SNARE_STAB_VEL - 10, { exact: true });
}

export const FAMILY = {
  id: "snare",
  palette: { lead: GM.shanai, second: GM.tremolo, bass: GM.contrabass, color: GM.piano, style: "stab", modes: ["phrygian", "harmonic"], feel: "mid", center: 72 },
  descriptors: { opening: SNARE_OPENING, ending: SNARE_ENDING, accompaniment: SNARE_ACCOMPANIMENT, meters: [4], forces: "screech reed over tremolo strings" },
  build(s) {
    const song = setup(s, {
      room: 0.7, damp: 0.35, level: 0.5,
      voices: { 0: [s.palette.lead, 96, 66, 55], 1: [s.palette.second, 84, 44, 60], 2: [s.palette.bass, 88, 64, 30], 3: [s.palette.color, 76, 80, 50], 6: [s.glint, 50, 30, 60] },
      kit: KIT.orchestra,
    });

    // A Mythic's preface: a hushed bar of tremolo and bass, its first stab a semitone under the one that follows.
    if (s.mythic) {
      const n = mythicBars(s, 0, s.bpb);
      const sec = section(song, "intro", n, s.prog);
      stab(sec, song.key.tonic, 0, -SNARE_FIRST_STAB_DROP);
      pad(sec, { ch: 1, center: 55, vel: 34 });
      for (let i = 0; i <= n * s.bpb * 2; i += 1) cc(sec, 1, i / 2, 11, 40 + (80 * i) / (n * s.bpb * 2));
      bass(sec, { ch: 2, pattern: [[0, "R", s.bpb - 0.1, 1]], vel: 60 });
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    stab(sec, song.key.tonic, 0, 0);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90, legato: 0.9 });
    pad(sec, { ch: 1, center: 55, vel: 36 });
    bass(sec, { ch: 2, pattern: [[0, "R", 1.4, 1], [2, "5", 1.4, 0.8]], vel: 66 });
    arp(sec, { ch: 3, step: 1, pattern: [0, 2, 1, 2], center: 52, vel: 30, gate: 1.4, from: 1, until: last });
    note(sec, DRUMS, last, 0.25, DR.floorTom, 60, { exact: true });
    setGlint(sec);

    // The cut: nothing rings on, one low thud of piano and bass, then silence to the bar line.
    const cut = pickup(song, s.bpb, "I");
    note(cut, 3, 0, SNARE_THUD_BEATS - 0.05, pitch(cut.k, 0, -3), 110, { exact: true });
    note(cut, 2, 0, SNARE_THUD_BEATS - 0.05, pitch(cut.k, 0, -3), 96, { exact: true });
    return { song };
  },
};
