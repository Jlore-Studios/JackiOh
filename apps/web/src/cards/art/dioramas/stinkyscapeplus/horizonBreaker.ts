// R3350000: Stinkyscape+ #156 Horizon Breaker (`stinkyscapeplus-156`)'s diorama: the nebulae swelling at the back, the warp
// gate bent toward the horizon, the satellite and the freighter drifting past, the starship hopping as it breaks out, its
// thrusters flaring behind it, the light, the ore and the streaks, and the sparks and comets falling one after another in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscapeplus-156",
  slices: [
    { name: "space", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "nebulae", plane: "far", depth: 0.12, pick: ["scene:sky:nebula:"], loop: { move: "swell", seconds: 11.3 } },
    { name: "warp gate", plane: "far", depth: 0.28, pick: ["scene:far:"], bend: { axis: "x", deg: -12 } },
    { name: "satellite and freighter", plane: "middle", depth: 0.44, pick: ["scene:mid:"], loop: { move: "drift", seconds: 16.2 } },
    { name: "the breaker", plane: "near", depth: 0.62, pick: ["scene:subject:starship:", "emblem"], loop: { move: "hop", seconds: 3.1 } },
    { name: "thrusters", plane: "near", depth: 0.74, pick: ["scene:subject:thruster-flame:"], loop: { move: "flare", seconds: 1.4 } },
    { name: "light, ore and streaks", plane: "nearest", depth: 0.88, pick: ["scene:light:", "scene:near:"] },
    { name: "sparks and comets", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "fall", seconds: 5.3, stagger: true } },
  ],
};
