// The human family's card intros (R5831000): five sub-styles, named in each row's `sub` field.

import { createSong, line, section } from "../../compose.mjs";
import { key } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";
import { SUB as knight } from "./human/_knight.mjs";
import { SUB as peasant } from "./human/_peasant.mjs";
import { SUB as scholar } from "./human/_scholar.mjs";
import { SUB as rogue } from "./human/_rogue.mjs";
import { SUB as jester } from "./human/_jester.mjs";

const SUBS = { knight, peasant, scholar, rogue, jester };

const OPEN_BEATS = 2;
const END_BEATS = 2;

export function paletteOf(card) {
  const sub = SUBS[card.sub];
  if (sub === undefined) throw new Error(`intro ${card.card}: no human sub-style ${card.sub}`);
  return sub.palette;
}

function build(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: this style plays two bars of 4/4`);
  const sub = SUBS[s.card.sub];
  if (sub === undefined) throw new Error(`intro ${s.card.card}: no human sub-style ${s.card.sub}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  sub.setup(song, s);
  // Set before the opening so the Mythic growth voices with it.
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  sub.open(pickup(song, OPEN_BEATS, "i"), s);
  if (s.mythic) {
    const n = mythicBars(s, OPEN_BEATS, END_BEATS);
    sub.grow(section(song, "intro", n, Array(n).fill("i")), s);
  }
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 90 });
  sub.accompany(sec, s);
  s.extra?.(sec, s);
  sub.close(pickup(song, END_BEATS, "i"), s);
  return { song };
}

export const FAMILY = {
  id: "human",
  palette: knight.palette,
  paletteOf,
  descriptors: {
    opening: "sub-style call",
    ending: "sub-style cadence",
    accompaniment: "human sub-styles",
    meters: [4],
    forces: "orchestral, folk and chamber",
  },
  build,
};
