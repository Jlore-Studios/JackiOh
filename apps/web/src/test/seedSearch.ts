// The web tests' seed search (#2569), after the Rust testkit's `seed_where` (#848): a test finds its seed at
// run time instead of pinning one every card change re-deals. The search is deterministic.

/** Far below the engine's `SEED_SEARCH_BOUND` (crates/engine/src/config.rs): each try plays a whole game in a test's time. */
export const SEED_SEARCH_BOUND = 40;

/** Throws naming the prefix and the bound. `accept` builds the game from the seed and reads what the test needs. */
export function seedWhere(prefix: string, accept: (seed: string) => boolean): string {
  for (let index = 0; index < SEED_SEARCH_BOUND; index += 1) {
    const seed = `${prefix}-${String(index)}`;
    if (accept(seed)) return seed;
  }
  throw new Error(
    `no seed among the first ${String(SEED_SEARCH_BOUND)} ("${prefix}-0" to "${prefix}-${String(SEED_SEARCH_BOUND - 1)}") is accepted`,
  );
}
