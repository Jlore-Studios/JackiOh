// One Battlegrounds puzzle played (§18.15): the enemy, and under them the mode's own shop screen on the puzzle's store
// (`puzzleStore.ts`), with Undo and Restart until Submit; then the verdict over the puzzle's seeds and a fight to watch.

import { useMemo, useState, useSyncExternalStore, type ReactElement } from "react";

import type { BgFightView, BgPuzzle, BgPuzzleVerdict } from "@jackioh/run";
import type { ActionBody } from "@jackioh/shared";

import { FullFacesFramed } from "../cards/fullArt.ts";
import { CardDefsProvider } from "../cards/index.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { BoardModeContext } from "../game/boardMode.ts";
import { useMarkBoardShown } from "../game/boardShown.ts";
import { CatalogContext } from "../game/catalog.ts";
import { puzzleMovesWord } from "../game/countWords.ts";
import Game from "../game/Game.tsx";
import { LogStepsContext } from "../game/logSteps.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getBattlegroundsPuzzle, type BattlegroundsPuzzleTier } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { useRead } from "../puzzles/useRead.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { battlegrounds } from "../wasm/index.ts";
import { bgLookup } from "./face.ts";
import { withHeld } from "./fight/held.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { playbackOf } from "./playback.ts";
import { PuzzleEnemy } from "./PuzzleEnemy.tsx";
import { puzzleGoalText, puzzleTierName } from "./PuzzleList.tsx";
import { createPuzzleStore, type PuzzleStore } from "./puzzleStore.ts";
import { ShopScreen } from "./ShopScreen.tsx";
import { BattlegroundsContext, useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "./battlegrounds.css";
import "./names.css";
import "./picks.css";
import "./puzzle.css";

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;
/** As in `BattlegroundsScreen.tsx`. */
const NO_DEFS = {};

/** The fight the verdict names, or null where this engine plays no such one. */
function fightOf({ watch }: BgPuzzleVerdict, round: number): BgFightView | null {
  const answer = battlegrounds({ replayCombat: { input: watch, seat: "p1" } });
  if (answer.answer !== "replay") return null;
  return { round, side: "p1", foe: { seat: 1, ghost: false }, input: watch, result: answer.replay.result, damage: 0 };
}

/** The fight played again a step at a time on the shared board (`playback.ts` and `Game`). */
function PuzzleWatch({ fight, heading }: { fight: BgFightView | null; heading: string }): ReactElement {
  const locale = useLocale();
  const [you, enemy] = useBattlegrounds().view.seats;
  const portraits = useMemo(() => ({ p1: { art: <HeroPortrait hero={you?.hero} /> }, p2: { art: <HeroPortrait hero={enemy?.hero} /> } }), [you?.hero, enemy?.hero]);
  const playback = useMemo(() => (fight === null ? null : playbackOf(fight)), [fight]);
  const views = useMemo(() => (playback?.kind === "steps" ? playback.views : []), [playback]);
  const cards = useMemo(() => withHeld(bgLookup(locale), views), [locale, views]);
  const [at, setAt] = useState(0);
  const shown = views[at];
  if (fight === null || shown === undefined) return <p data-testid={bgTestid.puzzleReplay}>{t("That fight won't play.")}</p>;
  const { winner } = fight.result;
  const step = (by: number) => () => {
    setAt((now) => Math.min(views.length - 1, Math.max(0, now + by)));
  };
  const steps = (
    <div className="bg-puzzle__steps">
      <button type="button" className="button-secondary" data-testid={bgTestid.puzzleWatchPrev} disabled={at === 0} onClick={step(-1)}>
        {t("Back")}
      </button>
      <button type="button" className="button-secondary" data-testid={bgTestid.puzzleWatchNext} disabled={at === views.length - 1} onClick={step(1)}>
        {t("Next")}
      </button>
      <span>{t("Step {at} of {steps}.", { at: formatNumber(at + 1), steps: formatNumber(views.length) })}</span>
    </div>
  );
  return (
    <div className="bg-puzzle__watch" data-testid={bgTestid.puzzleReplay} data-step={at} data-steps={views.length}>
      <p>{winner === "draw" ? t("The fight was a tie") : winner === fight.side ? t("You won the fight") : t("You lost the fight")}</p>
      <BoardModeContext.Provider value="battlegrounds">
        <LogStepsContext.Provider value={{ views, at }}>
          <CatalogContext.Provider value={cards}>
            <Game view={shown} legal={NOTHING_LEGAL} onAction={IGNORE} replay silent showOfferDraw={false} heading={heading} portraits={portraits} boardRail={steps} />
          </CatalogContext.Provider>
        </LogStepsContext.Provider>
      </BoardModeContext.Provider>
    </div>
  );
}

function Verdict({ verdict, round }: { verdict: BgPuzzleVerdict; round: number }): ReactElement {
  const [watched, setWatched] = useState<{ fight: BgFightView | null } | null>(null);
  return (
    <section className="panel bg-puzzle__verdict" aria-label={t("Verdict")} data-testid={bgTestid.puzzleVerdict}>
      <h2 role="status">{verdict.solved ? t("Solved.") : t("Not solved.")}</h2>
      <p>{t("Met in {met} of {fights} fights.", { met: formatNumber(verdict.met), fights: formatNumber(verdict.fights) })}</p>
      {watched === null ? (
        <button
          type="button"
          className="button-primary"
          data-testid={bgTestid.puzzleWatch}
          onClick={() => {
            setWatched({ fight: fightOf(verdict, round) });
          }}
        >
          {verdict.solved ? t("Watch a fight") : t("Watch a fight that missed")}
        </button>
      ) : (
        <PuzzleWatch fight={watched.fight} heading={verdict.solved ? t("A fight of the puzzle") : t("The missed fight")} />
      )}
    </section>
  );
}

function PuzzleTurn({ puzzle, tier, store }: { puzzle: BgPuzzle; tier: BattlegroundsPuzzleTier; store: PuzzleStore }): ReactElement {
  useLocale();
  // The turn fills the window as a board does: the menus' rail makes room for it.
  useMarkBoardShown();
  const { moves, rewinds, verdict, view } = useSyncExternalStore(store.subscribe, store.table, store.table);
  const still = verdict !== null || moves === 0;
  return (
    <BattlegroundsContext.Provider value={store}>
      <CardDefsProvider defs={NO_DEFS}>
        <FullFacesFramed>
          <div className="bg-screen bg-puzzle" data-testid={bgTestid.puzzlePlay(tier)} data-judged={verdict === null ? undefined : "true"}>
            <div className="bg-puzzle__head">
              <BackLink to={paths.battlegroundsPuzzles} title={t("{tier} puzzle", { tier: puzzleTierName(tier) })} />
              <p className="bg-puzzle__goal" data-testid={bgTestid.puzzleGoal}>
                {puzzleGoalText(puzzle.goal)}
              </p>
              <p data-testid={bgTestid.puzzleMoves}>{puzzleMovesWord(moves)}</p>
              <button type="button" className="button-secondary" data-testid={bgTestid.puzzleUndo} disabled={still} onClick={store.undo}>
                {t("Undo")}
              </button>
              <button type="button" className="button-secondary" data-testid={bgTestid.puzzleRestart} disabled={still} onClick={store.restart}>
                {t("Restart")}
              </button>
            </div>
            <PuzzleEnemy view={store.enemy} />
            {verdict === null ? <ShopScreen key={rewinds} onSubmit={store.submit} /> : <Verdict verdict={verdict} round={view.round} />}
          </div>
        </FullFacesFramed>
      </CardDefsProvider>
    </BattlegroundsContext.Provider>
  );
}

function PuzzleTable({ puzzle, tier }: { puzzle: BgPuzzle; tier: BattlegroundsPuzzleTier }): ReactElement {
  const [store] = useState(() => createPuzzleStore(puzzle));
  if (typeof store !== "string") return <PuzzleTurn puzzle={puzzle} tier={tier} store={store} />;
  return (
    <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.puzzlePlay(tier)}>
      <BackLink to={paths.battlegroundsPuzzles} title={t("{tier} puzzle", { tier: puzzleTierName(tier) })} />
      <section className="panel one-screen__body">
        <p role="alert" data-testid={bgTestid.refusal}>
          {t(store)}
        </p>
      </section>
    </div>
  );
}

export default function PuzzlePlay({ tier }: { tier: BattlegroundsPuzzleTier }): ReactElement {
  useLocale();
  const read = useRead(tier, () => getBattlegroundsPuzzle(tier));
  const name = puzzleTierName(tier);
  if (read.kind === "loading") return <Skeleton variant="panel" label={t("Loading the {tier} puzzle…", { tier: name })} />;
  if (read.kind === "failed") {
    return (
      <LoadFailed
        what={t("The {tier} puzzle didn't load.", { tier: name })}
        failure={read.failure}
        onRetry={read.retry}
        testId={bgTestid.puzzleFailed}
      />
    );
  }
  return <PuzzleTable puzzle={read.value.puzzle} tier={tier} />;
}
