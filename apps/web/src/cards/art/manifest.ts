// Real art lives in `apps/web/public/art/`; this manifest avoids requests for absent files (Surface A,
// B5), kept in step with that directory by ART.md and convention.test.ts (R660). Missing radiant art
// uses a gold-tinted base file.

// R8876000: an entry's `planes` are the layers its base picture is also delivered in, one file a depth plane, so the
// face can stack them in parallax and move each on its own. The base file is the same picture, flat.

import { ART_PLANES, partHolds, type ArtPart, type ArtPlane } from "./pictures.ts";

export type ArtEntry = { readonly base?: true; readonly radiant?: true; readonly planes?: readonly ArtPlane[] };
export type ArtManifest = Readonly<Record<string, ArtEntry>>;

export const ART_MANIFEST: ArtManifest = {};

const ART_DIRECTORY = "art/";
const ART_EXTENSION = ".webp";
const RADIANT_SUFFIX = "-radiant";

export function artFileName(defId: string, radiant: boolean): string {
  return `${defId}${radiant ? RADIANT_SUFFIX : ""}${ART_EXTENSION}`;
}

/** R8876000: the file one layer of `defId`'s base picture is delivered in: `core-002-near.webp`. */
export function artPlaneFileName(defId: string, plane: ArtPlane): string {
  return `${defId}-${plane}${ART_EXTENSION}`;
}

/** One layer of a delivered picture: the depth plane it stands in and its file. */
export type ArtLayer = { readonly plane: ArtPlane; readonly src: string };

/**
 * R8876000: the delivered layers `part` of `defId`'s picture draws, far to nearest, or null for a picture delivered in
 * none. A plane the delivery left out is a part with no layers. A Radiant face wears the base picture's layers under the
 * gold tint; one with a file of its own has only that file.
 */
export function artLayers(
  defId: string,
  radiant: boolean,
  part: ArtPart = "whole",
  manifest: ArtManifest = ART_MANIFEST,
): { layers: readonly ArtLayer[]; tint: boolean } | null {
  const entry = Object.hasOwn(manifest, defId) ? manifest[defId] : undefined;
  if (entry?.planes === undefined || (radiant && entry.radiant === true)) return null;
  const root = `${import.meta.env.BASE_URL}${ART_DIRECTORY}`;
  const { planes } = entry;
  const layers = ART_PLANES.filter((plane) => planes.includes(plane) && partHolds(part, plane)).map((plane) => ({ plane, src: `${root}${artPlaneFileName(defId, plane)}` }));
  return { layers, tint: radiant };
}

export function artUrl(
  defId: string,
  radiant: boolean,
  manifest: ArtManifest = ART_MANIFEST,
): { src: string; tint: boolean } | null {
  if (!Object.hasOwn(manifest, defId)) return null;
  const entry = manifest[defId];
  if (entry === undefined) return null;
  const root = `${import.meta.env.BASE_URL}${ART_DIRECTORY}`;
  if (radiant && entry.radiant === true) return { src: `${root}${artFileName(defId, true)}`, tint: false };
  if (entry.base === true) return { src: `${root}${artFileName(defId, false)}`, tint: radiant };
  return null;
}
