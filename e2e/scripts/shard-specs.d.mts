// The types of what TypeScript imports from shard-specs.mjs (support/stallWatch.ts).

/** A component spec's weight in seconds, by its file name. */
export function componentWeight(spec: string): number;
/** An e2e spec's weight in seconds, by its file name's two-digit prefix. */
export function specWeight(spec: string): number;
