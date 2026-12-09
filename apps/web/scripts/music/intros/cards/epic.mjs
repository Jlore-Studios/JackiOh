// The epic family's card intros (R1352, R5827000).
// ../README.md says who owns this file.
import { DR } from "../../compose.mjs";
import { introDrums, beforeLastBar } from "../gestures.mjs";

export const CARDS = [
  // ---- Classic+ ----
  {
    card: "classicplus-037", family: "epic", name: "Wardrum", set: "Classic+", type: "Unit", tags: ["Quickdraw", "Acclaimed"], rarity: "Legendary", station: "epic",
    // Its Epic Orchestral station's forces, under war drums.
    tune: {
      tonic: "D", mode: "minor", bpm: 108,
      extra: (sec) => introDrums(sec, [[0, DR.floorTom, 92], [0.75, DR.tomLo, 60], [1, DR.floorTom, 80], [2, DR.floorTom, 90], [2.5, DR.tomLo, 64], [3, DR.tomMid, 72], [3.5, DR.tomLo, 70]], { skip: beforeLastBar(sec) }),
    },
  },
];
