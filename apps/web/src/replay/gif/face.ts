// A card face's key in the raster's assets (#513), apart from `plan.ts` so the worker does not load the animation module.

/** `defId`, or `${defId}+radiant` for a Radiant card: the two faces of a card differ in text and art. */
export function faceKey(defId: string, radiant: boolean): string {
  return radiant ? `${defId}+radiant` : defId;
}
