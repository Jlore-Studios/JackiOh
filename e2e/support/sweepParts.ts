// The daily catalog sweeps' partition helper (#9918): the card-faces thirds and the card-diorama halves each
// play one contiguous slice of their sweep's sorted ids. A new set lands in some slice on its own, since the split
// is by position, not by set name, and every catalog still lands in exactly one part: the partition, not a coverage
// test, holds that.

/** The 1-based `part` of `of` contiguous slices of `ids` (already sorted by the caller): the first parts take one more when `ids` does not split evenly. */
export function partOf<T>(ids: readonly T[], part: number, of: number): T[] {
  if (!Number.isInteger(part) || !Number.isInteger(of) || part < 1 || part > of) {
    throw new Error(`part ${String(part)} of ${String(of)}: want 1 <= part <= of, both whole`);
  }
  const per = Math.ceil(ids.length / of);
  return ids.slice((part - 1) * per, Math.min(ids.length, part * per));
}
