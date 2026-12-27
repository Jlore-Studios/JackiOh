// R3350000: Vainglorious+ #2 Bo Knows Vainglorious (`vaingloriousplus-002`)'s diorama over its placeholder scene (R5865552).

import type { Diorama } from "../types.ts";

export const DIORAMA_BO_KNOWS_VAINGLORIOUS: Diorama = {
  id: "vaingloriousplus-002",
  slices: [
    { name: "back", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "sky", plane: "far", depth: 0.12, pick: ["scene:sky:"], loop: { move: "spin", seconds: 141.3 } },
    { name: "backdrop", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "y", deg: -10 } },
    { name: "midground", plane: "middle", depth: 0.46, pick: ["scene:mid:"], loop: { move: "float", seconds: 10.7 } },
    { name: "the coach", plane: "near", depth: 0.62, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 13.9 } },
    { name: "light", plane: "near", depth: 0.76, pick: ["scene:light:"], loop: { move: "pulse", seconds: 5.63 } },
    { name: "foreground", plane: "nearest", depth: 0.9, pick: ["scene:near:"] },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 7.91, stagger: true } },
  ],
};
