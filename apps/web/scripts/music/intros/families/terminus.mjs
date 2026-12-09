import { GM, cc, createSong, instrument, note, section } from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";

// The Terminus family's intros (R5830001, amends R5827000): a drone, a cluster, a dirge, then one bell.

/** R5830001: the tempo range in beats per minute. */
const TERMINUS_BPM = [46, 52];
/** R5830001: the form, in beats from the top. */
const TERMINUS_FORM = {
  legendary: { beats: 4, swell: 1, cluster: 1, second: null, fade: 0.75, bell: 2 },
  mythic: { beats: 8, swell: 2, cluster: 2, second: 4, fade: 1.5, bell: 6 },
};
/** R5830001: the choir's clusters, in semitones above the tonic. */
const TERMINUS_CLUSTERS = [
  [0, 1, 2, 6],
  [0, 1, 3, 7],
  [0, 2, 3, 6, 7],
  [0, 1, 6, 7],
  [0, 1, 2, 3, 8],
];
/** R5830001: the bell's degree. */
const TERMINUS_BELLS = [0, 4, 1, 3];
/** R5830001: the dirge's degrees. */
const TERMINUS_DIRGES = [
  [4, 2, 0],
  [7, 4, 2],
  [6, 3, 1],
  [5, 3, 0],
  [4, 1, -1],
];
/** R5830001: the second cluster's drop in semitones. */
const LOWER_CLUSTER_SEMITONES = 1;
/** R5830001: the drone's second voice's entry beat. */
const SECOND_VOICE_AT = 1;
/** R5830001: the second voice's interval in degrees. */
const SECOND_VOICE_DEGREE = 4;
/** R5830001: the voices' octaves. */
const OCTAVES = { drone: -2, cluster: -1, dirge: -1, bell: 0 };
/** R5830001: beats per dirge note. */
const DIRGE_BEATS = 1.5;
/** R5830001: the swells' and fades' CC11 steps and volumes. */
const VOLUME_STEPS = 8;
const VOLUME_FULL = 100;
const VOLUME_SILENT = 0;
/** R5830001: the voices' velocities. */
const VEL = { drone: 80, second: 64, cluster: 58, dirge: 70, bell: 90 };
/** R5830001: the hall and the bell's send. */
const TERMINUS_REVERB = { room: 0.9, damp: 0.3, width: 1, level: 0.7 };
const BELL_SEND = 90;
const CHOIR_SEND = 70;
const ORGAN_SEND = 50;
/** R5830001: the channels. */
const CH = { drone: 0, second: 1, cluster: 2, dirge: 3, bell: 4 };

export const FAMILY = {
  id: "terminus",
  palette: { lead: GM.churchOrgan, second: GM.choirPad, bass: GM.churchOrgan, color: GM.bells, style: "drone", modes: ["minor", "phrygian"], feel: "slow", center: 55 },
  descriptors: { opening: "organ-drone-swell", ending: "single-bell-then-silence", accompaniment: "drone-and-cluster", meters: [4], forces: "organ drone, choir cluster, tubular bell" },
  build: terminusIntro,
};

/** A CC11 ramp on `ch` from `t0` to `t1`. */
function volume(sec, ch, t0, t1, from, to) {
  for (let i = 0; i <= VOLUME_STEPS; i += 1) cc(sec, ch, t0 + ((t1 - t0) * i) / VOLUME_STEPS, 11, Math.round(from + ((to - from) * i) / VOLUME_STEPS));
}

function terminusIntro(s) {
  const r = rng(seedOf(`terminus:${s.card.card}`));
  const bpm = r.int(...TERMINUS_BPM);
  const cluster = r.pick(TERMINUS_CLUSTERS);
  const bellDegree = r.pick(TERMINUS_BELLS);
  const dirge = r.pick(TERMINUS_DIRGES);
  const form = s.mythic ? TERMINUS_FORM.mythic : TERMINUS_FORM.legendary;
  const k = key(s.tonic, s.mode);
  const song = createSong({ id: s.track, bpm, beatsPerBar: 4, key: k });
  song.reverb = { ...TERMINUS_REVERB };
  instrument(song, CH.drone, s.palette.lead, { volume: 100, reverb: ORGAN_SEND });
  instrument(song, CH.cluster, s.palette.second, { volume: 90, reverb: CHOIR_SEND });
  instrument(song, CH.dirge, s.palette.bass, { volume: 90, reverb: ORGAN_SEND });
  instrument(song, CH.bell, s.palette.color, { volume: 110, reverb: BELL_SEND });
  if (s.mythic) instrument(song, CH.second, s.palette.lead, { volume: 90, reverb: ORGAN_SEND });
  const sec = section(song, "intro", form.beats / song.beatsPerBar, ["i"]);
  const held = [CH.drone, CH.cluster, CH.dirge, ...(s.mythic ? [CH.second] : [])];
  const fadeFrom = form.bell - form.fade;

  // The drone.
  volume(sec, CH.drone, 0, form.swell, VOLUME_SILENT, VOLUME_FULL);
  note(sec, CH.drone, 0, form.bell, pitch(k, 0, OCTAVES.drone), VEL.drone, { exact: true });
  if (s.mythic) {
    volume(sec, CH.second, SECOND_VOICE_AT, form.swell, VOLUME_SILENT, VOLUME_FULL);
    note(sec, CH.second, SECOND_VOICE_AT, form.bell - SECOND_VOICE_AT, pitch(k, SECOND_VOICE_DEGREE, OCTAVES.drone), VEL.second, { exact: true });
  }

  // The clusters.
  const strike = (at, shift) => {
    for (const semitones of cluster) note(sec, CH.cluster, at, form.bell - at, pitch(k, 0, OCTAVES.cluster) + semitones - shift, VEL.cluster, { exact: true });
  };
  strike(form.cluster, 0);
  if (form.second !== null) strike(form.second, LOWER_CLUSTER_SEMITONES);

  // The dirge, cut short by the bell.
  dirge.forEach((degree, i) => {
    const at = form.cluster + i * DIRGE_BEATS;
    if (at >= form.bell) return;
    note(sec, CH.dirge, at, Math.min(DIRGE_BEATS, form.bell - at), pitch(k, degree, OCTAVES.dirge), VEL.dirge, { exact: true });
  });

  // Everything fades before the bell.
  for (const ch of held) volume(sec, ch, fadeFrom, form.bell, VOLUME_FULL, VOLUME_SILENT);

  // The bell.
  note(sec, CH.bell, form.bell, form.beats - form.bell, pitch(k, bellDegree, OCTAVES.bell), VEL.bell, { exact: true });
  return { song };
}
