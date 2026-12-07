import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "spell",
  palette: { lead: GM.celesta, second: GM.strings, bass: GM.cello, color: GM.harp, style: "sparkle", modes: ["lydian", "major", "dorian"], feel: "mid", center: 76, alts: { lead: [GM.celesta, GM.glock, GM.flute] } },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "sparkle", meters: [4, 3], forces: "orchestral" },
  build: orchestralIntro,
};
