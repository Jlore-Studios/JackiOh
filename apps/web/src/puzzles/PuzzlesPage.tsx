// The Puzzles screens (#8351, #8360): `/puzzles` and what is under it, one chunk, drawn without the engine or the
// board (R9337000): only a puzzle waits for them. A signed-in, active account plays rated; anyone else plays as a
// guest, sending no credential (R8356004).

import { useEffect, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { useAccount, type Account } from "../net/gate.ts";
import { paths, usePathname, useSearch } from "../net/navigate.ts";
import type { Puzzler } from "../net/puzzles.ts";
import { savingData } from "../net/saveData.ts";
import type { PracticeHost } from "../practice/host.ts";
import { BackLink } from "../routes/nav.tsx";
import { BattleScreen } from "./BattleScreen.tsx";
import { loadPuzzleBoard } from "./boardChunk.ts";
import { DailyScreen } from "./DailyScreen.tsx";
import { HallScreen } from "./HallScreen.tsx";
import { Hub } from "./Hub.tsx";
import { Loading } from "../shell/Loading.tsx";
import { InfiniteScreen } from "./InfiniteScreen.tsx";
import { LeaderboardsScreen } from "./LeaderboardsScreen.tsx";
import { RushScreen } from "./RushScreen.tsx";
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
  // R9337000: the board's code is fetched behind the menu, so a puzzle picked there waits for less; not when the
  // browser asks to save data. A failure shows on a puzzle, which asks again.
  const read = account.kind === "ready" || account.kind === "anonymous";
  useEffect(() => {
    if (!read || savingData()) return;
    void loadPuzzleBoard().catch(() => undefined);
  }, [read]);
  // Neither is a guest: playing on would leave a player's own tries uncounted.
  // Without a header, since each mode draws its own.
  if (account.kind === "loading") return <Loading what="Loading your puzzles…" slow testId={puzzlesTestid.loading} skeleton="panel" />;
  if (account.kind === "error") {
    return (
      <div className="app-shell tavern puzzles-screen one-screen">
        <BackLink to={paths.play} title={t("Puzzles")} />
        <div className="one-screen__body one-screen__stack">
          <LoadFailed what={t("Your account didn't load.")} failure={account} onRetry={() => account.retry?.()} retryTestId={puzzlesTestid.retry} />
        </div>
      </div>
    );
  }
  const who = puzzlerOf(account);
  if (path === paths.puzzlesInfinite) {
    const tier = tierOf(search);
    return <InfiniteScreen key={`${who} ${tier}`} who={who} tier={tier} hostFactory={hostFactory} />;
  }
  if (path === paths.puzzlesDaily) return <DailyScreen key={who} who={who} search={search} hostFactory={hostFactory} />;
  if (path === paths.puzzlesRush) return <RushScreen key={who} who={who} search={search} hostFactory={hostFactory} />;
  if (path === paths.puzzlesBattle) return <BattleScreen key={who} who={who} search={search} hostFactory={hostFactory} />;
  if (path === paths.puzzlesHall) return <HallScreen key={who} who={who} search={search} hostFactory={hostFactory} />;
  if (path === paths.puzzlesLeaderboards) return <LeaderboardsScreen key={who} who={who} search={search} />;
  return <Hub who={who} />;
}
