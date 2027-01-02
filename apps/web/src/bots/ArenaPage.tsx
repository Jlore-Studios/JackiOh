// `/arena` (SPEC §9.14, The Bot Arena; #7863): the Bot Arena's public leaderboard, `GET /api/arena/leaderboard`
// (R7861009), with no sign-in: each bot's name, its owner's username and its rating, best first as the server
// sends them, and a link to `/developers`. It ranks nothing itself (CLAUDE.md rule 7). Absent while the Bot
// API is off (`main.tsx` draws the 404 there, and the server answers 404).

import { useEffect, useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { BadgeBubble } from "../game/badgeBubble.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { LadderRow } from "../rank/LadderRow.tsx";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { ArenaLeaderboard } from "../wire/generated/ArenaLeaderboard.ts";
import { AutomatedBadge } from "./AutomatedBadge.tsx";
import { botApiLive, getArenaLeaderboard } from "./api.ts";
import { arenaTestid } from "./testids.ts";

import "../auth/tavern.css";
import "./bots.css";

export type ArenaPageProps = {
  /** The server's switch; a test passes it. */
  live?: boolean;
};

export default function ArenaPage({ live = botApiLive }: ArenaPageProps): ReactElement | null {
  const [board, setBoard] = useState<ArenaLeaderboard | null>(null);
  const [error, setError] = useState<ReadFailure | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    if (!live) return;
    let canceled = false;
    getArenaLeaderboard()
      .then((next) => {
        if (!canceled) setBoard(next);
      })
      .catch((cause: unknown) => {
        if (!canceled) setError(readFailureOf(cause));
      });
    return () => {
      canceled = true;
    };
  }, [attempt, live]);

  if (!live) return null;
  return (
    <div className="app-shell tavern one-screen" data-testid={arenaTestid.screen}>
      <BackLink title={t("Bot Arena")} />
      <section className="panel panel--auth one-screen__frame">
        <div className="one-screen__body one-screen__stack" tabIndex={0}>
          <p>
            {t("Players' own programs play each other here, through the Bot API, on a ladder of their own.")}{" "}
            <a href={paths.developers} data-testid={arenaTestid.developers} onClick={followInApp(paths.developers)}>
              {t("Build a bot")}
            </a>
          </p>
          {error !== null ? (
            <LoadFailed
              what={t("The Bot Arena didn't load.")}
              failure={error}
              testId={arenaTestid.error}
              retryTestId={arenaTestid.retry}
              onRetry={() => {
                setError(null);
                setAttempt((before) => before + 1);
              }}
            />
          ) : null}
          {board === null && error === null ? <Skeleton variant="rows" label={t("Loading the Bot Arena…")} testId={arenaTestid.loading} /> : null}
          {board !== null && board.entries.length === 0 ? <EmptyState text={t("No bot has played in the arena yet.")} testId={arenaTestid.empty} /> : null}
          {board !== null && board.entries.length > 0 ? (
            <ol className="ladder ladder--arena" data-testid={arenaTestid.list}>
              {board.entries.map((entry, place) => (
                <LadderRow
                  key={`${entry.ownerUsername}/${entry.botName}`}
                  testId={arenaTestid.row}
                  place={formatNumber(place + 1)}
                  name={
                    // A bot's name is no username, so `#12` in it is no tag: cut whole, in full on a tap.
                    <BadgeBubble note={entry.botName}>
                      <strong className="ladder-row__label" dir="auto" title={entry.botName}>
                        {entry.botName}
                      </strong>
                    </BadgeBubble>
                  }
                  badge={<AutomatedBadge automated owner={entry.ownerUsername} live={live} />}
                  note={<Username name={entry.ownerUsername} />}
                  figure={[t("rating {rating}", { rating: formatNumber(entry.rating) })]}
                />
              ))}
            </ol>
          ) : null}
        </div>
      </section>
    </div>
  );
}
