// R3350000: Vainglorious #80.5 Mechanic Break mk3 (`vainglorious-080-5`)'s diorama: the sky wheeling over its placeholder scene (R5865552), the backdrop behind, the midground drifting, the spell breathing at its centre, its light pulsing, the foreground up close and the motes twinkling in front.

import type { Diorama } from "../types.ts";

export const DIORAMA_MECHANIC_BREAK_V3: Diorama = {
  id: "vainglorious-080-5",
  slices: [
    { name: "back", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "sky", plane: "far", depth: 0.12, pick: ["scene:sky:"], loop: { move: "spin", seconds: 94.9 } },
    { name: "backdrop", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "y", deg: -10 } },
    { name: "midground", plane: "middle", depth: 0.46, pick: ["scene:mid:"], loop: { move: "float", seconds: 7.11 } },
    { name: "the spell", plane: "near", depth: 0.62, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 9.29 } },
    { name: "light", plane: "near", depth: 0.76, pick: ["scene:light:"], loop: { move: "pulse", seconds: 3.79 } },
    { name: "foreground", plane: "nearest", depth: 0.9, pick: ["scene:near:"] },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 5.17, stagger: true } },
  ],
};
