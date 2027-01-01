// `/battlegrounds/puzzles` (§18.15): a puzzle a tier from the server's pool: Easy, Medium and Hard. Rule 7: the tiers,
// the goals and every figure are the server's; the answers stay beside the puzzles on the server and never
// cross to this screen.

import type { ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getBattlegroundsPuzzle, type BattlegroundsPuzzleTier } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { BackLink, followInApp } from "../routes/nav.tsx";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { useRead } from "../puzzles/useRead.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import type { BgPuzzleGoal } from "../wire/generated/BgPuzzleGoal.ts";
import { bgTestid } from "./testids.ts";
import "./pages.css";

export const PUZZLE_TIERS: readonly BattlegroundsPuzzleTier[] = ["easy", "medium", "hard"];

/** The tier's name as the list shows it. */
export function puzzleTierName(tier: BattlegroundsPuzzleTier): string {
  switch (tier) {
    case "easy":
      return t("Easy");
    case "medium":
      return t("Medium");
    case "hard":
      return t("Hard");
  }
}

/** The goal in words, as the tile and the play screen show it. */
export function puzzleGoalText(goal: BgPuzzleGoal): string {
  switch (goal.kind) {
    case "win":
      return t("Win every fight.");
    case "winWith":
      return t("Win every fight with {units} Units left or more.", { units: formatNumber(goal.units) });
    case "survive":
      return t("Live through every fight.");
    case "winWithout": {
      const forbids = [
        goal.tierUp ? t("going up a tavern tier") : null,
        goal.refresh ? t("refreshing") : null,
      ].filter((forbade) => forbade !== null);
      return t("Win every fight without {forbids}.", { forbids: forbids.join(t(" or ")) });
    }
  }
}

function Tile({ tier }: { tier: BattlegroundsPuzzleTier }): ReactElement {
  const read = useRead(tier, () => getBattlegroundsPuzzle(tier));
  const name = puzzleTierName(tier);
  if (read.kind === "loading") return <Skeleton variant="panel" label={t("Loading the {tier} puzzle…", { tier: name })} />;
  if (read.kind === "failed")
    return (
      <LoadFailed
        what={t("The {tier} puzzle didn't load.", { tier: name })}
        failure={read.failure}
        onRetry={read.retry}
        testId={bgTestid.puzzleFailed}
      />
    );
  const puzzle = read.value;
  const to = `${paths.battlegroundsPuzzles}?tier=${tier}`;
  return (
    <section className="panel" aria-label={t("{tier} puzzle", { tier: name })} data-testid={bgTestid.puzzleTile(tier)}>
      <h2>{t("{tier} puzzle", { tier: name })}</h2>
      <p data-testid={bgTestid.puzzleGoal}>{puzzleGoalText(puzzle.goal)}</p>
      <p>
        {t("Round {round} · {gold} gold · {fights} fights.", {
          round: formatNumber(puzzle.position.round),
          gold: formatNumber(puzzle.position.gold),
          fights: formatNumber(puzzle.seeds.length),
        })}
      </p>
      <p>
        <a className="button-primary" href={to} data-testid={bgTestid.puzzlePlay(tier)} onClick={followInApp(to)}>
          {t("Play the {tier} puzzle", { tier: name })}
        </a>
      </p>
    </section>
  );
}

export default function PuzzleList(): ReactElement {
  useLocale();
  return (
    <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.puzzles}>
      <BackLink to={paths.battlegrounds} title={t("Battlegrounds puzzles")} />
      <section className="panel one-screen__frame">
        <p>{t("One shop turn, then its fights. Nothing is stored and nothing is rewarded: practice.")}</p>
        <div className="one-screen__body one-screen__stack" role="region" tabIndex={0} aria-labelledby={PAGE_TITLE_ID}>
          {PUZZLE_TIERS.map((tier) => (
            <Tile key={tier} tier={tier} />
          ))}
        </div>
      </section>
    </div>
  );
}
