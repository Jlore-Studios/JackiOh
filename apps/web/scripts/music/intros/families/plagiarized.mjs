import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

const UNIT_PALETTE = { lead: GM.trumpet, second: GM.horn, bass: GM.contrabass, color: GM.harp, style: "fanfare", modes: ["major", "dorian", "minor"], feel: "mid", center: 68, alts: { lead: [GM.trumpet, GM.horn], second: [GM.horn, GM.strings] } };
const SPELL_PALETTE = { lead: GM.celesta, second: GM.strings, bass: GM.cello, color: GM.harp, style: "sparkle", modes: ["lydian", "major", "dorian"], feel: "mid", center: 76, alts: { lead: [GM.celesta, GM.glock, GM.flute] } };

export const FAMILY = {
  id: "plagiarized",
  palette: UNIT_PALETTE,
  paletteOf: (card) => (card.type === "Spell" ? SPELL_PALETTE : UNIT_PALETTE),
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "fanfare, or sparkle for a Spell", meters: [4, 3], forces: "orchestral" },
  build: orchestralIntro,
};
