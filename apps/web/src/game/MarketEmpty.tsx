// #10907: the one empty-shop line behind the Marketplace and the market prompt. Both shops
// draw the same centered `.market-empty` line (market.css); the callers keep their own words and
// test-id wiring (`t(...)` at the call site, `testId` only where one exists today).

import type { ReactElement } from "react";

export function MarketEmpty({ text, testId }: { text: string; testId?: string }): ReactElement {
  return (
    <p className="market-empty" data-testid={testId}>
      {text}
    </p>
  );
}
