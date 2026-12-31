// What the board draws of the queue of premoves (docs/jlore-jlards.md JJ9): the strip that says the player is queuing,
// with every queued move in order, and the numbered marks on what the moves are on, a play's lane wearing its card.
// Pressing a move, in the strip or on the board, takes it and what follows back.

import { useLayoutEffect, useRef, type ReactElement } from "react";

import { CardArt } from "../cards/index.ts";
import { useCardInfo } from "../game/catalog.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import type { PremoveMark } from "./premoves.ts";
import { stopWords } from "./premoveWords.ts";
import { jlardsTestid } from "./testids.ts";
import { usePremoveBoard } from "./usePremoves.ts";
import "./premoves.css";

function takeBackWords(n: number, move: string): string {
  return t("Take back move {n}, {move}, and all after it", { n: formatNumber(n), move });
}

export function PremoveStrip(): ReactElement | null {
  useLocale();
  const board = usePremoveBoard();
  // The move just queued stays in sight where the strip is too narrow for them all.
  const list = useRef<HTMLOListElement>(null);
  const count = board?.queue.moves.length ?? 0;
  useLayoutEffect(() => {
    if (list.current !== null) list.current.scrollLeft = list.current.scrollWidth;
  }, [count]);
  if (board === null) return null;
  const { queue, queuing, onTakeBack, onClear } = board;
  const { moves, stop, ran } = queue;
  const state = queuing ? "queuing" : stop === null ? "running" : "stopped";
  const said =
    stop !== null
      ? stopWords(stop)
      : !queuing
        ? t("Your queue is running")
        : moves.length === 0
          ? t("Opponent's turn: moves you make now are queued")
          : t("Queued for your turn");
  return (
    <div className="jl-premoves" data-testid={jlardsTestid.premoves} data-state={state} data-count={moves.length} role="group" aria-label={t("Queued moves")}>
      <p className="jl-premoves-note" data-testid={jlardsTestid.premoveNote} role="status">
        {said}
      </p>
      {moves.length === 0 ? null : (
        <ol className="jl-premoves-list" ref={list}>
          {moves.map(({ label }, index) => {
            const n = ran + index + 1;
            return (
              <li key={n}>
                <button type="button" className="jl-premove" data-testid={jlardsTestid.premove(n)} aria-label={takeBackWords(n, label)} onClick={() => onTakeBack(n)}>
                  <span className="jl-premove-n">{formatNumber(n)}</span>
                  <span className="jl-premove-move">{label}</span>
                </button>
              </li>
            );
          })}
        </ol>
      )}
      {moves.length === 0 && stop === null ? null : (
        <button type="button" className="jl-premoves-clear" data-testid={jlardsTestid.premoveClear} aria-label={stop === null ? t("Clear the queue") : t("Dismiss")} onClick={onClear}>
          {stop === null ? t("Clear") : <Icon name="close" size="sm" />}
        </button>
      )}
    </div>
  );
}

function Ghost({ defId, radiant }: { defId: string; radiant: boolean }): ReactElement {
  const info = useCardInfo(defId, radiant);
  return (
    <span className="jl-ghost" aria-hidden="true">
      <CardArt defId={defId} radiant={radiant} tags={info.tags} type={info.type} shape="strip" />
    </span>
  );
}

function Mark({ mark, onTakeBack }: { mark: PremoveMark; onTakeBack: (n: number) => void }): ReactElement {
  useLocale();
  return (
    <button
      type="button"
      className="jl-mark"
      data-testid={jlardsTestid.premoveMark(mark.n)}
      data-ghost={mark.ghost === undefined ? undefined : "true"}
      aria-label={takeBackWords(mark.n, mark.label)}
      onClick={(event) => {
        // The card, zone or pile under it is not pressed.
        event.stopPropagation();
        onTakeBack(mark.n);
      }}
    >
      {mark.ghost === undefined ? null : <Ghost {...mark.ghost} />}
      <span className="jl-premove-n">{formatNumber(mark.n)}</span>
    </button>
  );
}

export type PremoveMarksProps = { at: string };

/** The queued moves on the element `at` (its testid), over it. Nothing where there are none, so in every other game. */
export function PremoveMarks({ at }: PremoveMarksProps): ReactElement | null {
  const board = usePremoveBoard();
  const marks = board?.marks.get(at);
  if (board === null || marks === undefined) return null;
  return (
    <span className="jl-marks" data-ghosts={marks.some(({ ghost }) => ghost !== undefined) ? "true" : undefined}>
      {marks.map((mark) => (
        <Mark key={mark.n} mark={mark} onTakeBack={board.onTakeBack} />
      ))}
    </span>
  );
}
