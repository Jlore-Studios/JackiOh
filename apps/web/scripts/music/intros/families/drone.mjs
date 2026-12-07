import { GM } from "../../compose.mjs";
import { RISER_OPENING, TUTTI_ENDING } from "../gestures.mjs";
import { orchestralIntro } from "../orchestral.mjs";

// R1883000, the Stinkyscape set's: a drone's saw over synth strings, a weapon's brass and orchestra
// hits, a doctrine's march, and the end of everything on an organ under a choir.
export const FAMILY = {
  id: "drone",
  palette: { lead: GM.saw, second: GM.synthStrings, bass: GM.synthBass1, color: GM.crystal, style: "synth", modes: ["minor", "phrygian"], feel: "fast", center: 65 },
  descriptors: { opening: RISER_OPENING, ending: TUTTI_ENDING, accompaniment: "synth", meters: [4], forces: "electronic" },
  build: orchestralIntro,
};
