// The one `isRecord` of the Node tasks (`wsPlayer.ts`, `stayQueued.ts`): they run in Cypress's Node process, so they
// import no browser support file.

/** A parsed JSON value that is an object (an array passes, as the tasks only read named fields off it). */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
