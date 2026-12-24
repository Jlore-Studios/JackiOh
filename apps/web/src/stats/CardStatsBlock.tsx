// Card statistics block for CardDetail (§9.11, R654), naming no data source (R661): Tier, Adjusted win rate,
// Decisiveness, Win rate and Play rate, with Games as their sample, as /stats prints them, and nothing else of the
// server's (R3185000) but the patch they were collected on (R3447000). A tap on the AI competence or
// Decisiveness label opens the same words its hover title holds (#7841). R4082000: a token reads its Created figures
// the same way; R4083000: with no Win rate or Play rate, as /stats' Created tables do. R6823000: beside them, every
// card's AI competence (how well the AI can be expected to use it), which the AI crate reads off its complexity level
// and shadow-ban sweep verdict through the WebAssembly module: no server figure, so it shows while the server's
// figures load or fail too.

import { useEffect, useState, type ReactElement } from "react";
import { INSPECT_STATS } from "../cards/inspect/testids.ts";
import { BadgeBubble } from "../game/badgeBubble.tsx";
import { complexityWords } from "../cards/inspect/complexityWords.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getCardStats, type PublicCardStat, type PublicCreatedStat } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { followInApp } from "../routes/nav.tsx";
import { ArrowIcon } from "../routes/ArrowIcon.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { AiCompetence, SweepStanding } from "../wasm/index.ts";
import { competenceOf } from "./competence.ts";
import { CARD_STATS_MIN_SAMPLE } from "./config.ts";
import { askAgain } from "./LoadProgress.tsx";
import { winPercent } from "./model.ts";
import { FromBefore, isFromBefore } from "./FromBefore.tsx";
import { collectedOn } from "./patches.ts";
import { usePlayerStats } from "./store.ts";
import { statsTestid } from "./testids.ts";
import { TierChip, adjustedText, decisivenessText, winRateText } from "./TierChip.tsx";

export type CardStatsBlockProps = {
  cardId: string;
};

type ShownStat = Pick<PublicCardStat, "games" | "tier" | "adjustedWinRate" | "decisiveness" | "hasEnoughGames" | "window"> & {
  rates: Pick<PublicCardStat, "winRate" | "playRate"> | null;
};

/** R4082000: a Created card's figures; its games are the seats that made one (R2370000). R4083000: no Win rate or Play rate. */
export function createdShown(card: PublicCreatedStat): ShownStat {
  return {
    games: card.games,
    tier: card.tier,
    adjustedWinRate: card.adjustedWinRate,
    decisiveness: card.decisiveness,
    hasEnoughGames: card.hasEnoughGames,
    window: card.window,
    rates: null,
  };
}

/** R6823000: the sweep's verdict in words. */
function sweepWords(sweep: SweepStanding): string {
  switch (sweep) {
    case "clear":
      return t("nothing found");
    case "watched":
      return t("at risk");
    case "lifted":
      return t("ban lifted");
    case "banned":
      return t("banned");
  }
}

/** R6823000: what lowered a card's AI competence, for a title. */
export function competenceTitle(competence: AiCompetence | null): string {
  return competence === null
    ? t("AI competence: how well the AI can be expected to use this card, 100% for a plain Unit.")
    : t(
        "AI competence: how well the AI can be expected to use this card, 100% for a plain Unit. Script: {level}, −{levelPoints}. AI sweep: {sweep}, −{sweepPoints}.",
        {
          level: complexityWords(competence.level),
          levelPoints: formatNumber(competence.levelPenalty),
          sweep: sweepWords(competence.sweep),
          sweepPoints: formatNumber(competence.sweepPenalty),
        },
      );
}

/** R6823000: the figure as a percentage, "—" for none. */
export function competenceText(competence: AiCompetence | null): string {
  return competence === null ? "—" : `${formatNumber(competence.percent)}%`;
}

/**
 * R6823000: the card's AI competence, a percentage the AI crate reads off its complexity level and the sweep's
 * verdict; "—" for a definition with no figure (a fused or crafted one). Its title names what lowered it, and a
 * tap on the label opens the same words in a bubble (#7841).
 */
