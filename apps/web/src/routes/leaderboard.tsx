// `/leaderboard` — the global ranked ladder (SPEC §9.12, R608, R612): Jlorious #1–#100, then each
// Grape tier. Read-only and decides nothing (CLAUDE.md rule 7): it renders `GET /api/leaderboard`
// through `rank/RankCrest.tsx` (#1650), and the hidden rating never reaches it. A row is keyed by its
// profile id and shows the player's username, never the id (R1436).
// R2778000: a Constructed / All random switch picks the season's ladder; the address carries All
// Random as `?ladder=random`. R10378000: and Jlore Jlards, `?ladder=jlards`, where the server has the mode open.

import { useEffect, useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { AutomatedBadge } from "../bots/AutomatedBadge.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import { pipsWord, placementPlayersWord } from "../game/countWords.ts";
import { getLeaderboard, keptPaths, ladderPath, type Ladder, type LeaderboardResponse } from "../net/api.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { cachedRead } from "../net/readCache.ts";
import type { ProfileFace as ProfileFaceIds } from "../profile/face.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { LadderRow } from "../rank/LadderRow.tsx";
import { divisionNumeral, rankCaption, tierName } from "../rank/rank.ts";
import RankCrest from "../rank/RankCrest.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { BackLink } from "./nav.tsx";
import { Segmented } from "../tabs/index.ts";

import "../auth/tavern.css";
import "./leaderboard.css";

/** A row's name after its player's picture (R10039002); a bot token's row is no account's, so it has none. */
function LadderName({ row }: { row: { username: string; automated?: boolean; face?: ProfileFaceIds } }): ReactElement {
  return (
    <span className="leaderboard-name">
      {row.automated === true ? null : <ProfileFace face={row.face} size="list" />}
      <Username name={row.username} />
    </span>
  );
}

export const leaderboardTestid = {
  screen: "leaderboard-screen",
  loading: "leaderboard-loading",
  error: "leaderboard-error",
  /** #1568: a failed read offers Try again. */
  retry: "leaderboard-retry",
  season: "leaderboard-season",
  you: "leaderboard-you",
  jlorious: "leaderboard-jlorious",
  tier: "leaderboard-tier",
  raisins: "leaderboard-raisins",
  /** R2778000: the Constructed / All random switch. */
  ladder: "leaderboard-ladder",
} as const;

/** R2778000: the switch's ladders, Constructed first, each with its label in English for `t()`. */
const LADDERS: readonly { ladder: Ladder; label: string }[] = [
  { ladder: "constructed", label: "Constructed" },
  { ladder: "random", label: "All random" },
  { ladder: "jlards", label: "Jlore Jlards" },
];

/** R2778000: the ladder the address asks for (`?ladder=`), Constructed for none and for one that is not offered. */
function ladderOfAddress(jlards: boolean): Ladder {
  const asked = new URLSearchParams(window.location.search).get("ladder");
  return LADDERS.find(({ ladder }) => ladder === asked && (jlards || ladder !== "jlards"))?.ladder ?? "constructed";
}

export type LeaderboardRouteProps = {
  token: string;
};

export default function LeaderboardRoute({ token }: LeaderboardRouteProps): ReactElement {
  const jlards = useJlardsOpen() === true;
  const [ladder, setLadder] = useState<Ladder>(() => ladderOfAddress(jlards));
  // R2125000: a revisit starts on the ladder the last visit kept and reads it again behind it.
  const [board, setBoard] = useState<LeaderboardResponse | null>(
    () => cachedRead<LeaderboardResponse>(token, ladderPath(keptPaths.leaderboard, ladder)) ?? null,
  );
  const [error, setError] = useState<ReadFailure | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let canceled = false;
    const path = ladderPath(keptPaths.leaderboard, ladder);
    getLeaderboard(token, ladder)
      .then((next) => {
        if (canceled) return;
        setBoard(next);
        setError(null);
      })
      .catch((cause: unknown) => {
        if (canceled) return;
        // R2125000: a read that fails behind a kept ladder leaves it and says nothing; only a first visit says why.
        const kept = cachedRead<LeaderboardResponse>(token, path);
        if (kept === undefined) setError(readFailureOf(cause));
        else {
          setBoard(kept);
          setError(null);
        }
      });
    return () => {
      canceled = true;
    };
  }, [token, attempt, ladder]);

  /** R2778000: shows another ladder, from what it kept if anything, and puts it in the address. */
  const pick = (next: Ladder): void => {
    if (next === ladder) return;
    setLadder(next);
    setError(null);
    setBoard(cachedRead<LeaderboardResponse>(token, ladderPath(keptPaths.leaderboard, next)) ?? null);
    const params = new URLSearchParams(window.location.search);
    if (next === "constructed") params.delete("ladder");
    else params.set("ladder", next);
    const query = params.toString();
    window.history.replaceState(window.history.state, "", `${window.location.pathname}${query === "" ? "" : `?${query}`}`);
  };

  return (
    <div className="app-shell tavern leaderboard-screen one-screen" data-testid={leaderboardTestid.screen}>
      <BackLink title={t("Leaderboard")} />
      <section className="panel panel--auth one-screen__frame">
        <Segmented
          label={t("Ladder")}
          testId={leaderboardTestid.ladder}
          className="row"
          value={ladder}
          onChange={pick}
          options={LADDERS.filter((entry) => jlards || entry.ladder !== "jlards").map((entry) => ({
            value: entry.ladder,
            label: t(entry.label),
          }))}
        />
        <div className="one-screen__body one-screen__stack" tabIndex={0}>
          {error !== null ? (
            <LoadFailed
              what={t("The ladder didn't load.")}
              failure={error}
              testId={leaderboardTestid.error}
              retryTestId={leaderboardTestid.retry}
              onRetry={() => {
                setError(null);
                setAttempt((before) => before + 1);
              }}
            />
          ) : null}

          {board === null && error === null ? (
            <Skeleton variant="rows" label={t("Loading the ladder…")} testId={leaderboardTestid.loading} />
          ) : null}

          {board !== null ? (
            <>
              <p data-testid={leaderboardTestid.season}>{t("Season {season}", { season: board.season })}</p>
              <p data-testid={leaderboardTestid.you}>
                <RankCrest rank={board.you} size="large" />{" "}
                {board.jlorious.some((row) => row.you) || board.tiers.some((tier) => tier.players.some((row) => row.you))
                  ? t("You're {rank}", { rank: rankCaption(board.you) })
                  : t("You're {rank} — play rated games to climb", { rank: rankCaption(board.you) })}
              </p>

              <h2 className="section-heading leaderboard-heading">{t("Jlorious")}</h2>
              {board.jlorious.length === 0 ? (
                <EmptyState text={t("No Jlorious players yet this season.")} />
              ) : (
                <ol className="ladder ladder--jlorious" data-testid={leaderboardTestid.jlorious}>
                  {board.jlorious.map((row) => (
                    <LadderRow
                      key={row.profileId}
                      you={row.you}
                      place={<RankCrest rank={{ tier: "jlorious", position: row.position }} size="small" />}
                      name={<LadderName row={row} />}
                      badge={<AutomatedBadge automated={row.automated} owner={row.ownerUsername} />}
                    />
                  ))}
                </ol>
              )}

              {board.tiers.map((tier) => (
                <section key={tier.tier} data-testid={leaderboardTestid.tier} data-tier={tier.tier}>
                  <h2 className="section-heading leaderboard-heading">
                    <RankCrest tier={tier.tier} size="small" /> {tierName(tier.tier)} ({formatNumber(tier.count)})
                  </h2>
                  {tier.players.length === 0 ? (
                    <EmptyState text={t("Nobody here yet.")} />
                  ) : (
                    <ul className="ladder ladder--tier">
                      {tier.players.map((row) => (
                        <LadderRow
                          key={row.profileId}
                          you={row.you}
                          place={<RankCrest tier={tier.tier} division={row.division} size="small" />}
                          name={<LadderName row={row} />}
                          badge={<AutomatedBadge automated={row.automated} owner={row.ownerUsername} />}
                          figure={[t("Division {division}", { division: divisionNumeral(row.division) }), pipsWord(row.pips)]}
                        />
                      ))}
                    </ul>
                  )}
                </section>
              ))}

              <p data-testid={leaderboardTestid.raisins}>
                {board.raisins === 0
                  ? t("Nobody is playing placements right now.")
                  : placementPlayersWord(board.raisins)}
              </p>
            </>
          ) : null}
        </div>
      </section>
    </div>
  );
}
