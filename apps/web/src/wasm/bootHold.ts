// What the boot on `/` holds back (R9647000, `engineStart.ts`). Import-free, so the readers that wait on a hold join no
// import cycle. A hold is off until the boot turns it on, so every other route, a unit test, a component spec and the
// practice worker wait for nothing.

export type BootHold = {
  hold(): void;
  /** Runs what waits, in the order it asked. Again, or never held: nothing. */
  release(): void;
  held(): boolean;
  /** Runs `run` once released: now, if nothing is held. Returns the cancel. */
  whenReleased(run: () => void): () => void;
};

function createHold(): BootHold {
  let on = false;
  let waiting: { run: () => void }[] = [];
  return {
    hold() {
      on = true;
    },
    release() {
      on = false;
      const runs = waiting;
      waiting = [];
      for (const { run } of runs) run();
    },
    held: () => on,
    whenReleased(run) {
      const entry = { run };
      if (on) waiting.push(entry);
      else run();
      return () => {
        waiting = waiting.filter((other) => other !== entry);
      };
    },
  };
}

/** The engine's module: until `/` has painted and gone idle, or the visitor shows intent, or anything calls `loadWasm()`. */
export const engineHold: BootHold = createHold();

/** What `/` does not draw with (the sound tables, the Chinese card tables, the flavour lines): until the visitor leaves it. */
export const landingHold: BootHold = createHold();
