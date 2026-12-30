// The real-art delivery convention (R660, R10195000, ART.md): what a painted file must be for `files.json` to list it.
// Pure: it reads the bytes it is handed, or what the list says the upload measured, so convention.test.ts holds the list
// to it with no bucket and no network, and the upload (`apps/web/scripts/art-upload.ts`) refuses a file by the same rules.
// Nothing in the bundle calls it.

import { artFileName, artManifestOf, artPlaneFileName, type ArtFile, type ArtFiles, type ArtManifest } from "./manifest.ts";
import type { ArtPlane } from "./pictures.ts";

/** A delivered picture is square, this many pixels a side: the art window crops it (`object-fit: cover`). */
export const ART_SIDE_PX = 512;

/** A delivered file's largest size in bytes (96 KiB): the Card Almanac draws every card at once. */
export const ART_MAX_BYTES = 96 * 1024;

/** RIFF's container header: "RIFF", the payload's length, then the form type. */
const RIFF_TAG = "RIFF";
const WEBP_TAG = "WEBP";
const FORM_TAG_OFFSET = 8;
const CHUNK_TAG_OFFSET = 12;
const TAG_LENGTH = 4;

/** The three WebP bitstreams and where each keeps the picture's size (Google's WebP container spec). */
const LOSSY_TAG = "VP8 ";
const LOSSLESS_TAG = "VP8L";
const EXTENDED_TAG = "VP8X";
/** Lossy: a 14-bit width and height, little-endian, after the frame tag's start code. */
const LOSSY_SIZE_OFFSET = 26;
const LOSSY_SIZE_MASK = 0x3fff;
/** Lossless: after the 0x2f signature byte, width − 1 and height − 1 in 14 bits each. */
const LOSSLESS_SIGNATURE_OFFSET = 20;
const LOSSLESS_SIGNATURE = 0x2f;
const LOSSLESS_SIZE_BITS = 14;
/** Extended: canvas width − 1 and height − 1 as 24-bit little-endian numbers. */
const EXTENDED_SIZE_OFFSET = 24;
const EXTENDED_SIZE_BYTES = 3;
const BYTE_BITS = 8;
/** Extended: the flags byte's alpha bit. Lossless: the bit after the two sizes. */
const EXTENDED_FLAGS_OFFSET = 20;
const EXTENDED_ALPHA_FLAG = 0x10;
const LOSSLESS_ALPHA_SHIFT = LOSSLESS_SIZE_BITS * 2;
/** The longest header any of the three needs read. */
const HEADER_BYTES = 30;

function tagAt(bytes: Uint8Array, offset: number): string {
  return String.fromCharCode(...bytes.subarray(offset, offset + TAG_LENGTH));
}

function littleEndian(bytes: Uint8Array, offset: number, count: number): number {
  let value = 0;
  for (let i = count - 1; i >= 0; i -= 1) value = value * (1 << BYTE_BITS) + (bytes[offset + i] ?? 0);
  return value;
}

/** A WebP file's picture size, or null when the bytes are not a WebP file. */
export function webpSize(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes.length < HEADER_BYTES) return null;
  if (tagAt(bytes, 0) !== RIFF_TAG || tagAt(bytes, FORM_TAG_OFFSET) !== WEBP_TAG) return null;
  const chunk = tagAt(bytes, CHUNK_TAG_OFFSET);
  if (chunk === LOSSY_TAG) {
    return {
      width: littleEndian(bytes, LOSSY_SIZE_OFFSET, 2) & LOSSY_SIZE_MASK,
      height: littleEndian(bytes, LOSSY_SIZE_OFFSET + 2, 2) & LOSSY_SIZE_MASK,
    };
  }
  if (chunk === LOSSLESS_TAG) {
    if (bytes[LOSSLESS_SIGNATURE_OFFSET] !== LOSSLESS_SIGNATURE) return null;
    const bits = littleEndian(bytes, LOSSLESS_SIGNATURE_OFFSET + 1, 4);
    const mask = (1 << LOSSLESS_SIZE_BITS) - 1;
    return { width: (bits & mask) + 1, height: ((bits >>> LOSSLESS_SIZE_BITS) & mask) + 1 };
  }
  if (chunk === EXTENDED_TAG) {
    return {
      width: littleEndian(bytes, EXTENDED_SIZE_OFFSET, EXTENDED_SIZE_BYTES) + 1,
      height: littleEndian(bytes, EXTENDED_SIZE_OFFSET + EXTENDED_SIZE_BYTES, EXTENDED_SIZE_BYTES) + 1,
    };
  }
  return null;
}

/** Whether a WebP file (`webpSize`) says it holds transparency. */
export function webpHasAlpha(bytes: Uint8Array): boolean {
  const chunk = tagAt(bytes, CHUNK_TAG_OFFSET);
  if (chunk === EXTENDED_TAG) return ((bytes[EXTENDED_FLAGS_OFFSET] ?? 0) & EXTENDED_ALPHA_FLAG) !== 0;
  return chunk === LOSSLESS_TAG && ((littleEndian(bytes, LOSSLESS_SIGNATURE_OFFSET + 1, 4) >>> LOSSLESS_ALPHA_SHIFT) & 1) === 1;
}

