// The human peasant's sub-style: a folk fiddle over accordion, pizz bass and stomps (R5831000).

import {
  DR, DRUMS, GM, KIT,
  arp, bass, comp, drums, instrument, line, melodic, note,
} from "../../../compose.mjs";
import { octaveFor } from "../../gestures.mjs";

/** The tune's first bar, the material the Mythic version grows from. */
function firstBar(melody, bpb) {
  const out = [];
  let t = 0;
  for (const [d, b] of melody) {
    if (t >= bpb - 1e-9) break;
    out.push([d, Math.min(b, bpb - t)]);
    t += b;
  }
  return out;
}

export const SUB = {
  id: "peasant",
  palette: {
    lead: GM.fiddle, second: GM.accordion, bass: GM.pizz, color: GM.banjo,
    style: "peasant", modes: ["mixolydian", "major", "dorian"], feel: "fast", center: 69,
  },
  setup(song, s) {
    instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
    instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
    instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
    instrument(song, 3, s.palette.color, { volume: 78, pan: 84, reverb: 60 });
    instrument(song, 5, s.palette.lead, { volume: 70, pan: 44, reverb: 65 });
    instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 74, pan: 76, reverb: 60 });
    instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });
  },
  open(sec) {
    // Two foot stomps, a tambourine shake and an accordion pickup chord.
    note(sec, DRUMS, 0, 0.25, DR.kick, 88, { exact: true });
    note(sec, DRUMS, 1, 0.25, DR.kick, 84, { exact: true });
    for (let t = 1; t < 2 - 1e-9; t += 0.25) note(sec, DRUMS, t, 0.2, DR.tamb, 44, { exact: true });
    comp(sec, { ch: 1, hits: [[1.5, 0.5, 1]], center: 62, vel: 56 });
  },
  accompany(sec) {
    const last = (sec.bars - 1) * sec.song.beatsPerBar;
    comp(sec, { ch: 1, hits: [[1, 0.3, 0.8], [3, 0.3, 0.7]], center: 62, vel: 52, until: last });
    comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 62, vel: 54, from: last });
    arp(sec, { ch: 3, step: 0.5, pattern: [0, 1, 2, 1, 0, 1, 2, 1], center: 64, vel: 48, gate: 0.8, until: last });
    bass(sec, { ch: 2, pattern: [[0, "R", 0.45, 1], [2, "5", 0.45, 0.9]], vel: 70 });
    drums(sec, { pattern: [[0, DR.kick, 64], [2, DR.kick, 64]] });
  },
  close(sec, s) {
    // The fiddle tonic held with an accordion and banjo chord, stomps and a clap.
    note(sec, 0, 0, 1.95, melodic(sec, 0, 0, s.leadOctave), 90, { exact: true });
    comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 62, vel: 56 });
    comp(sec, { ch: 3, hits: [[0, 1.9, 1]], center: 64, vel: 50 });
    note(sec, DRUMS, 0, 0.25, DR.kick, 84, { exact: true });
    note(sec, DRUMS, 1, 0.25, DR.kick, 78, { exact: true });
    note(sec, DRUMS, 1.5, 0.25, DR.clap, 70, { exact: true });
  },
  grow(sec, s) {
    // A second fiddle a third above, claps on 2 and 4, doubled stomps.
    const first = firstBar(s.melody, sec.song.beatsPerBar);
    const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
    const bpb = sec.song.beatsPerBar;
    for (let bar = 0; bar < sec.bars; bar += 1) {
      line(sec, { ch: 5, notes: first.map(([d, b]) => [d + 2, b]), octave: oct, vel: 72, at: bar * bpb });
    }
    drums(sec, {
      pattern: [
        [0, DR.kick, 70], [1, DR.kick, 70], [2, DR.kick, 70], [3, DR.kick, 70],
        [1, DR.clap, 62], [3, DR.clap, 62],
      ],
    });
  },
};