export function AiCompetenceMetric({ cardId }: CardStatsBlockProps): ReactElement {
  const competence = competenceOf(cardId);
  const note = competenceTitle(competence);
  return (
    <div className="inspect-stats-metric">
      <BadgeBubble className="inspect-stats-metric-label" title={note} note={note}>
        {t("AI competence")}
      </BadgeBubble>
      <span className="inspect-stats-metric-value" data-testid={statsTestid.cardStatsAiCompetence}>
        {competenceText(competence)}
      </span>
    </div>
  );
}

export function CardStatsBlock({ cardId }: CardStatsBlockProps): ReactElement {
  const [stat, setStat] = useState<ShownStat | null>(null);
  /** R4552003: the typical card's decisiveness the card is read beside: a deck card's, or a Created card's. */
  const [typical, setTypical] = useState<number | undefined>(undefined);
  /** R3447000: the patch the card's figures were collected on, or null when the server names no window. */
  const [collected, setCollected] = useState<string | null>(null);
  const [minSample, setMinSample] = useState<number>(CARD_STATS_MIN_SAMPLE);
  const [attempt, setAttempt] = useState(0);
  // Loading until the read asked for now settles; it failed when that read did.
  const asked = `${cardId}\n${attempt}`;
  const [settled, setSettled] = useState<{ asked: string; failed: boolean } | null>(null);
  const loading = settled?.asked !== asked;
  const error = !loading && settled.failed;

  useLocale();
  const playerStats = usePlayerStats();
  const signedIn = readSession() !== null;

  useEffect(() => {
    let canceled = false;
    const controller = new AbortController();

    getCardStats({ card: cardId, signal: controller.signal })
      .then((res) => {
        if (canceled) return;
        setMinSample(res.minSample);
        const deck = res.cards.find((c) => c.id === cardId);
        const made = res.created?.find((c) => c.id === cardId);
        const match = deck
          ? { ...deck, rates: { winRate: deck.winRate, playRate: deck.playRate } }
          : made
            ? createdShown(made)
            : null;
        setStat(match);
        setTypical(deck ? res.tiers?.decisiveness : res.tiers?.created?.decisiveness);
        setCollected(collectedOn(res.patches ?? [], match?.window?.counted));
        setSettled({ asked, failed: false });
      })
      .catch((cause: unknown) => {
        if (canceled) return;
        // R5449000: every read of the kept snapshot follows R5186000 while the server loads it.
        void askAgain(cause).then((again) => {
          if (canceled) return;
          if (again) {
            setAttempt((before) => before + 1);
            return;
          }
          setSettled({ asked, failed: true });
        });
      });

    return () => {
      canceled = true;
      controller.abort();
    };
  }, [cardId, asked]);

  if (loading) {
    return (
      <div className="inspect-stats inspect-stats--loading" data-testid={INSPECT_STATS}>
        <span className="inspect-stats-title">{t("Statistics")}</span>
        <Skeleton variant="panel" label={t("Loading statistics…")} />
        <div className="inspect-stats-grid">
          <AiCompetenceMetric cardId={cardId} />
        </div>
      </div>
    );
  }

  if (error || !stat) {
    return (
      <div className="inspect-stats inspect-stats--error" data-testid={INSPECT_STATS}>
        <span className="inspect-stats-title">{t("Statistics")}</span>
        <p className="inspect-stats-unavailable">{t("Statistics unavailable")}</p>
        {error ? (
          <button type="button" className="inspect-stats-retry" onClick={() => setAttempt((before) => before + 1)}>
            {t("Try again")}
          </button>
        ) : null}
        <div className="inspect-stats-grid">
          <AiCompetenceMetric cardId={cardId} />
        </div>
      </div>
    );
  }

  const personalPlayed = playerStats.cards[cardId]?.played ?? 0;
  const personalRate = winPercent(playerStats);

  const { rates } = stat;

  // R4552003: the Decisiveness label's title, shown on hover and on a tap's bubble (#7841).
  const decisivenessTitle = t(
    "Decisiveness: playing this card typically moves your chance of winning by {value}, one way or the other; ± is the swing itself, not a margin of error. A typical card: {typical}.",
    { value: decisivenessText(stat.decisiveness), typical: decisivenessText(typical) },
  );

  return (
    <div className="inspect-stats" data-testid={INSPECT_STATS}>
      <div className="inspect-stats-header">
        <span className="inspect-stats-title">{t("Statistics")}</span>
        {/* R3447000: the patch the figures were collected on */}
        {collected !== null && (
          <span className="inspect-stats-sample-hint" data-testid={statsTestid.cardStatsPatch}>
            {t("Collected on patch {patch}", { patch: collected })}
          </span>
        )}
        {isFromBefore(stat.window) && <FromBefore />}
      </div>

      <div className="inspect-stats-grid">
        <div className="inspect-stats-metric">
          <span className="inspect-stats-metric-label">{t("Games")}</span>
          <span className="inspect-stats-metric-value">{formatNumber(stat.games)}</span>
        </div>
        {/* R3185000: below the floor, or from a server without them, the tier and the adjusted rate read "—", as on /stats */}
        <div className="inspect-stats-metric">
          <span className="inspect-stats-metric-label">{t("Tier")}</span>
          <span className="inspect-stats-metric-value">
            <TierChip tier={stat.hasEnoughGames ? stat.tier : null} testid={statsTestid.cardStatsTier} />
          </span>
        </div>
        <div className="inspect-stats-metric">
          <span className="inspect-stats-metric-label">{t("Adjusted win rate")}</span>
          <span className="inspect-stats-metric-value" data-testid={statsTestid.cardStatsAdjusted}>
            {stat.hasEnoughGames ? adjustedText(stat.adjustedWinRate) : "—"}
          </span>
        </div>
        {/* R4552003: how far playing the card typically moves its player's chance of winning; the ± is the swing, no margin of error. A tap on the label opens the same words in a bubble (#7841). */}
        <div className="inspect-stats-metric">
          <BadgeBubble className="inspect-stats-metric-label" title={decisivenessTitle} note={decisivenessTitle}>
            {t("Decisiveness")}
          </BadgeBubble>
          <span className="inspect-stats-metric-value" data-testid={statsTestid.cardStatsDecisiveness}>
            {stat.hasEnoughGames ? decisivenessText(stat.decisiveness) : t("not enough games")}
          </span>
        </div>
        {/* R4083000: a card no deck holds shows no Win rate or Play rate */}
        {rates !== null && (
          <>
            <div className="inspect-stats-metric">
              <span className="inspect-stats-metric-label">{t("Win rate")}</span>
              <span className="inspect-stats-metric-value">
                {stat.hasEnoughGames && rates.winRate !== null
                  ? winRateText(rates.winRate)
                  : t("not enough games")}
                {stat.hasEnoughGames ? null : (
                  <span className="inspect-stats-sample-hint"> (&lt; {formatNumber(minSample)})</span>
                )}
              </span>
            </div>
            <div className="inspect-stats-metric">
              <span className="inspect-stats-metric-label">{t("Play rate")}</span>
              <span className="inspect-stats-metric-value">{`${formatNumber(Math.round(rates.playRate * 100))}%`}</span>
            </div>
          </>
        )}
        <AiCompetenceMetric cardId={cardId} />
      </div>

      {signedIn && (
        <div className="inspect-stats-personal" data-testid="inspect-stats-personal">
          <span className="inspect-stats-personal-label">{t("Your record:")}</span>{" "}
          <span>
            {personalPlayed > 0
              ? personalRate !== null
                ? t("played {n}×, overall win rate {rate}%", { n: formatNumber(personalPlayed), rate: personalRate })
                : t("played {n}×", { n: formatNumber(personalPlayed) })
              : t("not played yet")}
          </span>
        </div>
      )}

      <div className="inspect-stats-footer">
        <a
          href={paths.statsCard(cardId)}
          className="inspect-stats-link"
          onClick={followInApp(paths.statsCard(cardId))}
        >
          {t("View full statistics")}
          <ArrowIcon direction="forward" />
        </a>
      </div>
    </div>
  );
}
