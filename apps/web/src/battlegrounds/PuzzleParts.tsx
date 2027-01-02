// What a puzzle's table tells beside the shop (R9974000): the goal, the enemy's whole side, and the shop the next
// Refresh shows. Each card is read on a hover, a hold or a press, and none can be taken.

import type { ReactElement } from "react";

import type { BgCardView, BgView } from "@jackioh/run";

import { useInspectTrigger } from "../cards/inspect/index.ts";
import { rowGroup, zonePlace } from "../game/placeWords.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { faceWords } from "./BgCard.tsx";
import { AugmentIcon } from "./bgIcons.tsx";
import { Seat } from "./Standings.tsx";
import { TableFace } from "./TableFace.tsx";
import { bgFace } from "./face.ts";
import { offeredIn } from "./shop/events.ts";
import type { PuzzleTable } from "./store.ts";
import { bgTestid } from "./testids.ts";

/** The enemy's seat in a puzzle's view. */
const ENEMY = 1;

/** `testId` names it apart: these cards' uids are not the viewer's, whose own may have the same. */
function ReadCard({ card, testId, sold = false }: { card: BgCardView; testId: string; sold?: boolean }): ReactElement | null {
  const face = bgFace(card, useLocale());
  const inspect = useInspectTrigger(face === null ? null : { key: testId, face }, { touchSheet: true });
  if (face === null) return null;
  return (
    <>
      <div className="bg-card" data-testid={testId} data-card={card.id} data-table={face.type === "Unit" ? "unit" : "card"} {...inspect.handlers}>
        <span className="bg-card__face" aria-hidden="true">
          <TableFace card={card} face={face} sold={sold} />
        </span>
        <button
          type="button"
          className="bg-card__press"
          aria-label={faceWords(face)}
          onClick={(event) => {
            inspect.openSheet(event.currentTarget);
          }}
        />
      </div>
      {inspect.overlay}
    </>
  );
}

function EnemyRow({ on, cards }: { on: "units" | "backrow"; cards: readonly (BgCardView | null)[] }): ReactElement {
  return (
    <ul className="bg-puzzle-row" data-row={on} aria-label={rowGroup("opponent", on)}>
      {cards.map((card, index) => {
        const lane = index + 1;
        return (
          <li key={lane} className="bg-puzzle-cell" data-empty={card === null ? "true" : undefined}>
            <span className="bg-heard">{zonePlace("opponent", on, lane)}</span>
            {card !== null && <ReadCard card={card} testId={bgTestid.puzzleEnemyCard(on, lane)} />}
          </li>
        );
      })}
    </ul>
  );
}

function Enemy({ view, enemy }: { view: BgView; enemy: PuzzleTable["enemy"] }): ReactElement {
  const seat = view.seats[ENEMY];
  return (
    <section className="bg-puzzle-enemy" aria-label={t("The enemy")} data-testid={bgTestid.puzzleEnemy}>
      <div className="bg-puzzle-enemy__hero">
        {seat !== undefined && (
          <ol className="bg-puzzle-seat">
            <Seat view={view} seat={seat} last={undefined} />
          </ol>
        )}
        {enemy.augments.length > 0 && (
          <ul className="bg-puzzle-marks" aria-label={t("Augments")}>
            {enemy.augments.map((id, index) => (
              <li key={`${id}-${String(index)}`}>
                <AugmentIcon id={id} numbers={enemy.augmentNumbers} />
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="bg-puzzle-rows">
        <EnemyRow on="units" cards={enemy.board} />
        {enemy.backrow.some((card) => card !== null) && <EnemyRow on="backrow" cards={enemy.backrow} />}
      </div>
    </section>
  );
}

function NextShop({ next }: { next: PuzzleTable["next"] }): ReactElement {
  const cards = next === null ? [] : offeredIn(next);
  return (
    <section className="bg-puzzle-next" aria-label={t("The next refresh")} data-testid={bgTestid.puzzleNext}>
      <p className="bg-puzzle-next__label">{t("The next refresh")}</p>
      {cards.length === 0 ? (
        <p className="bg-puzzle-next__none" data-testid={bgTestid.puzzleNextNone}>
          {t("This puzzle has no more shops to show.")}
        </p>
      ) : (
        <ul className="bg-puzzle-row" data-row="next">
          {cards.map((card, index) => (
            <li key={card.uid} className="bg-puzzle-cell">
              <ReadCard card={card} testId={bgTestid.puzzleNextCard(index + 1)} sold />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

export function PuzzleParts({ view, puzzle }: { view: BgView; puzzle: PuzzleTable }): ReactElement {
  useLocale();
  return (
    <div className="bg-puzzle">
      <div className="bg-puzzle-goal">{puzzle.goal}</div>
      <Enemy view={view} enemy={puzzle.enemy} />
      <NextShop next={puzzle.next} />
    </div>
  );
}
