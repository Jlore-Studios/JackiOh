// R3350000: Stinkyscape+ Vacuum Psalm (`stinkyscapeplus-t-terminus-starship-vacuum-psalm`)'s diorama: the ringed world glimmering behind the ship, the starlight
// streaking past it, its engine burn flaring and its hull riding up and down in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscapeplus-t-terminus-starship-vacuum-psalm",
  slices: [
    { name: "deep space", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "far light", plane: "far", depth: 0.18, pick: ["beacon:"], loop: { move: "pulse", seconds: 7.9 } },
    { name: "starlight", plane: "middle", depth: 0.42, pick: ["streaks:"], loop: { move: "drift", seconds: 8.8 } },
    { name: "engine burn", plane: "near", depth: 0.68, pick: ["subject:burn:"], loop: { move: "flare", seconds: 2.5 } },
    { name: "hull", plane: "nearest", depth: 0.86, pick: ["subject:hull:"], loop: { move: "float", seconds: 8.35 } },
  ],
};
