// The replay player (#511, SPEC §9.3, §10.8, R768): a finished game, a step at a time. It reads a
// `ReplaySource` and nothing else (CLAUDE.md rule 7) and draws each step with `Game` as a board to look
// at (`replayPrompt`, R2211000: the seat's own open prompt read-only and folded). A step forward keeps
// `Game`'s key, so its animations, effects and sound run as live play's do (R201's speed included); any
// other move gives a fresh key, and the log, which reads a window that does not overlap the last as a
// gap, starts over. The last step shows both hands (R434). R768000: a result screen opens it at step 0
// or the last. #1568: Try again only for `error`, since a refusal or an expiry cannot change; failed
// pages are not cached (`steps.ts`). R1834004: an online match's board wears both seats' frozen loadouts.
// R3976000: each hero wears its seat's portrait as the source holds it (the default where it holds none),
// opening no emote menu, and a GIF made from the replay draws the same pair.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactElement, ReactNode } from "react";

import type { ReplayStep } from "@jackioh/engine";
import type { ActionBody } from "@jackioh/shared";

import { useFxSettings } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import Game from "../game/Game.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { REPLAY_PLAY_GAP_MS } from "./config.ts";
import { ReplayToolbar, isTyping, replayTestid } from "./ReplayToolbar.tsx";
import { ReplayFailure, replayFailureOf, replayFailureText } from "./source.ts";
import type { ReplaySource } from "./source.ts";
import { ShareGif, useGifExport } from "./ShareGif.tsx";
import { createStepCache } from "./steps.ts";
import "./replay.css";

// The toolbar owns the ids; the routes, their tests and e2e read them from here.
export { replayTestid };

export type ReplayPlayerProps = {
  /** One replay. A different replay is a different player: the route keys this by what it opens. */
  source: ReplaySource;
  /** Back: the route's own way out. */
  onLeave: () => void;
  start?: "first" | "last";
  /** R768000: once the opening step is on the board, open "Share as GIF" and make its turn's GIF. */
  shareOnOpen?: boolean;
  /** #936 B59: more controls under the toolbar: an online match's "Share with a friend". */
  actions?: ReactNode;
  /** #3698: the other side's name on the board and in the modifier list, already translated: the list's opponent, the AI. Absent, "Opponent". */
  opponentLabel?: string;
};

/** The step on the board, and which mount of the board shows it (`Game`'s key). */
type Shown = { step: ReplayStep; board: number };

/** A board to look at is offered nothing, and sends nothing. */
const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

/** What marks the board as still playing something: an animation's entry, or a voice line (R203). */
const BUSY = "[data-animating], [data-speaking]";

/**
 * Whether the board under `root` is animating or speaking, read off its own marks as practice's pacing
 * does (`useBoardBusy` in `practice/aiTable.ts`), so Play never starts a step over the last one's.
 */
export function useBoardBusy(root: HTMLElement | null): boolean {
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (root === null || typeof MutationObserver !== "function") return;
    const report = (): void => {
      setBusy(root.querySelector(BUSY) !== null);
    };
    const observer = new MutationObserver(report);
    observer.observe(root, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: ["data-animating", "data-speaking"],
    });
    report();
    return () => {
      observer.disconnect();
    };
  }, [root]);
  return busy;
}

/** The control inside the player that has focus, by test id: a fresh board takes its element away. */
function focusedControl(): string | null {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active.closest(`[data-testid="${replayTestid.player}"]`) === null) return null;
  return active.dataset.testid ?? null;
}

