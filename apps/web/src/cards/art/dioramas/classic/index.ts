// R3350000: Classic's dioramas, one file a card.

import type { Diorama } from "../types.ts";
import { DIORAMA as IN_TOO_DEEP } from "./inTooDeep.ts";
import { DIORAMA as GLITCH } from "./glitch.ts";

export const CLASSIC_DIORAMAS: readonly Diorama[] = [IN_TOO_DEEP, GLITCH];
