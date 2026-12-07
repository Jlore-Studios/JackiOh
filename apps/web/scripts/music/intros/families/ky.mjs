import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "ky",
  palette: { lead: GM.bells, second: GM.celesta, bass: GM.fretless, color: GM.vibes, style: "chime", modes: ["lydian", "major"], feel: "slow", center: 72, alts: { lead: [GM.bells, GM.vibes] } },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "chime", meters: [4, 3], forces: "bells and mallets" },
  build: orchestralIntro,
};
