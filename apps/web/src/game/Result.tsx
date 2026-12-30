// The board's game-over state (BUILD M5-T4 `gameOver`), in two forms:
//  - `panel`: a dimmed board and a panel with the outcome, why, and the route's own ways on
//    (`actions`), plus "View the board", which folds it to the chip;
//  - `chip`: one line at the foot of the screen, with "Result" to open the panel again. Practice asks
//    for this form from the start, because its own result dialog (PracticeResult) is the panel there.
// Both wait for the effects layer's Victory / Defeat sequence (`revealMs`) instead of sitting under
// its word, when it plays: only a result that arrived on the mounted board (`arrived`, R4734000)
// waits. Neither is a rule (CLAUDE.md rule 7): it reads `PlayerView.result`, and the opponent's
// hand once the view reveals it. `data-reason` keeps the engine's own reason for tests.
//
// R434: the game's end reveals both hands. When the view shows the opponent's (`reveal.ts`), the
// panel lists it as "Their hand", and the chip's button opens it in the list dialog (TheirHand.tsx).

import { createContext, useContext, useEffect, useRef, useState, type CSSProperties, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";

import type { GameOverReason, PlayerId, PlayerView } from "@jackioh/shared";

import { PortraitArt } from "../emotes/PortraitArt.tsx";
import { prefersReducedMotion } from "../settings/motion.ts";
import { testid, type SeatFace } from "./contract.ts";
import { MATCH_FOE, resultReason as gameOverReason } from "./gameOverWords.ts";
import { seatOutcome, type SeatOutcome } from "./outcome.ts";
import { revealedOpponentHand } from "./reveal.ts";
import { TheirHand, TheirHandButton, type TheirHandProps } from "./TheirHand.tsx";
import { FX_LETHAL_LEAD_MAX_MS, FX_RESULT_MS } from "../fx/constants.ts";
import { getFxSettings } from "../fx/settings.ts";
import { readSettings } from "../settings/index.ts";
import { t, useLocale } from "../i18n/i18n.ts";

type Result = NonNullable<PlayerView["result"]>;

export type ResultOutcome = SeatOutcome;
export type ResultForm = "panel" | "chip";

/** R1843004: the other player's `fled` is a draw for the viewer (`outcome.ts`). */
export function outcomeFor(result: Result, viewer: PlayerId): ResultOutcome {
  return seatOutcome(result.winner, result.reason, viewer);
}

/** R3791000: whether the result's own words already say the opponent left ("Your opponent left the match."): their disconnect, this seat's win. */
export function resultSaysOpponentLeft(result: Result, viewer: PlayerId): boolean {
  return result.reason === "disconnect" && outcomeFor(result, viewer) === "win";
}

/** BUILD M5-T4's overlay words, which e2e reads (`cy.expectResult`). */
export const RESULT_WORD: Readonly<Record<ResultOutcome, string>> = { win: "Win", loss: "Loss", draw: "Draw" };

/**
 * Why the game ended, as the viewer would say it. `winner` is the result's, which tells a draw by two
 * fleers from the other player's flight (R1843002).
 */
export function resultReason(outcome: ResultOutcome, reason: GameOverReason, winner: PlayerId | "draw" | null = null): string {
  return gameOverReason(outcome, reason, winner, MATCH_FOE);
}

/**
 * How long the result waits: the effects layer replays the killing blow in at most
 * FX_LETHAL_LEAD_MAX_MS and then plays Victory / Defeat in FX_RESULT_MS; with no effects to watch, 0.
 */
export function resultRevealMs(): number {
  let reduced = prefersReducedMotion();
  try {
    reduced ||= readSettings().reduceMotion;
  } catch {
    // Unreadable settings are the defaults: motion on.
  }
  if (reduced || getFxSettings().intensity === "off") return 0;
  return FX_LETHAL_LEAD_MAX_MS + FX_RESULT_MS;
}

/** R434: what the result shows of the opponent's hand, once the view reveals it; else null. */
export function theirHandOf(view: PlayerView): TheirHandProps | null {
  const cards = revealedOpponentHand(view);
  return cards === null ? null : { view, cards };
}

/** Whether the result panel around it has come in; true outside one. */
const ResultRevealedContext = createContext(true);

/**
 * Its children once the result panel it sits in has come in (`data-revealed`), so what plays in them
 * is seen playing and not over before the panel shows: the XP reveal of #1664.
 */
export function OnceRevealed({ children }: { children: ReactNode }): ReactElement | null {
  return useContext(ResultRevealedContext) ? <>{children}</> : null;
}

/** One branch of the winner's laurel, as its leaves' places along the ring: degrees from its foot, and their length. */
const LAUREL_LEAVES = [18, 38, 58, 78, 98, 118, 138].map((deg, i) => ({ deg, long: 15 - i }));
const LAUREL_RING = 45;

/** R10186000: the viewer's own portrait over a win, in a drawn laurel. A picture only: the word beside it says who won. */
function WinnerPortrait({ face }: { face: SeatFace }): ReactElement {
  const branch = LAUREL_LEAVES.map(({ deg, long }) => (
    <g key={deg} transform={`rotate(${String(-deg)}) translate(0 ${String(LAUREL_RING)})`}>
      <path d={`M0 0 Q${String(long / 2)} -6 ${String(long)} 0 Q${String(long / 2)} 5 0 0Z`} transform="rotate(-28)" />
      <path d={`M0 0 Q${String(long / 2)} -5 ${String(long)} 0 Q${String(long / 2)} 6 0 0Z`} transform="rotate(38)" />
    </g>
  ));
  return (
    <span className="result-winner" data-testid="result-winner" aria-hidden="true">
      <svg className="result-winner__laurel" viewBox="-62 -62 124 124">
        <g>{branch}</g>
        <g transform="scale(-1 1)">{branch}</g>
      </svg>
      {typeof face === "string" ? (
        <PortraitArt portrait={face} className="result-winner__art" still />
      ) : (
        <span className="portrait-art result-winner__art">{face.art}</span>
      )}
    </span>
  );
}

type GameResultProps = {
  result: Result;
  viewer: PlayerId;
  form: ResultForm;
  /** The route's ways on, shown in the panel form. */
  actions?: ReactNode;
  /** The route's news of the game, drawn in the panel form under the reason (a ranked match's rank moves, R2388000). */
  underReason?: ReactNode;
  /** #3727: why the game ended in the route's words, already translated, over `resultReason`'s. */
  reasonText?: string;
  /** The animation-runner marker (BUILD M5-T4). */
  animating?: string;
  /** R434: the opponent's hand, once the view reveals it (`revealedOpponentHand`), and its view. */
  theirHand?: TheirHandProps | null;
  /** The route's way back to its own result dialog, drawn beside `Their hand` in the chip form (practice). */
  onOpenResult?: () => void;
  /** The chip's `practice-outcome` button that opens the route's result dialog. */
  openResultTestId?: string;
  /**
   * R4734000: whether the result arrived on the mounted board: its shown view went from no result to one,
   * the change the effects layer plays the killing blow and Victory / Defeat on. Only then does the panel
   * wait `resultRevealMs()`; absent or false, it comes in at once, since nothing plays.
   */
  arrived?: boolean;
  /** R10186000: the viewer's portrait, as their hero wears it, which a win's panel shows. */
  face?: SeatFace;
  /** #7906: End turn's housing in the board (`Board`'s `chipHostRef`), where the chip form is drawn. */
  chipHost?: HTMLElement | null;
};

export function GameResult({
  result,
  viewer,
  form,
  actions,
  underReason,
  reasonText,
  animating,
  theirHand = null,
  onOpenResult,
  openResultTestId,
  arrived = false,
  face,
  chipHost = null,
}: GameResultProps): ReactElement | null {
  useLocale();
  const outcome = outcomeFor(result, viewer);
  // Only the first appearance waits for the effects layer; a fold or an unfold is immediate.
  const [open, setOpen] = useState(form === "panel");
  const [toggled, setToggled] = useState(false);
  const [revealMs] = useState(() => (arrived ? resultRevealMs() : 0));
  // Until it has come in, it is transparent and takes no pointer, so nothing under it is blocked.
  const [revealed, setRevealed] = useState(revealMs === 0);
  useEffect(() => {
    if (revealed) return undefined;
    const timer = window.setTimeout(() => {
      setRevealed(true);
    }, revealMs);
    return () => {
      window.clearTimeout(timer);
    };
  }, [revealed, revealMs]);
  const shownForm: ResultForm = form === "panel" && open ? "panel" : "chip";
  const delay: CSSProperties | undefined =
    toggled || revealMs === 0 ? undefined : { animationDelay: `${String(revealMs)}ms` };
  const revealedAttr = revealed ? "true" : "false";

  // The panel takes focus as it comes in (and again when "Result" reopens it), on its first way on,
  // as PracticeResult does with Play again: a keyboard is where the next move is.
  const firstAction = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (shownForm !== "panel" || !revealed) return;
    firstAction.current?.querySelector<HTMLElement>("button, a")?.focus({ preventScroll: true });
  }, [shownForm, revealed]);

  // #7906: the chip is drawn in End turn's housing (`chipHost`), out of flow; it waits for the housing.
  if (shownForm === "chip" && chipHost === null) return null;

  const overlay = (
    <div
      className="result-overlay"
      data-testid={testid.result}
      data-animating={animating}
      data-form={shownForm}
      data-outcome={outcome}
      data-reason={result.reason}
      data-revealed={revealedAttr}
      role="status"
      style={delay}
    >
      {shownForm === "panel" && outcome === "win" && face !== undefined ? <WinnerPortrait face={face} /> : null}
      <strong className="result-overlay__word">{result.reason === "puzzle-submitted" ? t("Submitted") : t(RESULT_WORD[outcome])}</strong>
      <span className="result-overlay__reason">{reasonText ?? t(resultReason(outcome, result.reason, result.winner))}</span>
      {shownForm === "panel" ? underReason : null}
      {shownForm === "panel" && theirHand !== null ? <TheirHand view={theirHand.view} cards={theirHand.cards} /> : null}
      {shownForm === "panel" ? (
        <div className="result-overlay__actions" ref={firstAction}>
          <ResultRevealedContext.Provider value={revealed}>{actions}</ResultRevealedContext.Provider>
          <button
            type="button"
            className="result-overlay__view"
            data-testid="result-view-board"
            onClick={() => {
              setToggled(true);
              setOpen(false);
            }}
          >
            {t("View the board")}
          </button>
        </div>
      ) : form === "panel" ? (
        <button
          type="button"
          className="result-overlay__reopen"
          data-testid="result-reopen"
          onClick={() => {
            setToggled(true);
            setOpen(true);
          }}
        >
          {t("Result")}
        </button>
      ) : null}
      {shownForm === "chip" && theirHand !== null ? <TheirHandButton view={theirHand.view} cards={theirHand.cards} /> : null}
      {shownForm === "chip" && onOpenResult !== undefined && openResultTestId !== undefined ? (
        <button type="button" className="result-overlay__open" data-testid={openResultTestId} onClick={onOpenResult}>
          {t("Result")}
        </button>
      ) : null}
    </div>
  );
  return shownForm === "chip" && chipHost !== null ? (
    createPortal(overlay, chipHost)
  ) : (
    <>
      <div className="result-scrim" data-outcome={outcome} style={delay} aria-hidden="true" />
      {overlay}
    </>
  );
}
