import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "epic",
  palette: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.choir, style: "orchestral", modes: ["minor", "dorian"], feel: "mid", center: 62 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "orchestral", meters: [4], forces: "orchestral" },
  build: orchestralIntro,
};
