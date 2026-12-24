// R3350000: Puzzle Box #16 The Puzzle Box (`puzzlebox-016`)'s diorama over its placeholder scene (R8363000).

import type { Diorama } from "../types.ts";

export const DIORAMA_THE_PUZZLE_BOX: Diorama = {
  id: "puzzlebox-016",
  slices: [
    { name: "back", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "lamps", plane: "far", depth: 0.12, pick: ["scene:sky:"], loop: { move: "breathe", seconds: 9.45 } },
    { name: "shelves", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "y", deg: -9 } },
    { name: "board", plane: "middle", depth: 0.46, pick: ["scene:mid:"], loop: { move: "float", seconds: 8.85 } },
    { name: "the box", plane: "near", depth: 0.62, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 11.35 } },
    { name: "light", plane: "near", depth: 0.76, pick: ["scene:light:"], loop: { move: "pulse", seconds: 4.95 } },
    { name: "foreground", plane: "nearest", depth: 0.9, pick: ["scene:near:"] },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 6.65, stagger: true } },
  ],
};
