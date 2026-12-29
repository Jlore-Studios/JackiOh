// The two daily catalog sweeps' split (#9918): card-faces-1 plays every second of its sweep's sorted ids and
// card-diorama-1 every third, card-faces and card-diorama the rest. card-faces is halved because its time grows faster
// than its count of faces: a third of them took 137 s and the other two thirds 432 s on one machine. A new set's ids
// each land in exactly one of the two without editing the split. The diorama specs split the ids `facedDioramaIds` keeps.

import { isGlitch } from "../../apps/web/src/cards/glitch.ts";

/**
 * The diorama ids whose card's face draws its diorama: every one but Glitch's. Glitch is printed Mythic and has a diorama
 * for its takeover to fly through, but its face stays blank and draws none (R674, R9997000). diorama.test.tsx in
 * apps/web/src/cards holds this list to the faces.
 */
export function facedDioramaIds(ids: readonly string[]): string[] {
  return ids.filter((id) => !isGlitch(id));
}

/** Every `nth` of `ids` in sorted order, from the first. */
export function everyNth(ids: readonly string[], nth: number): string[] {
  return [...ids].sort().filter((_, at) => at % nth === 0);
}

/** Every one of `ids` that `everyNth` leaves, in sorted order. */
export function exceptEveryNth(ids: readonly string[], nth: number): string[] {
  return [...ids].sort().filter((_, at) => at % nth !== 0);
}
