// Conquest series banner renders server-supplied data and enforces no rule (SPEC §9.5; R330, R332,
// R336; CLAUDE.md rule 7). Poll while the series is active: the server may advance its next pick or game.

import { useEffect, useState, type ReactElement } from "react";

import { SERIES_POLL_SECONDS } from "@jackioh/server-config";
import { BadgeBubble } from "../game/badgeBubble.tsx";
import { SERIES_BANNER_READ_ATTEMPTS, SERIES_BANNER_RETRY_MS } from "../game/config.ts";
import { pollWhileVisible } from "../game/net.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { getSeriesForMatch, type SeriesView } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { followInApp } from "./nav.tsx";
import { attempt } from "../net/errors.ts";
import "./lobby.css";

const MS_PER_SECOND = 1000;

/** `e2e/support/testids.ts` mirrors these test IDs. */
export const seriesBannerTestid = {
  banner: "series-banner",
  continue: "series-banner-continue",
  result: "series-banner-result",
  panelContinue: "result-series-continue",
  yourDeck: (slot: number): string => `series-banner-you-deck-${String(slot)}`,
  opponentDeck: (slot: number): string => `series-banner-opponent-deck-${String(slot)}`,
} as const;

function wonWords(decks: readonly { won: boolean }[]): string {
  const won = decks.filter((deck) => deck.won).length;
  return t("{won} of {total} have won a game", { won: formatNumber(won), total: formatNumber(decks.length) });
}

type SeriesResult = NonNullable<SeriesView["result"]>;

export const SERIES_OUTCOME_HEADLINE: Readonly<Record<SeriesResult["outcome"], string>> = {
  win: "You won the series",
  loss: "You lost the series",
  draw: "The series is a draw",
  abandoned: "The series was called off",
};

/** One of your pips' standing words: the `title` and the tap bubble share them (#7839). */
function yourPipStanding(deck: SeriesView["you"]["decks"][number]): string {
  return t(deck.won ? "{name}: won" : "{name}: not won yet", { name: deck.name });
}

/** An opposing pip's standing words: the slot, never a name (CLAUDE.md rule 7), shared the same way. */
function theirPipStanding(deck: SeriesView["opponent"]["decks"][number]): string {
  return t(deck.won ? "Deck {slot}: won" : "Deck {slot}: not won yet", { slot: formatNumber(deck.slot + 1) });
}

function seriesOf(answer: unknown): SeriesView | null {
  if (typeof answer !== "object" || answer === null) return null;
  const series = (answer as { series?: unknown }).series;
  if (typeof series !== "object" || series === null) return null;
  return typeof (series as { id?: unknown }).id === "string" ? (series as SeriesView) : null;
}

/**
 * Whether the answer is a well-formed `{ series: null }`: only this latches "no series" at
 * once. Anything else `seriesOf` rejects (a non-object answer, a missing or non-object
 * `series`, an object without a string `id`) is transient like a rejection and retries.
 */
function isSeriesNull(answer: unknown): boolean {
  if (typeof answer !== "object" || answer === null) return false;
  return (answer as { series?: unknown }).series === null;
}

/**
 * Poll on mount and, once a game ends, while its series continues. A failed read or a
 * malformed body is read again, up to SERIES_BANNER_READ_ATTEMPTS reads spaced
 * SERIES_BANNER_RETRY_MS apart, then settles silently (CLAUDE.md rule 7: the banner shows
 * what the server sent, never an error of its own).
 * R3213000: while the match socket holds a pushed view (`MatchSnapshot.series`), that is the series and
 * nothing is read (nor for no token, a guest's, R10420003); once it goes back to null (the socket dropped) the reads start again.
 */
