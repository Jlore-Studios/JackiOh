import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

// R3572000, the Stinkyscape+ set's: a starship's brass swelling over a halo pad, and the mindustrial
// machines' square wave over a metal pad.
export const FAMILY = {
  id: "starship",
  palette: { lead: GM.synthBrass, second: GM.haloPad, bass: GM.synthBass2, color: GM.crystal, style: "swell", modes: ["lydian", "mixolydian"], feel: "slow", center: 67 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "swell", meters: [4, 3], forces: "synth brass and pads" },
  build: orchestralIntro,
};