export default function ReplayPlayer({
  source,
  onLeave,
  start = "first",
  shareOnOpen = false,
  actions,
  opponentLabel,
}: ReplayPlayerProps): ReactElement {
  useLocale();
  const cache = useMemo(() => createStepCache(source), [source]);
  // R4606000: one music key per replay, so remounting steps keep the match's music; a different
  // replay is a different key, so it moves the rotation on. The replay's step cache is that key.
  const musicKey: object = cache;
  const total = cache.total;
  const last = Math.max(0, total - 1);
  const [at, setAt] = useState<Shown | null>(null);
  const [failure, setFailure] = useState<ReplayFailure | null>(null);
  const [playing, setPlaying] = useState(false);
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  /** The newest move asked for: an answer from an older one (a slow page) is dropped. */
  const wanted = useRef(0);
  /** The step on the board as the newest move left it, which a held-back answer has not reached yet. */
  const shownAt = useRef<number | null>(null);
  /** The control that had focus when the board was mounted afresh, to give it back to the new one. */
  const refocus = useRef<string | null>(null);
  /** The move that failed, for Try again to make once more (#1568). */
  const retryMove = useRef<() => void>(IGNORE);
  const [fx] = useFxSettings();
  const busy = useBoardBusy(root);
  const current = at?.step.step ?? 0;
  const portraits = source.portraits?.() ?? null;
  const gif = useGifExport(cache, current, portraits);

  const show = useCallback(
    (index: number): void => {
      wanted.current += 1;
      const ticket = wanted.current;
      const apply = (step: ReplayStep): void => {
        if (wanted.current !== ticket) return;
        const forward = shownAt.current !== null && step.step === shownAt.current + 1;
        shownAt.current = step.step;
        if (!forward) refocus.current = focusedControl();
        setAt((prev) => ({ step, board: forward && prev !== null ? prev.board : (prev?.board ?? 0) + 1 }));
        if (step.step >= last) setPlaying(false);
        cache.prefetch(step.step);
      };
      const held = cache.get(index);
      if (held !== undefined) {
        apply(held);
        return;
      }
      cache.load(index).then(apply, (cause: unknown) => {
        if (wanted.current !== ticket) return;
        setPlaying(false);
        retryMove.current = () => {
          show(index);
        };
        setFailure(replayFailureOf(cause));
      });
    },
    [cache, last],
  );

  function goTo(index: number): void {
    setPlaying(false);
    const target = Math.min(Math.max(index, 0), last);
    if (target !== current) show(target);
  }

  /** A turn move: the step is found first, which may fetch pages to see where the turn changes. */
  function goTurn(direction: 1 | -1): void {
    setPlaying(false);
    wanted.current += 1;
    const ticket = wanted.current;
    (direction === 1 ? cache.nextTurn(current) : cache.previousTurn(current)).then(
      (target) => {
        if (wanted.current === ticket && target !== current) show(target);
      },
      (cause: unknown) => {
        if (wanted.current !== ticket) return;
        retryMove.current = () => {
          goTurn(direction);
        };
        setFailure(replayFailureOf(cause));
      },
    );
  }

  function retry(): void {
    setFailure(null);
    retryMove.current();
  }

  /**
   * #6598: Pause drops a step Play already asked for and has not shown yet. Bumping `wanted` makes
   * the late answer, or its failure, read as out of date, so the board stays where it is. Playing
   * asks for a new step, so it must not bump.
   */
  function handlePlaying(next: boolean): void {
    setPlaying(next);
    if (!next) wanted.current += 1;
  }

  const keys = useRef<(event: KeyboardEvent) => void>(IGNORE);
  keys.current = (event) => {
    // #6598: while no step is on the board the keys do nothing, leaving the event to the browser.
    if (at === null) return;
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented || isTyping(event.target)) return;
    event.preventDefault();
    const direction = event.key === "ArrowRight" ? 1 : -1;
    if (event.shiftKey) goTurn(direction);
    else goTo(current + direction);
  };
  useEffect(() => {
    const listener = (event: KeyboardEvent): void => {
      keys.current(event);
    };
    window.addEventListener("keydown", listener);
    return () => {
      window.removeEventListener("keydown", listener);
    };
  }, []);

  const opening = start === "last" ? last : 0;
  useEffect(() => {
    show(opening);
  }, [show, opening]);

  // "Share the last turn": once, when the opening step is the one on the board, the GIF of its turn.
  const shared = useRef(false);
  const onOpening = at !== null && at.step.step === opening;
  useEffect(() => {
    if (!shareOnOpen || shared.current || !onOpening) return;
    shared.current = true;
    if (!gif.open) gif.toggle();
    gif.make();
  }, [shareOnOpen, onOpening, gif]);

  // A fresh board is new elements, so the control that was pressed has gone: focus its successor.
  const board = at?.board ?? 0;
  useLayoutEffect(() => {
    const id = refocus.current;
    refocus.current = null;
    if (id !== null) root?.querySelector<HTMLElement>(`[data-testid="${id}"]`)?.focus({ preventScroll: true });
  }, [board, root]);

  // Play: the next step comes a gap after the board has settled, the gap shortened by the table's
  // speed (R201), and any move or a failure stops it.
  useEffect(() => {
    if (!playing || busy || at === null || current >= last) return;
    const timer = window.setTimeout(() => {
      show(current + 1);
    }, scaleForSpeed(REPLAY_PLAY_GAP_MS, fx.speed));
    return () => {
      window.clearTimeout(timer);
    };
  }, [playing, busy, at, current, last, fx.speed, show]);

  const back = <BackLink onPress={onLeave} testId={replayTestid.back} showSettings={false} title={t("Replays")} />;

  if (failure !== null) {
    return (
      <div className="app-shell">
        {back}
        <p className="notice" role="alert" data-testid={replayTestid.failure}>
          {replayFailureText(failure)}
        </p>
        {failure.reason === "error" ? (
          <div className="row">
            <button type="button" className="button-primary" data-testid={replayTestid.retry} onClick={retry}>
              {t("Try again")}
            </button>
          </div>
        ) : null}
      </div>
    );
  }
  if (at === null) {
    return (
      <div className="app-shell">
        {back}
        <Skeleton variant="panel" label={t("Loading the replay…")} testId={replayTestid.loading} />
      </div>
    );
  }

  return (
    <div
      className="app-shell app-shell--wide replay-player"
      ref={setRoot}
      data-testid={replayTestid.player}
      data-step={current}
      data-board={at.board}
    >
      <Game
        key={at.board}
        view={at.step.view}
        legal={NOTHING_LEGAL}
        onAction={IGNORE}
        replay
        replayPrompt
        musicKey={musicKey}
        enemyLabel={opponentLabel}
        resultForm="chip"
        loadouts={source.loadouts?.() ?? null}
        portraits={portraits}
        phoneRailTop
        boardRail={
          <>
            {back}
            {/* R169: the live modifiers of the step on the board, in full, one tap away. */}
            <ModifierList view={at.step.view} opponentLabel={opponentLabel ?? t("Opponent")} />
            <ReplayToolbar
              at={current}
              last={last}
              playing={playing}
              onPlaying={handlePlaying}
              onGoTo={goTo}
              onTurn={goTurn}
              readout={t("Step {step} of {steps} · Turn {turn}", {
                step: formatNumber(current + 1),
                steps: formatNumber(total),
                turn: formatNumber(at.step.turn),
              })}
            />
            <ShareGif gif={gif} />
            {actions}
          </>
        }
      />
    </div>
  );
}
