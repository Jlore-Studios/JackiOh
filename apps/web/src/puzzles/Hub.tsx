// `/puzzles` (#8360, #8351): the three sub-modes, the difficulty Infinite opens on, and the player's own numbers.

import { useState, type ReactElement } from "react";

import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getDailyPuzzles, getOwnPuzzles, type Puzzler } from "../net/puzzles.ts";
import { BackLink } from "../routes/nav.tsx";
import type { PickedTier } from "./config.ts";
import { streakLine } from "./DailyScreen.tsx";
import { puzzlesTestid } from "./testids.ts";
import { storedTier, TierPicker } from "./TierPicker.tsx";
import { useRead } from "./useRead.ts";

type HubCard = { testid: string; name: string; line: string; note?: string | null; href: string };

function Card({ card }: { card: HubCard }): ReactElement {
  const { href } = card;
  return (
    <li>
      <button
        type="button"
        className="puzzles-card"
        data-testid={card.testid}
        data-route={href}
        onClick={() => navigate(href)}
      >
        <span className="puzzles-card__name">{card.name}</span>
        <span className="puzzles-card__line">{card.line}</span>
        {card.note == null ? null : <span className="puzzles-card__note">{card.note}</span>}
      </button>
    </li>
  );
}

export function Hub({ who }: { who: Puzzler }): ReactElement {
  useLocale();
  const [tier, setTier] = useState<PickedTier>(storedTier);
  const own = useRead(who === "account" ? "own" : null, getOwnPuzzles);
  const daily = useRead(`daily ${who}`, () => getDailyPuzzles(who, null));
  const solvedToday = daily.kind === "ready" ? daily.value.puzzles.filter((slot) => slot.state === "solved").length : null;
  const modes: HubCard[] = [
    {
      testid: puzzlesTestid.infinite,
      name: t("Infinite"),
      line: t("One puzzle after another, matched to your rating."),
      href: `${paths.puzzlesInfinite}?tier=${tier}`,
    },
    { testid: puzzlesTestid.rush, name: t("Puzzle Rush"), line: t("Solve as many as you can before the clock runs out."), href: paths.puzzlesRush },
    {
      testid: puzzlesTestid.daily,
      name: t("Daily puzzle"),
      line: t("Three new puzzles a day, the same for everyone."),
      note:
        who === "guest" || solvedToday === null || daily.kind !== "ready"
          ? null
          : t("Solved today: {solved} of {total}", { solved: formatNumber(solvedToday), total: formatNumber(daily.value.puzzles.length) }),
      href: paths.puzzlesDaily,
    },
  ];
  const more: HubCard[] = [
    {
      testid: puzzlesTestid.hall,
      name: t("Puzzle hall of fame"),
      line: t("Twenty chosen puzzles, each with one answer."),
      note: own.kind === "ready" && own.value.hallSolved > 0 ? t("Solved: {score}", { score: formatNumber(own.value.hallSolved) }) : null,
      href: paths.puzzlesHall,
    },
    { testid: puzzlesTestid.leaderboards, name: t("Leaderboards"), line: t("The best solvers, by rating, Rush score and more."), href: paths.puzzlesLeaderboards },
  ];
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.hub}>
      <BackLink to={paths.play} title={t("Puzzles")} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">
          <p>{t("You get one turn. Meet the goal, then submit.")}</p>
          {who === "guest" ? (
            <p>{t("Sign in to keep a puzzle rating.")}</p>
          ) : own.kind === "ready" ? (
            <p className="puzzles-own">
              <span data-testid={puzzlesTestid.rating}>{t("Your puzzle rating: {rating}", { rating: formatNumber(own.value.rating) })}</span>
              <span data-testid={puzzlesTestid.streak}>{streakLine(own.value.streak)}</span>
            </p>
          ) : null}
          <TierPicker tier={tier} onPick={setTier} />
          <ul className="puzzles-cards">
            {modes.map((card) => (
              <Card key={card.testid} card={card} />
            ))}
          </ul>
          <ul className="puzzles-cards">
            {more.map((card) => (
              <Card key={card.testid} card={card} />
            ))}
          </ul>
        </div>
      </section>
    </div>
  );
}
