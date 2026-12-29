// R3350000: Stinkyscape+ Dying Ember (`stinkyscapeplus-t-terminus-starship-dying-ember`)'s diorama: the dying sun flaring behind the ship, the starlight
// streaking past it, its engine burn flaring and its hull riding up and down in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscapeplus-t-terminus-starship-dying-ember",
  slices: [
    { name: "deep space", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "far light", plane: "far", depth: 0.18, pick: ["beacon:"], loop: { move: "flare", seconds: 5.5 } },
    { name: "starlight", plane: "middle", depth: 0.42, pick: ["streaks:"], loop: { move: "drift", seconds: 7.2 } },
    { name: "engine burn", plane: "near", depth: 0.68, pick: ["subject:burn:"], loop: { move: "flare", seconds: 1.7 } },
    { name: "hull", plane: "nearest", depth: 0.86, pick: ["subject:hull:"], loop: { move: "float", seconds: 6.35 } },
  ],
};
