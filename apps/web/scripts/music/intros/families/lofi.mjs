import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

export const FAMILY = {
  id: "lofi",
  palette: { lead: GM.vibes, second: GM.ep1, bass: GM.fingerBass, color: GM.cleanGuitar, style: "chime", modes: ["major", "dorian"], feel: "slow", center: 69 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "chime", meters: [4, 3], forces: "lo-fi keys" },
  build: orchestralIntro,
};
