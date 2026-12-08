// The orchestral wrapper's accompaniment (R1352, R2722000, R5825000). See README.md.

import { DR, KIT, arp, bass, pad, roots } from "../compose.mjs";
import { holdCadence, introDrums, lastBarOf, onLastBar, timpaniRoll } from "./gestures.mjs";

/** The accompaniment under the lead, by the palette's style; ends on the cadence held. */
export const INTRO_STYLES = {
  /** The orchestra: string ostinato, choir, timpani and a roll. */
  orchestral: {
    kit: KIT.orchestra,
    build(sec, _s) {
      const last = lastBarOf(sec);
      arp(sec, { ch: 1, step: 0.5, pattern: [0, 1, 2, 1, 0, 2, 3, 2], center: 52, vel: 52, gate: 0.6, until: last });
      holdCadence(sec, 1, 55, 58);
      bass(sec, { ch: 2, pattern: [[0, "R", 1.9, 1], [2, "R", 1.9, 0.8]], vel: 72 });
      pad(sec, { ch: 3, center: 62, vel: 44 });
      roots(sec, { ch: 4, octave: -2, vel: 62, hits: [[0, 1, 1]] });
      timpaniRoll(sec, 4, last - 1, 1, 74);
      introDrums(sec, [[0, DR.crash, 56]], { skip: onLastBar(sec) });
    },
  },
};
