// R3350000: Stinkyscape+ Nightfall Covenant (`stinkyscapeplus-t-terminus-starship-nightfall-covenant`)'s diorama: the cold moon glimmering behind the ship, the starlight
// streaking past it, its engine burn flaring and its hull riding up and down in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscapeplus-t-terminus-starship-nightfall-covenant",
  slices: [
    { name: "deep space", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "far light", plane: "far", depth: 0.18, pick: ["beacon:"], loop: { move: "pulse", seconds: 7.6 } },
    { name: "starlight", plane: "middle", depth: 0.42, pick: ["streaks:"], loop: { move: "drift", seconds: 8.6 } },
    { name: "engine burn", plane: "near", depth: 0.68, pick: ["subject:burn:"], loop: { move: "flare", seconds: 2.4 } },
    { name: "hull", plane: "nearest", depth: 0.86, pick: ["subject:hull:"], loop: { move: "float", seconds: 8.1 } },
  ],
};
