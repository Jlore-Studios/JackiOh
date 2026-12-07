import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "human",
  palette: { lead: GM.horn, second: GM.strings, bass: GM.contrabass, color: GM.harp, style: "fanfare", modes: ["major", "mixolydian", "dorian"], feel: "mid", center: 64 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "fanfare", meters: [4], forces: "orchestral" },
  build: orchestralIntro,
};
