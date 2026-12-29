// R3350000: Stinkyscape+ Grave Horizon (`stinkyscapeplus-t-terminus-starship-grave-horizon`)'s diorama: the black hole breathing behind the ship, the starlight
// streaking past it, its engine burn flaring and its hull riding up and down in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscapeplus-t-terminus-starship-grave-horizon",
  slices: [
    { name: "deep space", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "far light", plane: "far", depth: 0.18, pick: ["beacon:"], loop: { move: "breathe", seconds: 9.7 } },
    { name: "starlight", plane: "middle", depth: 0.42, pick: ["streaks:"], loop: { move: "drift", seconds: 10.0 } },
    { name: "engine burn", plane: "near", depth: 0.68, pick: ["subject:burn:"], loop: { move: "flare", seconds: 3.1 } },
    { name: "hull", plane: "nearest", depth: 0.86, pick: ["subject:hull:"], loop: { move: "float", seconds: 9.85 } },
  ],
};
