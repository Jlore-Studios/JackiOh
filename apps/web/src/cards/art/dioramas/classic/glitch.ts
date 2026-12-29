// R3350000: Classic Glitch (`classic-t-glitch`)'s diorama: the columns and arches bent at the back, the broken tile floor
// before them, the corrupted card floating, its static flaring, and the loose pixels twinkling one after another in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "classic-t-glitch",
  slices: [
    { name: "the void", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "columns", plane: "far", depth: 0.14, pick: ["scene:far:"], bend: { axis: "y", deg: 9 } },
    { name: "tile floor", plane: "middle", depth: 0.34, pick: ["scene:mid:"] },
    { name: "the card", plane: "near", depth: 0.55, pick: ["scene:subject:card:", "scene:subject:squares:", "emblem"], loop: { move: "float", seconds: 4.9 } },
    { name: "static", plane: "near", depth: 0.72, pick: ["scene:subject:glitch:"], loop: { move: "flare", seconds: 1.3 } },
    { name: "loose pixels", plane: "nearest", depth: 0.88, pick: ["scene:near:"] },
    { name: "sparks of data", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 2.3, stagger: true } },
  ],
};
