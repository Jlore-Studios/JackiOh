import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "doctrine",
  palette: { lead: GM.trumpet, second: GM.horn, bass: GM.tuba, color: GM.bells, style: "march", modes: ["dorian", "minor"], feel: "mid", center: 64 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "march", meters: [4], forces: "military band" },
  build: orchestralIntro,
};
