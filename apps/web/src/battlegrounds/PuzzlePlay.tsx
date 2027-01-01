// One Battlegrounds puzzle played (§18.15): the shop turn with Undo and Restart until Submit, then the verdict
// over the puzzle's own seeds and a fight to watch. The turn is local, through the wasm `battlegrounds` call the
// R9971003 test holds to the server's verdict; the client enforces nothing (CLAUDE.md rule 7): every refusal is
// the engine's sentence, shown in words.

import { useMemo, useState, type ReactElement } from "react";

import type { BgAction, BgCardView, BgFightView, BgPuzzle, BgPuzzleVerdict, BgState, BgView } from "@jackioh/run";
import type { ActionBody } from "@jackioh/shared";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { CatalogContext } from "../game/catalog.ts";
import { puzzleWinnerWord } from "../game/countWords.ts";
import { BoardModeContext } from "../game/boardMode.ts";
import Game from "../game/Game.tsx";
import { LogStepsContext } from "../game/logSteps.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getBattlegroundsPuzzle, type BattlegroundsPuzzleTier } from "../net/battlegrounds.ts";
import { paths } from "../net/navigate.ts";
import { BackLink } from "../routes/nav.tsx";
import { PAGE_TITLE_ID } from "../routes/PageTitle.tsx";
import { useRead } from "../puzzles/useRead.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { battlegrounds } from "../wasm/index.ts";
import { bgLookup } from "./face.ts";
import { withHeld } from "./fight/held.tsx";
import { planMove, powerMove, type BgPlace, type BgSource } from "./moves.ts";
import { playbackOf } from "./playback.ts";
import { puzzleGoalText, puzzleTierName } from "./PuzzleList.tsx";
import { bgTestid } from "./testids.ts";
import "./pages.css";

function stateOf(puzzle: BgPuzzle, log: BgAction[]): BgState | string {
  const answer = battlegrounds({ puzzleTurn: { puzzle, log } });
  if (answer.answer === "refused") return answer.refusal;
  if (answer.answer !== "state") return "The puzzle didn't open.";
  return answer.state;
}

function viewOf(state: BgState): BgView | string {
  const answer = battlegrounds({ view: { state, seat: 0 } });
  if (answer.answer === "refused") return answer.refusal;
  if (answer.answer !== "view") return "The puzzle didn't open.";
  return answer.view;
}

function cardName(card: BgCardView): string {
  const stats = `${String(card.attack)}/${String(card.health)}`;
  return card.id === undefined ? t("Card {uid} ({stats})", { uid: formatNumber(card.uid), stats }) : `${card.id} ${stats}`;
}

const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

/** The verdict's missed fight, played again step by step on the shared board (`playback.ts` and `Game`). */
function PuzzleWatch({ fight }: { fight: BgFightView }): ReactElement {
  const locale = useLocale();
  const playback = playbackOf(fight);
  const views = useMemo(() => (playback.kind === "steps" ? playback.views : []), [playback]);
  const cards = useMemo(() => withHeld(bgLookup(locale), views), [locale, views]);
  const [at, setAt] = useState(0);
  if (playback.kind !== "steps" || views.length === 0) {
    return <p data-testid={bgTestid.puzzleReplay}>{t("That fight won't play.")}</p>;
  }
  const shown = views[Math.min(at, views.length - 1)];
  if (shown === undefined) return <p data-testid={bgTestid.puzzleReplay}>{t("That fight won't play.")}</p>;
  return (
    <div data-testid={bgTestid.puzzleReplay} data-step={String(at)} data-steps={String(views.length)}>
      <p>{puzzleWinnerWord(fight.result.winner, fight.result.attacks, fight.result.hash)}</p>
      <p>{t("Step {at} of {steps}.", { at: formatNumber(at + 1), steps: formatNumber(views.length) })}</p>
      <BoardModeContext.Provider value="battlegrounds">
        <LogStepsContext.Provider value={{ views, at }}>
          <CatalogContext.Provider value={cards}>
            <Game view={shown} legal={NOTHING_LEGAL} onAction={IGNORE} replay silent showOfferDraw={false} heading={t("The missed fight")} />
          </CatalogContext.Provider>
        </LogStepsContext.Provider>
      </BoardModeContext.Provider>
      <p>
        <button type="button" className="button-secondary" data-testid={bgTestid.puzzleWatchPrev} disabled={at === 0} onClick={() => setAt((step) => Math.max(0, step - 1))}>
          {t("Back")}
        </button>{" "}
        <button type="button" className="button-secondary" data-testid={bgTestid.puzzleWatchNext} disabled={at >= views.length - 1} onClick={() => setAt((step) => Math.min(views.length - 1, step + 1))}>
          {t("Next")}
        </button>
      </p>
    </div>
  );
}

