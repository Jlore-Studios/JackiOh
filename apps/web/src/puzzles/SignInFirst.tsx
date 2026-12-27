// What a guest sees in place of what only an account does (#8361, R8356004): a mode, or what it keeps (#9339).
// The link goes where the sentence says `{signIn}`, else after it.

import type { ReactElement } from "react";

import { loginPath } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { puzzlesTestid } from "./testids.ts";

/** `why` is `together()`'s answer: the sentence, then the link's label. */
export function SignInFirst({ why, testId }: { why: readonly string[]; testId?: string }): ReactElement {
  const to = loginPath();
  const [sentence = "", label = ""] = why;
  const [before = "", after] = sentence.split("{signIn}");
  return (
    <p data-testid={testId}>
      {before}
      {after === undefined ? " " : null}
      <a href={to} data-testid={puzzlesTestid.signIn} onClick={followInApp(to)}>
        {label}
      </a>
      {after}
    </p>
  );
}
