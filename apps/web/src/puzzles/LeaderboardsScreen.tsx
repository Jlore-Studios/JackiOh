// `/puzzles/leaderboards?board=&tab=` (#8362, §17.13): the puzzle leaderboards, a page at a time, with the player's own
// place pinned above. Rule 7: every rank and number is the server's.

import { useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { moreRatedBattlesWord, moreRatedPuzzlesWord } from "../game/countWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getPuzzleBoard, type PuzzleBoard, type PuzzleBoardKind, type PuzzleBoardTab, type Puzzler } from "../net/puzzles.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { Segmented } from "../tabs/Segmented.tsx";
import { PICKED_TIERS } from "./config.ts";
import { puzzlesTestid } from "./testids.ts";
import { useRead } from "./useRead.ts";
import { tierName } from "./words.ts";

const BOARDS: readonly PuzzleBoardKind[] = ["rating", "solved", "daily", "rush", "battle"];
const TABS: readonly PuzzleBoardTab[] = ["all", ...PICKED_TIERS];

function boardName(board: PuzzleBoardKind): string {
  switch (board) {
    case "rating":
      return t("Puzzle rating");
    case "solved":
      return t("Puzzles solved");
    case "daily":
      return t("Dailies solved");
    case "rush":
      return t("Puzzle Rush");
    case "battle":
      return t("Battle rating");
  }
}

/** A rating has one list; a count has one for each tier too. */
function hasTiers(board: PuzzleBoardKind): boolean {
  return board === "solved" || board === "daily" || board === "rush";
}

function tabName(board: PuzzleBoardKind, tab: PuzzleBoardTab): string {
  if (tab !== "all") return tierName(tab);
  return board === "rush" ? t("Mixed") : t("All");
}

/** What the address asks for: the puzzle rating, and All, for none or another word. */
function askedOf(search: string): { board: PuzzleBoardKind; tab: PuzzleBoardTab } {
  const query = new URLSearchParams(search);
  const board = BOARDS.find((kind) => kind === query.get("board")) ?? "rating";
  const tab = TABS.find((name) => name === query.get("tab")) ?? "all";
  return { board, tab: hasTiers(board) ? tab : "all" };
}

function show(board: PuzzleBoardKind, tab: PuzzleBoardTab): void {
  const query = new URLSearchParams({ board });
  if (hasTiers(board) && tab !== "all") query.set("tab", tab);
  navigate(`${paths.puzzlesLeaderboards}?${query.toString()}`, { replace: true });
}

function OwnPlace({ board, you }: { board: PuzzleBoardKind; you: NonNullable<PuzzleBoard["you"]> }): ReactElement {
  return (
    <p className="puzzle-boards__own" data-testid={puzzlesTestid.boardOwn}>
      {you.rank !== null
        ? t("You are {rank}, with {value}", { rank: `#${formatNumber(you.rank)}`, value: formatNumber(you.value) })
        : you.needed > 0
          ? board === "battle"
            ? moreRatedBattlesWord(you.needed)
            : moreRatedPuzzlesWord(you.needed)
          : t("You aren't on this list yet.")}
    </p>
  );
}

function Rows({ board }: { board: PuzzleBoard }): ReactElement {
  if (board.rows.length === 0) return <p data-testid={puzzlesTestid.boardEmpty}>{t("Nobody here yet.")}</p>;
  return (
    <table className="puzzle-boards__rows" data-testid={puzzlesTestid.boardRows}>
      <thead>
        <tr>
          <th scope="col">{t("Place")}</th>
          <th scope="col">{t("Player")}</th>
          <th scope="col">{boardName(board.board)}</th>
        </tr>
      </thead>
      <tbody>
        {board.rows.map((row) => (
          <tr key={row.profileId} data-testid={puzzlesTestid.boardRow} data-you={row.you ? "you" : undefined}>
            <td>{formatNumber(row.rank)}</td>
            <td>
              <Username name={row.username} />
              {row.you ? ` ${t("(you)")}` : ""}
            </td>
            <td>{formatNumber(row.value)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function BoardPages({ who, board, tab }: { who: Puzzler; board: PuzzleBoardKind; tab: PuzzleBoardTab }): ReactElement {
  const [after, setAfter] = useState<string | null>(null);
  const read = useRead(`${board} ${tab} ${after ?? ""}`, () => getPuzzleBoard(who, board, tab, after));
  if (read.kind === "loading") return <Skeleton variant="rows" label={t("Loading the leaderboard…")} testId={puzzlesTestid.loading} />;
  if (read.kind === "failed") {
    return (
      <LoadFailed
        what={t("The leaderboard didn't load.")}
        failure={read.failure}
        onRetry={read.retry}
        testId={puzzlesTestid.failed}
        retryTestId={puzzlesTestid.retry}
      />
    );
  }
  const { nextAfter, you } = read.value;
  return (
    <>
      {you === null ? <p>{t("Sign in to see your own place.")}</p> : <OwnPlace board={board} you={you} />}
      <Rows board={read.value} />
      {after === null && nextAfter === null ? null : (
        <p className="puzzles-own">
          <button type="button" className="button-secondary" data-testid={puzzlesTestid.boardFirst} disabled={after === null} onClick={() => setAfter(null)}>
            {t("Back to the top")}
          </button>
          <button type="button" className="button-secondary" data-testid={puzzlesTestid.boardNext} disabled={nextAfter === null} onClick={() => setAfter(nextAfter)}>
            {t("Next page")}
          </button>
        </p>
      )}
    </>
  );
}

export function LeaderboardsScreen({ who, search }: { who: Puzzler; search: string }): ReactElement {
  useLocale();
  const { board, tab } = askedOf(search);
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.boards}>
      <BackLink to={paths.puzzles} title={t("Puzzle leaderboards")} />
      <section className="panel puzzles-panel one-screen__frame">
        <Segmented
          label={t("Leaderboard")}
          testId={puzzlesTestid.boardSwitch}
          className="puzzle-boards__switch"
          value={board}
          onChange={(next) => show(next, "all")}
          options={BOARDS.map((value) => ({ value, label: boardName(value) }))}
        />
        {hasTiers(board) ? (
          <Segmented
            label={t("Difficulty")}
            testId={puzzlesTestid.boardTabs}
            value={tab}
            onChange={(next) => show(board, next)}
            options={TABS.map((value) => ({ value, label: tabName(board, value) }))}
          />
        ) : null}
        <div className="one-screen__body one-screen__stack" tabIndex={0}>
          <BoardPages key={`${board} ${tab}`} who={who} board={board} tab={tab} />
        </div>
      </section>
    </div>
  );
}
