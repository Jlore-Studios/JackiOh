// `/battlegrounds/leaderboard` (#9263, R9257003): the season's ratings a page at a time, the player's own row pinned above
// them. Rule 7: the order, the places and every figure are the server's.

import { useRef, useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { patchGamesWord } from "../game/countWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getBattlegroundsBoard, type BgBoard } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { useRead } from "../puzzles/useRead.ts";
import { LadderRow } from "../rank/LadderRow.tsx";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { bgTestid } from "./testids.ts";
import { rateText } from "./words.ts";
import "../auth/tavern.css";
import "./pages.css";

function Row({ row, you, testId }: { row: Omit<BgBoard["rows"][number], "rank" | "profileId" | "you"> & { rank: number | null }; you: boolean; testId: string }): ReactElement {
  const games = patchGamesWord(row.games);
  return (
    <LadderRow
      testId={testId}
      place={row.rank === null ? "–" : formatNumber(row.rank)}
      name={<Username name={row.username} />}
      note={row.top4Rate === null ? games : `${games} · ${t("Top 4: {rate}", { rate: rateText(row.top4Rate) })}`}
      figure={[t("Rating {rating}", { rating: formatNumber(row.rating) })]}
      you={you}
    />
  );
}

/** The player's own row, on whatever page the rows are, and what it takes to be listed. */
function Own({ you }: { you: BgBoard["you"] }): ReactElement {
  return (
    <section className="bg-board__own" aria-label={t("Your place")} data-testid={bgTestid.boardOwn}>
      <ul className="ladder ladder--battlegrounds">
        <Row row={you} you testId={bgTestid.boardRow} />
      </ul>
      {you.rank !== null ? null : (
        <p>
          {you.needed > 0
            ? t("Games this season: {games}. {needed} more to be on the leaderboard.", { games: formatNumber(you.games), needed: formatNumber(you.needed) })
            : t("You aren't on this list yet.")}
        </p>
      )}
    </section>
  );
}

function Page({ after, onPage }: { after: string | null; onPage: (after: string | null) => void }): ReactElement {
  const read = useRead(after ?? "", () => getBattlegroundsBoard(after));
  if (read.kind === "loading") return <Skeleton variant="rows" label={t("Loading the leaderboard…")} testId={bgTestid.boardLoading} />;
  if (read.kind === "failed") return <LoadFailed what={t("The leaderboard didn't load.")} failure={read.failure} onRetry={read.retry} testId={bgTestid.boardFailed} />;
  const { rows, nextAfter, you } = read.value;
  return (
    <>
      <Own you={you} />
      {rows.length === 0 ? (
        <EmptyState text={t("Nobody here yet.")} testId={bgTestid.boardEmpty} />
      ) : (
        <ol className="ladder ladder--battlegrounds" data-testid={bgTestid.boardRows} start={rows[0]?.rank}>
          {rows.map((row) => (
            <Row key={row.profileId} row={row} you={row.you} testId={bgTestid.boardRow} />
          ))}
        </ol>
      )}
      {after === null && nextAfter === null ? null : (
        <p className="bg-board__pages">
          <button type="button" className="button-secondary" data-testid={bgTestid.boardFirst} disabled={after === null} onClick={() => onPage(null)}>
            {t("Back to the top")}
          </button>
          <button type="button" className="button-secondary" data-testid={bgTestid.boardNext} disabled={nextAfter === null} onClick={() => onPage(nextAfter)}>
            {t("Next page")}
          </button>
        </p>
      )}
    </>
  );
}

export default function Leaderboard(): ReactElement {
  useLocale();
  const [after, setAfter] = useState<string | null>(null);
  const body = useRef<HTMLDivElement>(null);
  return (
    <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.board}>
      <BackLink to={paths.battlegrounds} title={t("Battlegrounds leaderboard")} />
      <section className="panel one-screen__frame">
        <p>{t("Ranked ratings this season, the highest first.")}</p>
        <div ref={body} className="one-screen__body one-screen__stack" role="region" tabIndex={0} aria-labelledby={PAGE_TITLE_ID}>
          <Page
            after={after}
            onPage={(next) => {
              setAfter(next);
              // The button pressed goes with its page, so the keyboard stays with the list.
              body.current?.focus({ preventScroll: true });
              if (body.current !== null) body.current.scrollTop = 0;
            }}
          />
        </div>
      </section>
    </div>
  );
}
