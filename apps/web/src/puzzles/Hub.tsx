// `/puzzles` (#8360, #8351): the three sub-modes, the difficulty Infinite opens on, and the player's own numbers.

import { useState, type ReactElement } from "react";

import { RUSH_STRIKES } from "@jackioh/server-config";

import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getDailyPuzzles, getOwnPuzzles, type Puzzler } from "../net/puzzles.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { ResetTag } from "../plaque/ResetTag.tsx";
import { BackLink } from "../routes/nav.tsx";
import { PICKED_TIERS, type PickedTier } from "./config.ts";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { SignInFirst } from "./SignInFirst.tsx";
import { puzzlesTestid } from "./testids.ts";
import { storedTier, TierPicker } from "./TierPicker.tsx";
import { useRead } from "./useRead.ts";
import { streakLine } from "./words.ts";

/** `held`: the line's numbers are not here yet, so it keeps its room unseen (R9218000). `mark`: what the line says, for the tests. */
type HubCard = { testid: string; name: string; line: string | null; held?: boolean; mark?: string; resets?: boolean; href: string };

function CardButton({ card }: { card: HubCard }): ReactElement {
  const { href, held = false } = card;
  return (
    <Plaque
      name={card.name}
      className="puzzles-card"
      data-testid={card.testid}
      data-route={href}
      onClick={() => navigate(href)}
      end={card.resets === true ? <ResetTag period="day" /> : null}
    >
      {card.line === null ? null : (
        <span {...heldLine(held, "plaque__line")} data-testid={held ? undefined : card.mark}>
          {card.line}
        </span>
      )}
    </Plaque>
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
      line: who === "guest" ? null : t("Your rating: {rating}", { rating: formatNumber(numbers.rating) }),
      held: ownHeld,
      mark: puzzlesTestid.rating,
      href: `${paths.puzzlesInfinite}?tier=${tier}`,
    },
    {
      testid: puzzlesTestid.rush,
      name: t("Puzzle Rush"),
      line: t("{strikes} strikes and it ends", { strikes: formatNumber(RUSH_STRIKES) }),
      href: paths.puzzlesRush,
    },
    {
      testid: puzzlesTestid.daily,
      name: t("Daily puzzle"),
      line: who === "guest" ? null : t("{solved} of {total} solved", { solved: formatNumber(solvedToday), total: formatNumber(dailyTotal) }),
      held: daily.kind !== "ready",
      resets: true,
      href: paths.puzzlesDaily,
    },
  ];
  const more: HubCard[] = [
    {
      testid: puzzlesTestid.hall,
      name: t("Puzzle hall of fame"),
      line: who === "guest" ? null : t("Solved: {score}", { score: formatNumber(numbers.hallSolved) }),
      held: ownHeld,
      href: paths.puzzlesHall,
    },
    { testid: puzzlesTestid.leaderboards, name: t("Leaderboards"), line: null, href: paths.puzzlesLeaderboards },
  ];
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.hub}>
      <BackLink to={paths.play} title={t("Puzzles")} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">
          {who === "guest" ? (
            <SignInFirst why={together("{signIn} to keep a puzzle rating.", "Sign in")} />
          ) : (
            <p {...heldLine(ownHeld, "puzzles-own")}>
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
