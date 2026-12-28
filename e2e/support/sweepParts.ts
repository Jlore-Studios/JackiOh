// The two daily catalog sweeps' split (#9918): card-faces-1 plays every second of its sweep's sorted ids and
// card-diorama-1 every third, card-faces and card-diorama the rest. card-faces is halved because its time grows faster
// than its count of faces: a third of them took 137 s and the other two thirds 432 s on one machine. A new set's ids
// each land in exactly one of the two without editing the split.

/** Every `nth` of `ids` in sorted order, from the first. */
export function everyNth(ids: readonly string[], nth: number): string[] {
  return [...ids].sort().filter((_, at) => at % nth === 0);
}

/** Every one of `ids` that `everyNth` leaves, in sorted order. */
export function exceptEveryNth(ids: readonly string[], nth: number): string[] {
  return [...ids].sort().filter((_, at) => at % nth !== 0);
}
