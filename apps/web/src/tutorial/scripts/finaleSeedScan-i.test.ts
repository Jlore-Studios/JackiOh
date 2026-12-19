// TEMPORARY (#8144): finaleSeedScan.ts over tg-finale-321 to tg-finale-360. Removed before merge.

import { expect, it } from "vitest";

import { finaleSeedProblems } from "./finaleSeedScan.ts";

it("TEMPORARY finale seed scan 321 to 360", { timeout: 290_000 }, () => {
  const started = Date.now();
  const lines: string[] = [];
  let passed = 0;
  for (let n = 321; n <= 360 && Date.now() - started < 200_000; n += 1) {
    const seed = `tg-finale-${String(n)}`;
    const problems = finaleSeedProblems(seed, passed < 2);
    if (problems.length === 0) passed += 1;
    lines.push(`FINALE-SEED ${seed}: ${problems.length === 0 ? "PASS" : problems.join("; ")}`);
  }
  expect(lines).toEqual([]);
});
