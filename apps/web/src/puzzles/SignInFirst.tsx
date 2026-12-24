// What a guest sees in place of a mode only an account plays (#8361, R8356004).

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { loginPath } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { puzzlesTestid } from "./testids.ts";

export function SignInFirst({ why }: { why: string }): ReactElement {
  const to = loginPath();
  return (
    <p>
      {why}{" "}
      <a href={to} data-testid={puzzlesTestid.signIn} onClick={followInApp(to)}>
        {t("Sign in")}
      </a>
    </p>
  );
}