/** R8876000: the layers a picture delivered in layers always has: its backdrop, painted whole, and its subject, cut out. */
export const ART_NEEDED_PLANES: readonly ArtPlane[] = ["far", "near"];

/** R10195000: how much of a file's SHA-256 (hex) the list and the bucket's key carry: 64 bits. */
export const ART_HASH_CHARS = 16;
const ART_HASH = new RegExp(`^[0-9a-f]{${String(ART_HASH_CHARS)}}$`);

/** What the convention asks about a file: read from its bytes here, or from the list, where the upload wrote it. */
export type ArtFacts = Omit<ArtFile, "hash">;

/** A WebP file's facts, or null when the bytes are not a WebP file. */
export function artFacts(bytes: Uint8Array): ArtFacts | null {
  const size = webpSize(bytes);
  return size === null ? null : { bytes: bytes.length, ...size, alpha: webpHasAlpha(bytes) };
}

function factsOf(file: Uint8Array | ArtFacts): ArtFacts | null {
  return ArrayBuffer.isView(file) ? artFacts(file) : file;
}

/** What a delivered file breaks of the convention, or null when it meets it. */
export function artFileProblem(file: Uint8Array | ArtFacts): string | null {
  const facts = factsOf(file);
  if (facts === null) return "is not a WebP file";
  if (facts.width !== ART_SIDE_PX || facts.height !== ART_SIDE_PX) {
    return `is ${String(facts.width)}x${String(facts.height)}, not ${String(ART_SIDE_PX)}x${String(ART_SIDE_PX)}`;
  }
  if (facts.bytes > ART_MAX_BYTES) return `is ${String(facts.bytes)} bytes, over ${String(ART_MAX_BYTES)}`;
  return null;
}

/**
 * Every way the art directory and the manifest disagree with each other, the catalog or the
 * convention. Empty when an artist's delivery is complete.
 */
export function artDeliveryProblems(
  manifest: ArtManifest,
  files: ReadonlyMap<string, Uint8Array | ArtFacts>,
  catalogIds: ReadonlySet<string>,
): string[] {
  const problems: string[] = [];
  const listed = new Set<string>();
  for (const [id, entry] of Object.entries(manifest)) {
    if (!catalogIds.has(id)) problems.push(`manifest: ${id} is not a catalog card or token`);
    const faces = [entry.base === true ? false : null, entry.radiant === true ? true : null].filter(
      (face): face is boolean => face !== null,
    );
    if (faces.length === 0) problems.push(`manifest: ${id} lists neither face`);
    for (const radiant of faces) {
      const name = artFileName(id, radiant);
      listed.add(name);
      const file = files.get(name);
      if (file === undefined) {
        problems.push(`${name}: listed in the manifest but missing`);
        continue;
      }
      const problem = artFileProblem(file);
      if (problem !== null) problems.push(`${name}: ${problem}`);
    }
    // R8876000: the base picture's layers, each a file of the same size and weight, every one but the backdrop see-through.
    if (entry.planes === undefined) continue;
    if (entry.base !== true) problems.push(`manifest: ${id} lists planes but no base face`);
    for (const plane of ART_NEEDED_PLANES) {
      if (!entry.planes.includes(plane)) problems.push(`manifest: ${id} lists planes without ${plane}`);
    }
    for (const plane of entry.planes) {
      const name = artPlaneFileName(id, plane);
      listed.add(name);
      const file = files.get(name);
      if (file === undefined) {
        problems.push(`${name}: listed in the manifest but missing`);
        continue;
      }
      const problem = artFileProblem(file) ?? (plane !== "far" && factsOf(file)?.alpha !== true ? "has no transparency, so it would hide the layers behind it" : null);
      if (problem !== null) problems.push(`${name}: ${problem}`);
    }
  }
  for (const name of files.keys()) {
    if (!listed.has(name)) problems.push(`${name}: in the art directory but not in the manifest`);
  }
  return problems.sort();
}

/** R10195000: every way the list breaks the convention: a hash that is not one, and all `artDeliveryProblems` finds. */
export function artListProblems(files: ArtFiles, catalogIds: ReadonlySet<string>): string[] {
  const hashes = Object.entries(files).flatMap(([name, file]) => (ART_HASH.test(file.hash) ? [] : [`${name}: ${file.hash} is not a hash`]));
  return [...hashes, ...artDeliveryProblems(artManifestOf(files), new Map(Object.entries(files)), catalogIds)].sort();
}

/** R10195000: the list with `delivered`, painted files by name, added or replaced, in name order, and what is wrong with it. */
export function withDelivery(
  files: ArtFiles,
  delivered: ReadonlyMap<string, { readonly hash: string; readonly bytes: Uint8Array }>,
  catalogIds: ReadonlySet<string>,
): { files: ArtFiles; problems: string[] } {
  const next = new Map(Object.entries(files));
  const problems: string[] = [];
  for (const [name, { hash, bytes }] of delivered) {
    const facts = artFacts(bytes);
    if (facts === null) problems.push(`${name}: is not a WebP file`);
    else next.set(name, { hash, ...facts });
  }
  const sorted = Object.fromEntries([...next].sort(([a], [b]) => (a < b ? -1 : 1)));
  return { files: sorted, problems: [...problems, ...artListProblems(sorted, catalogIds)] };
}
