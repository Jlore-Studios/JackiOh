// What a guest sees in place of what only an account does (#8361, R8356004): a mode, or what it keeps (#9339).
// The link goes where `why` says `{signIn}`, else after the sentence.

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { loginPath } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { puzzlesTestid } from "./testids.ts";

export function SignInFirst({ why, testId }: { why: string; testId?: string }): ReactElement {
  const to = loginPath();
  const [before = "", after] = why.split("{signIn}");
  return (
    <p data-testid={testId}>
      {before}
      {after === undefined ? " " : null}
      <a href={to} data-testid={puzzlesTestid.signIn} onClick={followInApp(to)}>
        {t("Sign in")}
      </a>
      {after}
    </p>
  );
}
