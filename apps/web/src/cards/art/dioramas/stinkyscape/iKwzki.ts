// R3350000: Stinkyscape #110 iKwzki (`stinkyscape-110`)'s diorama: the dark room at the back, the wall with its window and poster, the
// chair and desk, the monitors flaring with the match, iKwzki hunched and bobbing to his own APM, the controller bent before him, the
// screens' glow pulsing, and the pixel sparks twinkling one after another in front.

import type { Diorama } from "../types.ts";

export const DIORAMA: Diorama = {
  id: "stinkyscape-110",
  slices: [
    { name: "dark room", plane: "far", depth: 0, rest: true, pick: [] },
    { name: "wall and window", plane: "far", depth: 0.12, pick: ["scene:far:"] },
    { name: "chair and desk", plane: "middle", depth: 0.3, pick: ["scene:mid:chair:", "scene:mid:desk:"] },
    { name: "monitors", plane: "middle", depth: 0.44, pick: ["scene:mid:monitors:", "scene:mid:alarm-light:"], loop: { move: "flare", seconds: 3.2 } },
    { name: "iKwzki", plane: "near", depth: 0.6, pick: ["scene:subject:", "emblem"], loop: { move: "bob", seconds: 2.4, origin: [36, 90] } },
    { name: "controller", plane: "near", depth: 0.74, pick: ["scene:near:"], bend: { axis: "y", deg: -10 }, loop: { move: "hop", seconds: 1.6 } },
    { name: "screen glow", plane: "near", depth: 0.86, pick: ["scene:light:"], loop: { move: "pulse", seconds: 4.4 } },
    { name: "pixel sparks", plane: "nearest", depth: 1, pick: ["scene:particles:"], loop: { move: "twinkle", seconds: 5.4, stagger: true } },
  ],
};
