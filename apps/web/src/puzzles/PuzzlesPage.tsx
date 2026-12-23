// The Puzzles screens (#8351, #8360): `/puzzles` and what is under it, one chunk behind `EngineGate`. A signed-in,
// active account plays rated; anyone else plays as a guest, sending no credential (R8356004).

import type { ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { useAccount, type Account } from "../net/gate.ts";
import { paths, usePathname, useSearch } from "../net/navigate.ts";
import type { Puzzler } from "../net/puzzles.ts";
import type { PracticeHost } from "../practice/host.ts";
import { BackLink } from "../routes/nav.tsx";
import { DailyScreen } from "./DailyScreen.tsx";
import { Hub } from "./Hub.tsx";
import { InfiniteScreen } from "./InfiniteScreen.tsx";
import { puzzlesTestid } from "./testids.ts";
import { tierOf } from "./TierPicker.tsx";
import "./puzzles.css";

function puzzlerOf(account: Account): Puzzler {
  return account.kind === "ready" && account.me.profile.status === "active" ? "account" : "guest";
}

export default function PuzzlesPage({ hostFactory }: { hostFactory?: () => PracticeHost }): ReactElement {
  useLocale();
  const path = usePathname();
  const search = useSearch();
  const account = useAccount();
  // Neither is a guest: playing on would leave a player's own tries uncounted.
  if (account.kind === "loading" || account.kind === "error") {
    return (
      <div className="app-shell tavern puzzles-screen">
        <BackLink to={paths.play} title={t("Puzzles")} />
        {account.kind === "loading" ? (
          <p role="status" data-testid={puzzlesTestid.loading}>
            {t("Loading your puzzles…")}
          </p>
        ) : (
          <LoadFailed what={t("Your account didn't load.")} failure={account} onRetry={() => account.retry?.()} retryTestId={puzzlesTestid.retry} />
        )}
      </div>
    );
  }
  const who = puzzlerOf(account);
  if (path === paths.puzzlesInfinite) {
    const tier = tierOf(search);
    return <InfiniteScreen key={`${who} ${tier}`} who={who} tier={tier} hostFactory={hostFactory} />;
  }
  if (path === paths.puzzlesDaily) return <DailyScreen key={who} who={who} search={search} hostFactory={hostFactory} />;
  return <Hub who={who} />;
}
