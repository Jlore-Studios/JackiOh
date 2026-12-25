import { defineConfig } from "vitest/config";

import WeightedShardSequencer from "./apps/web/src/test/shardSequencer.ts";

export default defineConfig({
  test: {
    // The web's unit tests (apps/web/vitest.config.ts, project `web`), and the Worker's
    // (apps/edge/vitest.config.ts, project `edge`): the rules, the cards, the AI and the server are tested by `cargo test`.
    projects: ["apps/edge", "apps/web"],
    // `--shard=k/K` (ci.yml's `web (unit k/K)`) deals the files by their measured time, by the table in
    // apps/web/src/test/shardWeights.ts, not by count (#3666).
    sequence: { sequencer: WeightedShardSequencer },
  },
});
