// How often the mode's cards speak, and who gives way to whom (R9967000, R9967001).

import { VOICE_PRIORITY } from "../../audio/constants.ts";

/** A card played in the shop, and a Unit attacking: how often each says its line. */
export const PLAY_LINE_CHANCE = 1 / 3;
export const ATTACK_LINE_CHANCE = 1 / 4;

/** Claims on the floor (`audio/voiceFloor.ts`), which are the engine's ranks. */
export const FLOOR = {
  /** The bartender (#9954): any card cuts in, and it cuts in on nobody. */
  bartender: -1,
  /** A card played, a Unit attacking or dying: none cuts another short. */
  card: VOICE_PRIORITY.play,
  /** A Trap springing answers what is being said. */
  trap: VOICE_PRIORITY.react,
  /** The blow that ends the fight. */
  ending: VOICE_PRIORITY.pickup,
} as const;

/** How long a card played while another speaks waits its turn. */
export const PLAY_LINE_WAIT_MS = 600;

/** How far past its step's end a fight's line may run. */
export const LINE_TRAIL_MS = 300;
