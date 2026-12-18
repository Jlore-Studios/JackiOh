// R3350000: Vainglorious #96.2 Heir of the Last Light (`vainglorious-096-2`)'s diorama over its placeholder scene (R5865552, R7758000).

import type { Diorama } from "../types.ts";

export const DIORAMA_HEIR_OF_THE_LAST_LIGHT: Diorama = {
  id: "vainglorious-096-2",
  slices: [
    { name: "back", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "sky", plane: "far", depth: 0.12, pick: ["scene:sky:"], loop: { move: "spin", seconds: 130.6 } },
    { name: "backdrop", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "y", deg: -10 } },
    { name: "midground", plane: "middle", depth: 0.46, pick: ["scene:mid:"], loop: { move: "float", seconds: 9.76 } },
    { name: "the hero", plane: "near", depth: 0.62, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 12.77 } },
    { name: "light", plane: "near", depth: 0.76, pick: ["scene:light:"], loop: { move: "pulse", seconds: 5.16 } },
    { name: "foreground", plane: "nearest", depth: 0.9, pick: ["scene:near:"] },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 7.22, stagger: true } },
  ],
};
