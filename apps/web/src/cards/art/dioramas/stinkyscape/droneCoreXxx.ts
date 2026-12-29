// R3350000: Stinkyscape Drone Core XXX (`stinkyscape-t-drone-core-xxx`)'s diorama: the sky's clouds swaying at the back, its
// stars twinkling one after another, and the core's frame breathing under its floating heart in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscape-t-drone-core-xxx",
  slices: [
    { name: "deep sky", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "clouds", plane: "far", depth: 0.2, pick: ["sky:1-20"], loop: { move: "sway", seconds: 11.3 } },
    { name: "stars", plane: "middle", depth: 0.42, pick: ["sky:21-44"], loop: { move: "twinkle", seconds: 3.7, stagger: true } },
    { name: "frame", plane: "near", depth: 0.64, pick: ["subject:0-9"], loop: { move: "pulse", seconds: 4.1 } },
    { name: "heart", plane: "nearest", depth: 0.86, pick: ["subject:10-19"], loop: { move: "float", seconds: 5.7 } },
  ],
};
