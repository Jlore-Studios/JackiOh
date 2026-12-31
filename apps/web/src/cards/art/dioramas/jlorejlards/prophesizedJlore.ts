// R3350000: Jlore Jlards #39 Prophesized Jlore (`jlorejlards-039`)'s diorama over its scene (§8.20).

import type { Diorama } from "../types.ts";

export const DIORAMA_PROPHESIZED_JLORE: Diorama = {
  id: "jlorejlards-039",
  slices: [
    { name: "back", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "bunting", plane: "far", depth: 0.12, pick: ["scene:sky:"], loop: { move: "breathe", seconds: 9.65 } },
    { name: "stalls", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "y", deg: -9 } },
    { name: "awning", plane: "middle", depth: 0.46, pick: ["scene:mid:"], loop: { move: "float", seconds: 9.05 } },
    { name: "the coin", plane: "near", depth: 0.62, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 11.55 } },
    { name: "light", plane: "near", depth: 0.76, pick: ["scene:light:"], loop: { move: "pulse", seconds: 5.15 } },
    { name: "foreground", plane: "nearest", depth: 0.9, pick: ["scene:near:"] },
    { name: "motes", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 6.85, stagger: true } },
  ],
};
