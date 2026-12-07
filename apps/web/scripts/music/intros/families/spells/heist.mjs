// The heist family's card intros (R5835000): the Spells that steal, swap, rewind or rig, scored like a
// caper. Muted trumpet over pizzicato and a creeping bass, brushes on the snare, a vibraphone's
// wink; a blip for the opening and a slammed door for the ending. No timpani, riser, crash or tutti.
// ../../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, arp, bass, comp, line, note, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { holdCadence, introDrums, lastBarOf, mythicBars, onLastBar, pickup, setGlint } from "../../gestures.mjs";
import { barOf, endingBeats, setup, strike } from "./_craft.mjs";

/** R5835000: the opening this family declares, a muted trumpet's blip over a brushed snare. */
export const HEIST_OPENING = "muted-trumpet-pickup";
/** R5835000: the ending this family declares, a kick and a low cluster, the door slammed. */
export const HEIST_ENDING = "door-slam";
/** R5835000: the accompaniment this family declares, the creep: plucked offbeats, a stalking bass, brushes. */
export const HEIST_ACCOMPANIMENT = "skulk";
/** The pickup's length in beats, and when its two blips sound. */
const HEIST_PICKUP_BEATS = 1;
const HEIST_BLIPS = [0.5, 0.75];
/** The low cluster of the slammed door, in semitones over the tonic's root,. */
const HEIST_CLUSTER = [0, 1, 6];
const HEIST_SLAM_VEL = 112;

export const FAMILY = {
  id: "heist",
  palette: { lead: GM.mutedTrumpet, second: GM.pizz, bass: GM.fingerBass, color: GM.vibes, style: "skulk", modes: ["minor", "dorian", "mixolydian"], feel: "mid", center: 69 },
  descriptors: { opening: HEIST_OPENING, ending: HEIST_ENDING, accompaniment: HEIST_ACCOMPANIMENT, meters: [4], forces: "muted brass and rhythm section" },
  build(s) {
    const song = setup(s, {
      room: 0.3, damp: 0.7, level: 0.28,
      voices: { 0: [s.palette.lead, 100, 70, 18], 1: [s.palette.second, 78, 46, 25], 2: [s.palette.bass, 88, 64, 12], 3: [s.palette.color, 66, 90, 40], 6: [s.glint, 60, 30, 45] },
      kit: KIT.brush,
    });
    const first = s.melody[0][0];
    const open = pickup(song, HEIST_PICKUP_BEATS, "V");
    HEIST_BLIPS.forEach((at, i) => {
      note(open, 0, at, 0.18, pitch(open.k, first - 2 + i, s.leadOctave), 78 + 10 * i, { exact: true });
      note(open, DRUMS, at, 0.25, DR.snare, 34 + 18 * i, { exact: true });
    });
    const ending = endingBeats(s, HEIST_PICKUP_BEATS);

    // A Mythic's tease: the trumpet shows the melody's first bar a step higher, bar after bar, the rhythm section creeping under it.
    if (s.mythic) {
      const n = mythicBars(s, HEIST_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        line(sec, { ch: 0, notes: barOf(s.melody, 0, s.bpb).map(([d, b]) => [d + 1, b]), octave: s.leadOctave, vel: 70 + 6 * bar, at: bar * s.bpb, legato: 0.6 });
      }
      bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "R", 0.45, 0.7]], vel: 60 });
      comp(sec, { ch: 1, hits: [[1, 0.3, 0.7], [3, 0.3, 0.6]], center: 60, vel: 44 });
      introDrums(sec, [[1, DR.snare, 26], [3, DR.snare, 30], [0.5, DR.pedal, 18], [2.5, DR.pedal, 18]]);
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 92, legato: 0.7 });
    comp(sec, { ch: 1, hits: [[1, 0.3, 0.8], [2.5, 0.25, 0.55], [3, 0.3, 0.7]], center: 60, vel: 50, until: last });
    holdCadence(sec, 1, 60, 42);
    bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [1.5, "5", 0.4, 0.7], [2, "8", 0.45, 0.85], [3.5, "A", 0.4, 0.6]], vel: 66 });
    arp(sec, { ch: 3, step: 1, pattern: [3, 5, 4, 2], center: 72, vel: 32, gate: 1.4 });
    introDrums(sec, [[1, DR.snare, 30], [3, DR.snare, 36], [0.5, DR.pedal, 20], [1.5, DR.pedal, 16], [2.5, DR.pedal, 20], [3.5, DR.pedal, 16]], { skip: onLastBar(sec) });
    setGlint(sec);

    // The door slams: the trumpet's last note cut short, a kick and a cluster in the bass, then the room.
    const door = pickup(song, ending, "I");
    note(door, 0, 0, 0.4, pitch(door.k, s.melody[s.melody.length - 1][0], s.leadOctave), 88, { exact: true });
    note(door, DRUMS, 0, 0.25, DR.kick, HEIST_SLAM_VEL, { exact: true });
    note(door, DRUMS, 0, 0.25, DR.stick, 70, { exact: true });
    HEIST_CLUSTER.forEach((semis) => note(door, 2, 0, ending - 0.5, pitch(door.k, 0, -3) + semis, 92, { exact: true }));
    strike(door, 1, "I", { dur: 0.25, center: 55, vel: 70 });
    return { song };
  },
};
