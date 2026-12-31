// A player's own standing on one ladder (R612, R2778000), as the account page and a mode's door show it.

import type { ReactElement, ReactNode } from "react";

import Username from "../auth/Username.tsx";
import { formatNumber, t } from "../i18n/i18n.ts";
import type { OwnRankResponse } from "../net/api.ts";
import { rankCaption } from "./rank.ts";
import RankCrest from "./RankCrest.tsx";

/** R2778000: one ladder's rank line and, at 1 game or more, its season record (R2255000), with the test ids it is drawn under. */
export function LadderLine({
  rank,
  testids,
  name,
  children,
}: {
  rank: OwnRankResponse;
  testids: { rank: string; seasonRecord: string };
  /** The player, where the line opens with who it is about. */
  name?: string;
  /** What ends the line. */
  children?: ReactNode;
}): ReactElement {
  return (
    <>
      <p data-testid={testids.rank}>
        {name !== undefined ? (
          <>
            <Username name={name} /> ·{" "}
          </>
        ) : null}
        <RankCrest rank={rank.rank} size="large" />{" "}
        {t("{rank} · Season {season}", { rank: rankCaption(rank.rank), season: rank.season })}
        {children}
      </p>
      {/* R2255000: the season's ranked record, labeled apart from the all-time Record; none at 0 games. */}
      {rank.record.games > 0 ? (
        <p data-testid={testids.seasonRecord}>
          {t("This season (ranked): {wins}–{losses}–{draws}", {
            wins: formatNumber(rank.record.wins),
            losses: formatNumber(rank.record.losses),
            draws: formatNumber(rank.record.draws),
          })}
        </p>
      ) : null}
    </>
  );
}

/** R607: one ladder's season best badges, under the test id it is drawn with. */
export function LadderBadges({ rank, testid }: { rank: OwnRankResponse; testid: string }): ReactElement {
  return (
    <p data-testid={testid}>
      {rank.badges.length === 0 ? (
        t("No season best yet — finish placements to earn one.")
      ) : (
        <>
          {t("Season best:")}
          {rank.badges.map((badge, index) => (
            <span key={badge.seasonId}>
              {index === 0 ? " " : t(", ")}
              <RankCrest badge={badge} size="large" />{" "}
              {t("{rank} · Season {season}", { rank: rankCaption(badge), season: badge.seasonId })}
            </span>
          ))}
        </>
      )}
    </p>
  );
}
