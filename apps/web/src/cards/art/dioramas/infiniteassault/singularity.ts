// R3350000: Infinite Assault Singularity (`infiniteassault-216-1`)'s diorama: the hangar lights pulsing at the back, the drone racks
// bent before them, the arms and drones floating, the combat robot breathing, the wreckage, the beam flaring and the sparks
// rising one after another in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "infiniteassault-216-1",
  slices: [
    { name: "the hangar", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "lights", plane: "far", depth: 0.1, pick: ["scene:sky:"], loop: { move: "pulse", seconds: 6.3 } },
    { name: "racks", plane: "far", depth: 0.24, pick: ["scene:far:"], bend: { axis: "y", deg: 6 } },
    { name: "arms and drones", plane: "middle", depth: 0.42, pick: ["scene:mid:"], loop: { move: "float", seconds: 2.9 } },
    { name: "the robot", plane: "near", depth: 0.58, pick: ["scene:subject:", "emblem"], loop: { move: "breathe", seconds: 3.4 } },
    { name: "cables and wreckage", plane: "near", depth: 0.72, pick: ["scene:near:"] },
    { name: "beam", plane: "nearest", depth: 0.86, pick: ["scene:light:"], loop: { move: "flare", seconds: 4.2 } },
    { name: "sparks", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "rise", seconds: 2.9, stagger: true } },
  ],
};
