// Stryker over the Worker (#3490), via `sh scripts/mutants.sh edge` and weekly mutants.yml; gates nothing
// yet. apps/web/stryker.config.mjs explains each setting.

/** @type {import("@stryker-mutator/api/core").PartialStrykerOptions} */
export default {
  testRunner: "vitest",
  plugins: ["@stryker-mutator/vitest-runner"],
  vitest: { configFile: "vitest.config.ts", related: true },
  // config.test.ts reads files from the repository's root.
  inPlace: true,
  mutate: ["src/**/*.ts", "!src/**/*.test.ts", "!src/**/*.fake.ts"],
  ignoreStatic: true,
  // No `// @ts-nocheck` in place: vitest checks no types, and a test reads files' first lines.
  disableTypeChecks: false,
  reporters: ["clear-text", "progress", "json", "html"],
  jsonReporter: { fileName: `${process.env.MUTANTS_OUT ?? "reports/mutation"}/mutation.json` },
  htmlReporter: { fileName: `${process.env.MUTANTS_OUT ?? "reports/mutation"}/mutation.html` },
  thresholds: { high: 80, low: 60, break: null },
  tempDirName: ".stryker-tmp",
};
