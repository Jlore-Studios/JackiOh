// Reading untrusted JSON (a server body, a stored value, a bundled manifest) safely.
// #7887 PROOF ONLY, reverted before merge: a change under apps/web/src/wire/ widens e2e smoke to shard 3's 13 specs.

/** A JSON object: not null, not an array. */
export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** A non-negative safe integer: a count read from outside. */
export function isCount(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

/** An array of strings and nothing else (an empty array among them). */
export function isStringArray(value: unknown): value is string[] {
  return Array.isArray(value) && value.every((entry) => typeof entry === "string");
}

/**
 * Issue #4015: false for a key parsed from outside that must never become an object key (prototype
 * pollution): `__proto__`, `constructor` and `prototype`.
 */
export function isSafeKey(key: string): boolean {
  return key !== "__proto__" && key !== "constructor" && key !== "prototype";
}