export function useMatchSeries(
  token: string | null,
  matchId: string,
  gameOver: boolean,
  pushed: SeriesView | null = null,
): SeriesView | null {
  const [series, setSeries] = useState<SeriesView | null>(pushed);
  const [notSeries, setNotSeries] = useState(false);
  const poll = gameOver && series !== null && series.status !== "over";
  const live = pushed !== null;

  // A pushed view is kept as the series, so it stays shown (and polled) once the socket drops.
  const [pushedSeen, setPushedSeen] = useState(pushed);
  if (pushed !== pushedSeen) {
    setPushedSeen(pushed);
    if (pushed !== null) setSeries(pushed);
  }

  useEffect(() => {
    if (token === null) return undefined;
    const account = token;
    let canceled = false;
    let retry: ReturnType<typeof setTimeout> | undefined;
    // A failed read or a malformed body retries within the same budget, before the game is
    // over and after it alike; a spent budget settles silently, sending nothing further.
    // Exhaustion latches nothing, so a later `gameOver` flip still gets its own fresh budget
    // through this effect running again.
    function scheduleRetry(reads: number): void {
      if (canceled || reads >= SERIES_BANNER_READ_ATTEMPTS) return;
      retry = setTimeout(() => {
        read(reads + 1);
      }, SERIES_BANNER_RETRY_MS);
    }
    function read(reads: number): void {
      if (canceled) return;
      attempt(() => getSeriesForMatch(account, matchId)).then(
        (answer) => {
          if (canceled) return;
          const found = seriesOf(answer);
          if (found !== null) {
            setSeries(found);
            return;
          }
          if (isSeriesNull(answer)) setNotSeries(true);
          else scheduleRetry(reads);
        },
        () => {
          if (!canceled) scheduleRetry(reads);
        },
      );
    }
    // A pushed view wins over every read (R3213000); a push landing mid-retry cancels the
    // retry's timer through the cleanup below, as unmounting does.
    if (notSeries || live) {
      return () => {
        canceled = true;
        if (retry !== undefined) clearTimeout(retry);
      };
    }
    read(1);
    const stopRetry = (): void => {
      canceled = true;
      if (retry !== undefined) clearTimeout(retry);
    };
    if (!poll) {
      return stopRetry;
    }
    // R3205000: a hidden tab reads nothing, and reads once when it shows again; the pick itself is read
    // by the series route, which keeps running.
    // A tick is itself the retry of a live series: it reads once and, with its budget already spent,
    // schedules none, so an outage sends one read a period, not a chain per tick.
    const stopPolling = pollWhileVisible(() => read(SERIES_BANNER_READ_ATTEMPTS), SERIES_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      stopRetry();
      stopPolling();
    };
  }, [token, matchId, gameOver, poll, notSeries, live]);

  return pushed ?? (notSeries ? null : series);
}

export function nextStep(series: SeriesView, matchId: string): { href: string; label: string } | null {
  if (series.status === "over") return null;
  const next = t("Continue to game {game}", { game: formatNumber(series.gameNo) });
  if (series.status === "picking") return { href: paths.series(series.id), label: next };
  const running = series.currentMatchId;
  if (running !== null && running !== matchId) return { href: paths.match(running), label: next };
  // Before the next game exists, return to the series pick.
  return { href: paths.series(series.id), label: t("Back to the series") };
}

function WayOn({ series, matchId, testid }: { series: SeriesView; matchId: string; testid: string }): ReactElement {
  const step = nextStep(series, matchId);
  if (step === null) {
    return (
      <a href={paths.series(series.id)} data-testid={testid} onClick={followInApp(paths.series(series.id))}>
        {t("See the series")}
      </a>
    );
  }
  return (
    <a
      className="series-banner__continue"
      href={step.href}
      data-testid={testid}
      onClick={followInApp(step.href)}
    >
      {step.label}
    </a>
  );
}

export type SeriesBannerProps = { series: SeriesView | null; matchId: string; gameOver: boolean };

export function SeriesBanner({ series, matchId, gameOver }: SeriesBannerProps): ReactElement | null {
  if (series === null) return null;
  const result = series.result;
  const yours = [...series.you.decks].sort((a, b) => a.slot - b.slot);
  const theirs = [...series.opponent.decks].sort((a, b) => a.slot - b.slot);
  return (
    <div className="series-banner" data-testid={seriesBannerTestid.banner} data-series-id={series.id}>
      <span className="series-banner__score">
        {t("Conquest · You {you} – {them} Opponent", {
          you: formatNumber(series.you.wins),
          them: formatNumber(series.opponent.wins),
        })}
      </span>
      <span className="series-banner__decks" aria-label={t("Your decks: {standing}", { standing: wonWords(yours) })}>
        {t("You")}
        {yours.map((deck) => {
          const words = yourPipStanding(deck);
          return (
            <BadgeBubble
              key={deck.slot}
              className="series-banner__pip"
              data-testid={seriesBannerTestid.yourDeck(deck.slot)}
              data-won={deck.won ? "true" : "false"}
              title={words}
              note={words}
            />
          );
        })}
      </span>
      <span className="series-banner__decks" aria-label={t("Their decks: {standing}", { standing: wonWords(theirs) })}>
        {t("Them")}
        {theirs.map((deck) => {
          const words = theirPipStanding(deck);
          return (
            <BadgeBubble
              key={deck.slot}
              className="series-banner__pip"
              data-testid={seriesBannerTestid.opponentDeck(deck.slot)}
              data-won={deck.won ? "true" : "false"}
              title={words}
              note={words}
            />
          );
        })}
      </span>
      {gameOver && result !== null ? (
        <span data-testid={seriesBannerTestid.result} data-outcome={result.outcome}>
          {t(SERIES_OUTCOME_HEADLINE[result.outcome])}
        </span>
      ) : null}
      {gameOver ? <WayOn series={series} matchId={matchId} testid={seriesBannerTestid.continue} /> : null}
    </div>
  );
}

export function SeriesContinue({ series, matchId }: { series: SeriesView | null; matchId: string }): ReactElement | null {
  if (series === null) return null;
  return <WayOn series={series} matchId={matchId} testid={seriesBannerTestid.panelContinue} />;
}
