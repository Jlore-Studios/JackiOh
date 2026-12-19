// TEMPORARY (#8144): finaleSeedScan.ts over tg-finale-201 to tg-finale-300. Removed before merge.

import { expect, it } from "vitest";

import { finaleSeedProblems } from "./finaleSeedScan.ts";

it("TEMPORARY finale seed scan 201 to 300", { timeout: 540_000 }, () => {
  const started = Date.now();
  const lines: string[] = [];
  let passed = 0;
  for (let n = 201; n <= 300 && Date.now() - started < 420_000; n += 1) {
    const seed = `tg-finale-${String(n)}`;
    const problems = finaleSeedProblems(seed, passed < 3);
    if (problems.length === 0) passed += 1;
    lines.push(`FINALE-SEED ${seed}: ${problems.length === 0 ? "PASS" : problems.join("; ")}`);
  }
  expect(lines).toEqual([]);
});
