// R3350000: Vainglorious+ False Vacuum (`vaingloriousplus-t-false-vacuum`)'s diorama: the stars and moon behind, the ruined
// tower and the rune lanes, the void swirling under its rift, the boulders in front of it, and the light and motes over all.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "vaingloriousplus-t-false-vacuum",
  slices: [
    { name: "night", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "stars and moon", plane: "far", depth: 0.1, pick: ["scene:sky:"], loop: { move: "pulse", seconds: 7.9 } },
    { name: "tower", plane: "far", depth: 0.24, pick: ["scene:far:"], bend: { axis: "y", deg: -7 } },
    { name: "rune lanes", plane: "middle", depth: 0.4, pick: ["scene:mid:"] },
    { name: "the void", plane: "near", depth: 0.58, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 4.7 } },
    { name: "boulders", plane: "near", depth: 0.72, pick: ["scene:near:"], loop: { move: "float", seconds: 8.9 } },
    { name: "light", plane: "nearest", depth: 0.86, pick: ["scene:light:"], loop: { move: "flare", seconds: 5.3 } },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "rise", seconds: 4.6, stagger: true } },
  ],
};
