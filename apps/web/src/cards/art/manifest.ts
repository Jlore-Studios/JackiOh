// R10195000: real art lives outside the repository, in the site's R2 bucket. `files.json` lists each file by name with its
// hash and what the upload (`apps/web/scripts/art-upload.ts`) measured, and this manifest is read from that list, so no
// absent file is requested (Surface A, B5; R660, ART.md). Missing radiant art uses a gold-tinted base file.

// R8876000: an entry's `planes` are the layers its base picture is also delivered in, one file a depth plane, so the
// face can stack them in parallax and move each on its own. The base file is the same picture, flat.

import filesJson from "./files.json";
import { ART_PLANES, partHolds, type ArtPart, type ArtPlane } from "./pictures.ts";

export type ArtEntry = { readonly base?: true; readonly radiant?: true; readonly planes?: readonly ArtPlane[] };
export type ArtManifest = Readonly<Record<string, ArtEntry>>;

/** R10195000: one file in the bucket: the start of its SHA-256 (`ART_HASH_CHARS`) and what the convention asks about. */
export type ArtFile = {
  readonly hash: string;
  readonly bytes: number;
  readonly width: number;
  readonly height: number;
  readonly alpha: boolean;
};
/** Every delivered file, by its name (`artFileName`, `artPlaneFileName`). */
export type ArtFiles = Readonly<Record<string, ArtFile>>;

export const ART_FILES: ArtFiles = filesJson;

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

/** R10195000: the faces and layers a list of files delivers, by card id. A name that fits no card is caught by the check. */
export function artManifestOf(files: ArtFiles): ArtManifest {
  const manifest = new Map<string, { base?: true; radiant?: true; planes?: ArtPlane[] }>();
  for (const name of Object.keys(files)) {
    const stem = name.endsWith(ART_EXTENSION) ? name.slice(0, -ART_EXTENSION.length) : name;
    const plane = ART_PLANES.find((each) => stem.endsWith(`-${each}`));
    const radiant = stem.endsWith(RADIANT_SUFFIX);
    const suffix = plane === undefined ? (radiant ? RADIANT_SUFFIX : "") : `-${plane}`;
    const id = stem.slice(0, stem.length - suffix.length);
    const entry = manifest.get(id) ?? {};
    if (plane !== undefined) entry.planes = [...(entry.planes ?? []), plane];
    else if (radiant) entry.radiant = true;
    else entry.base = true;
    manifest.set(id, entry);
  }
  return Object.fromEntries(manifest);
}

export const ART_MANIFEST: ArtManifest = artManifestOf(ART_FILES);

/** R10195000: a file's key in the bucket: its hash is in it, so a repaint is a new object and a live build keeps its own. */
export function artObjectKey(name: string, hash: string): string {
  return `${name.slice(0, -ART_EXTENSION.length)}.${hash}${ART_EXTENSION}`;
}

/** The address of a delivered file, on the site's own origin (apps/edge serves the bucket there). A file the list lacks, which only a test's manifest names, keeps its plain name. */
function artSrc(name: string, files: ArtFiles): string {
  const file = Object.hasOwn(files, name) ? files[name] : undefined;
  return `${import.meta.env.BASE_URL}${ART_DIRECTORY}${file === undefined ? name : artObjectKey(name, file.hash)}`;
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
  files: ArtFiles = ART_FILES,
): { layers: readonly ArtLayer[]; tint: boolean } | null {
  const entry = Object.hasOwn(manifest, defId) ? manifest[defId] : undefined;
  if (entry?.planes === undefined || (radiant && entry.radiant === true)) return null;
  const { planes } = entry;
  const layers = ART_PLANES.filter((plane) => planes.includes(plane) && partHolds(part, plane)).map((plane) => ({ plane, src: artSrc(artPlaneFileName(defId, plane), files) }));
  return { layers, tint: radiant };
}

export function artUrl(
  defId: string,
  radiant: boolean,
  manifest: ArtManifest = ART_MANIFEST,
  files: ArtFiles = ART_FILES,
): { src: string; tint: boolean } | null {
  if (!Object.hasOwn(manifest, defId)) return null;
  const entry = manifest[defId];
  if (entry === undefined) return null;
  if (radiant && entry.radiant === true) return { src: artSrc(artFileName(defId, true), files), tint: false };
  if (entry.base === true) return { src: artSrc(artFileName(defId, false), files), tint: radiant };
  return null;
}
