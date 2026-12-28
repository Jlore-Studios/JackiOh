// `/puzzles` (#8360, #8351): the three sub-modes, the difficulty Infinite opens on, and the player's own numbers.

import { useState, type ReactElement } from "react";

import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getDailyPuzzles, getOwnPuzzles, type Puzzler } from "../net/puzzles.ts";
import { BackLink } from "../routes/nav.tsx";
import { PICKED_TIERS, type PickedTier } from "./config.ts";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlesTestid } from "./testids.ts";
import { storedTier, TierPicker } from "./TierPicker.tsx";
import { useRead } from "./useRead.ts";
import { streakLine } from "./words.ts";

/** `held`: the note's numbers are not here yet, so it keeps its room unseen (R9218000). */
type HubCard = { testid: string; name: string; line: string; note?: string | null; held?: boolean; href: string };

function CardButton({ card }: { card: HubCard }): ReactElement {
  const { href } = card;
  return (
    <button
      type="button"
      className="puzzles-card"
      data-testid={card.testid}
      data-route={href}
      onClick={() => navigate(href)}
    >
      <span className="puzzles-card__name">{card.name}</span>
      <span className="puzzles-card__line">{card.line}</span>
      {card.note == null ? null : <span {...heldLine(card.held === true, "puzzles-card__note")}>{card.note}</span>}
    </button>
  );
}

function Card({ card }: { card: HubCard }): ReactElement {
  return (
    <li>
      <CardButton card={card} />
    </li>
  );
}

export function Hub({ who }: { who: Puzzler }): ReactElement {
  useLocale();
  const [tier, setTier] = useState<PickedTier>(storedTier);
  const own = useRead(who === "account" ? "own" : null, getOwnPuzzles);
  const daily = useRead(`daily ${who}`, () => getDailyPuzzles(who, null));
  // R9218000: an account's lines are drawn before their numbers are. A guest has none, and a guest's `own` is never read.
  const numbers = own.kind === "ready" ? own.value : OWN_STAND_IN;
  const ownHeld = own.kind !== "ready";
  const solvedToday = daily.kind === "ready" ? daily.value.puzzles.filter((slot) => slot.state === "solved").length : 0;
  const dailyTotal = daily.kind === "ready" ? daily.value.puzzles.length : PICKED_TIERS.length;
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
      note: who === "guest" ? null : t("Solved today: {solved} of {total}", { solved: formatNumber(solvedToday), total: formatNumber(dailyTotal) }),
      held: daily.kind !== "ready",
      href: paths.puzzlesDaily,
    },
  ];
  const more: HubCard[] = [
    {
      testid: puzzlesTestid.hall,
      name: t("Puzzle hall of fame"),
      line: t("Twenty chosen puzzles, each with one answer."),
      note: who === "guest" ? null : t("Solved: {score}", { score: formatNumber(numbers.hallSolved) }),
      held: ownHeld,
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
            <SignInFirst why={together("{signIn} to keep a puzzle rating.", "Sign in")} />
          ) : (
            <p {...heldLine(ownHeld, "puzzles-own")}>
              <span data-testid={ownHeld ? undefined : puzzlesTestid.rating}>{t("Your puzzle rating: {rating}", { rating: formatNumber(numbers.rating) })}</span>
              <span data-testid={ownHeld ? undefined : puzzlesTestid.streak}>{streakLine(numbers.streak)}</span>
            </p>
          )}
          <ul className="puzzles-cards puzzles-cards--hub">
            {modes.map((card) =>
              card.testid === puzzlesTestid.infinite ? (
                <li key={card.testid} className="puzzles-tier-item">
                  <CardButton card={card} />
                  <TierPicker tier={tier} onPick={setTier} />
                </li>
              ) : (
                <Card key={card.testid} card={card} />
              ),
            )}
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