export default function PuzzlePlay({ tier }: { tier: BattlegroundsPuzzleTier }): ReactElement {
  useLocale();
  const read = useRead(tier, () => getBattlegroundsPuzzle(tier));
  const [log, setLog] = useState<BgAction[]>([]);
  const [refusal, setRefusal] = useState<string | null>(null);
  const [verdict, setVerdict] = useState<BgPuzzleVerdict | null>(null);
  const [watch, setWatch] = useState<{ fight: BgFightView } | string | null>(null);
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
  const { puzzle } = read.value;

  const turn = stateOf(puzzle, log);
  if (typeof turn === "string") {
    return (
      <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.puzzlePlay(tier)}>
        <BackLink to={paths.battlegroundsPuzzles} title={t("Battlegrounds puzzles")} />
        <section className="panel one-screen__frame">
          <p data-testid={bgTestid.refusal}>{t(turn)}</p>
          <p>
            <button type="button" className="button-secondary" onClick={() => setLog([])}>
              {t("Restart the turn")}
            </button>
          </p>
        </section>
      </div>
    );
  }
  const seen = viewOf(turn);
  if (typeof seen === "string") {
    return (
      <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.puzzlePlay(tier)}>
        <BackLink to={paths.battlegroundsPuzzles} title={t("Battlegrounds puzzles")} />
        <section className="panel one-screen__frame">
          <p data-testid={bgTestid.refusal}>{t(seen)}</p>
        </section>
      </div>
    );
  }
  const view = seen;
  const frozen = verdict !== null;

  const send = (move: BgAction): void => {
    if (frozen) return;
    const next = [...log, move];
    const checked = battlegrounds({ puzzleTurn: { puzzle, log: next } });
    if (checked.answer === "refused") {
      setRefusal(checked.refusal);
      return;
    }
    if (checked.answer !== "state") {
      setRefusal("The puzzle didn't take that.");
      return;
    }
    setRefusal(null);
    setLog(next);
  };

  const from = (source: BgSource, place: BgPlace): void => {
    const planned = planMove(view, source, place);
    if (planned === null || planned.do !== "act") {
      setRefusal("That goes nowhere.");
      return;
    }
    send(planned.action);
  };

  const firstFreeLane = (row: readonly (BgCardView | null)[]): number | null => {
    const at = row.findIndex((card) => card === null);
    return at === -1 ? null : at + 1;
  };

  const playCard = (card: BgCardView): void => {
    const lane = firstFreeLane(view.own.board);
    if (lane === null) {
      setRefusal("No lane is free.");
      return;
    }
    from({ on: "hand", card }, { on: "units", lane });
  };

  const shopUnits = [...view.own.shop.units, view.own.shop.spell, view.own.shop.backrow].filter(
    (card): card is BgCardView => card !== null,
  );
  const board = view.own.board.map((card, index) => ({ card, lane: index + 1 }));
  const backrow = view.own.backrow.map((card, index) => ({ card, lane: index + 1 }));

  const submit = (): void => {
    if (frozen) return;
    const judged = battlegrounds({ puzzleVerdict: { puzzle, log } });
    if (judged.answer === "refused") {
      setRefusal(judged.refusal);
      return;
    }
    if (judged.answer !== "puzzleVerdict") {
      setRefusal("The puzzle didn't judge that.");
      return;
    }
    setRefusal(null);
    setWatch(null);
    setVerdict(judged.verdict);
  };

  const look = (): void => {
    if (verdict === null) return;
    const replayed = battlegrounds({ replayCombat: { input: verdict.watch, seat: "p1" } });
    if (replayed.answer === "refused") {
      setWatch(replayed.refusal);
      return;
    }
    if (replayed.answer !== "replay") {
      setWatch("That fight won't play.");
      return;
    }
    setWatch({
      fight: { round: turn.round, side: "p1", foe: { seat: 1, ghost: false }, input: verdict.watch, result: replayed.replay.result, damage: 0 },
    });
  };

  return (
    <div className="app-shell tavern bg-pages one-screen" data-testid={bgTestid.puzzlePlay(tier)}>
      <BackLink to={paths.battlegroundsPuzzles} title={t("{tier} puzzle", { tier: name })} />
      <section className="panel one-screen__frame">
        <div className="one-screen__body one-screen__stack" role="region" tabIndex={0} aria-labelledby={PAGE_TITLE_ID}>
        <p data-testid={bgTestid.puzzleGoal}>{puzzleGoalText(puzzle.goal)}</p>
        <p>{t("Round {round} · {gold} gold · {moves} moves.", { round: formatNumber(turn.round), gold: formatNumber(view.own.gold), moves: formatNumber(log.length) })}</p>
        {refusal === null ? null : <p data-testid={bgTestid.refusal}>{t(refusal)}</p>}

        <h2>{t("Shop")}</h2>
        <ul>
          {shopUnits.map((card) => (
            <li key={card.uid}>
              <span>{cardName(card)}</span>{" "}
              <button
                type="button"
                className="button-secondary"
                data-testid={bgTestid.puzzleAction(`buy-${String(card.uid)}`)}
                disabled={frozen}
                onClick={() => from({ on: "shop", card }, { on: "hand" })}
              >
                {t("Buy")}
              </button>
            </li>
          ))}
        </ul>
        <p>
          <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction("refresh")} disabled={frozen} onClick={() => send({ type: "refresh", round: turn.round })}>
            {t("Refresh")}
          </button>{" "}
          <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction("tier-up")} disabled={frozen} onClick={() => send({ type: "tierUp", tier: (turn.seats[0]?.tier ?? 0) + 1 })}>
            {t("Go up a tier")}
          </button>{" "}
          <button
            type="button"
            className="button-secondary"
            data-testid={bgTestid.puzzleAction("power")}
            disabled={frozen}
            onClick={() => {
              const move = powerMove(view);
              send(move.do === "act" ? move.action : { type: "heroPower", round: turn.round });
            }}
          >
            {t("Hero power")}
          </button>
        </p>

        <h2>{t("Hand")}</h2>
        <ul>
          {view.own.hand.map((card) => (
            <li key={card.uid}>
              <span>{cardName(card)}</span>{" "}
              <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction(`play-${String(card.uid)}`)} disabled={frozen} onClick={() => playCard(card)}>
                {t("Play")}
              </button>{" "}
              <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction(`sell-${String(card.uid)}`)} disabled={frozen} onClick={() => from({ on: "hand", card }, { on: "tavern" })}>
                {t("Sell")}
              </button>
            </li>
          ))}
        </ul>

        <h2>{t("Warband")}</h2>
        <ul>
          {[...board, ...backrow].map(({ card }) =>
            card === null ? null : (
              <li key={card.uid}>
                <span>{cardName(card)}</span>{" "}
                <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction(`sell-${String(card.uid)}`)} disabled={frozen} onClick={() => send({ type: "sell", uid: card.uid })}>
                  {t("Sell")}
                </button>
              </li>
            ),
          )}
        </ul>
        {view.own.finds.length === 0 ? null : (
          <>
            <h2>{t("Discover")}</h2>
            <ul>
              {view.own.finds.flatMap((find) =>
                find.options.map((card) => (
                  <li key={card.uid}>
                    <span>{cardName(card)}</span>{" "}
                    <button type="button" className="button-secondary" data-testid={bgTestid.puzzleAction(`pick-${String(card.uid)}`)} disabled={frozen} onClick={() => send({ type: "pickFind", uid: card.uid })}>
                      {t("Take")}
                    </button>
                  </li>
                )),
              )}
            </ul>
          </>
        )}

        <p>
          <button type="button" className="button-secondary" data-testid={bgTestid.puzzleUndo} disabled={frozen || log.length === 0} onClick={() => { setRefusal(null); setLog(log.slice(0, -1)); }}>
            {t("Undo")}
          </button>{" "}
          <button type="button" className="button-secondary" data-testid={bgTestid.puzzleRestart} disabled={frozen || log.length === 0} onClick={() => { setRefusal(null); setLog([]); }}>
            {t("Restart")}
          </button>{" "}
          <button type="button" className="button-primary" data-testid={bgTestid.puzzleSubmit} disabled={frozen} onClick={submit}>
            {t("Submit")}
          </button>
        </p>

        {verdict === null ? null : (
          <section aria-label={t("Verdict")} data-testid={bgTestid.puzzleVerdict}>
            <p>{verdict.solved ? t("Solved.") : t("Not solved.")}</p>
            <p>{verdict.reason}</p>
            <p>{t("Met in {met} of {fights} fights.", { met: formatNumber(verdict.met), fights: formatNumber(verdict.fights) })}</p>
            <p>
              <button type="button" className="button-secondary" data-testid={bgTestid.puzzleWatch} onClick={look}>
                {t("Watch a fight")}
              </button>
            </p>
            {watch === null ? null : typeof watch === "string" ? (
              <p data-testid={bgTestid.refusal}>{t(watch)}</p>
            ) : (
              <PuzzleWatch key={verdict.watch.seed} fight={watch.fight} />
            )}
          </section>
        )}
        </div>
      </section>
    </div>
  );
}
