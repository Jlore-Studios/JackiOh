// A finished co-op game, a step at a time (#965, §13.9, B41), read once (`openDuosReplay`). A failed read
// that can pass (`reason: "error"`) offers Try again (#1691); an expired or refused one none. Rule 7: only
// the server's views are drawn, in `DuosBoard`'s `replay` mode, with the 1v1 replay's controls
// (`replay/ReplayToolbar.tsx`), a round standing for a turn (§13.3). A step forward keeps the board's key,
// so animations and sounds run as live (R201's speed included); any other move remounts with nothing
// animating. The controls sit outside the board, so a remount never takes the scrubber from the pointer,
// and a held scrubber moves the board only on release (#2025). Download JSON (R1242000) waits for the steps.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactElement, type ReactNode } from "react";

import { useFxSettings } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import { usePhonePortrait } from "../game/phoneBar.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getDuosReplay, type ReceivedPing } from "../net/duos.ts";
import { REPLAY_PLAY_GAP_MS } from "../replay/config.ts";
import { downloadFile } from "../replay/download.ts";
import { ReplayLoadStatus } from "../replay/OpenedReplay.tsx";
import { replayTestid, useBoardBusy } from "../replay/ReplayPlayer.tsx";
import { ReplayToolbar, isTyping } from "../replay/ReplayToolbar.tsx";
import { ReplayFailure, replayFailureOf } from "../replay/source.ts";
import { askUntilWritten } from "../replay/sources.ts";
import { BackLink } from "../routes/nav.tsx";
import type { DuosActionBody } from "../wire/generated/DuosActionBody.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import { DuosChromeContext } from "./context.ts";
import { duosReplayJsonFile } from "./download.ts";
import { DuosBoard } from "./DuosBoard.tsx";
import { duosTestid } from "./testids.ts";
import "../replay/replay.css";

export type DuosReplaySteps = readonly [DuosView, ...DuosView[]];

/** A board to look at is offered nothing, hears no ping and sends nothing. */
const NOTHING: readonly DuosActionBody[] = [];
const NO_PINGS: readonly ReceivedPing[] = [];
function ignore(): void {}

type Shown = { at: number; board: number };

/**
 * Read once. The actor sends the last view before writing the end (`on_terminal`), so the server may
 * answer 409: asked again as 1v1's is (`askUntilWritten`, R768000). A refusal rejects with a
 * `ReplayFailure`, as 1v1's does.
 */
export async function openDuosReplay(
  matchId: string,
  wait?: (ms: number) => Promise<void>,
): Promise<DuosReplaySteps> {
  return askUntilWritten<DuosReplaySteps>(async () => {
    const [first, ...rest] = (await getDuosReplay(matchId)).steps;
    if (first === undefined) throw new ReplayFailure("error", "the co-op replay holds no step");
    return [first, ...rest];
  }, wait);
}

/** The first step after `at` in another round, or the last step when `at` is in the last round. */
export function nextRound(steps: DuosReplaySteps, at: number): number {
  for (let next = at + 1; next < steps.length; next += 1) {
    if (steps[next]?.round !== steps[at]?.round) return next;
  }
  return steps.length - 1;
}

/** The first step of the round before `at`'s (or of `at`'s own round, when `at` is past its first step). */
export function previousRound(steps: DuosReplaySteps, at: number): number {
  if (at <= 0) return 0;
  const round = steps[at - 1]?.round;
  let first = at - 1;
  while (first > 0 && steps[first - 1]?.round === round) first -= 1;
  return first;
}

/** The control inside the co-op player that has focus, by test id: a fresh board takes its element away. */
function focusedDuosControl(): string | null {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active.closest(`[data-testid="${duosTestid.replay}"]`) === null) return null;
  return active.dataset.testid ?? null;
}

export function DuosReplayPlayer({ steps, back, actions }: { steps: DuosReplaySteps; back: ReactNode; actions?: ReactNode }): ReactElement {
  useLocale();
  const phone = usePhonePortrait();
  const last = steps.length - 1;
  const [shown, setShown] = useState<Shown>({ at: 0, board: 0 });
  /** The scrubber's held target while it is held: the readout's preview only, never the board. */
  const [scrubPreview, setScrubPreview] = useState<number | null>(null);
  const [playing, setPlaying] = useState(false);
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  const refocus = useRef<string | null>(null);
  const [fx] = useFxSettings();
  const busy = useBoardBusy(root);
  const view = steps[shown.at] ?? steps[0];
  // R4606000: one music key per replay (its steps), so remounts keep the music and another replay moves
  // the rotation on.
  const musicKey: object = steps;

  const show = useCallback(
    (index: number): void => {
      setShown((prev) => {
        const at = Math.min(Math.max(index, 0), last);
        if (at === prev.at) return prev;
        return { at, board: at === prev.at + 1 ? prev.board : prev.board + 1 };
      });
    },
    [last],
  );

  function goTo(index: number): void {
    setPlaying(false);
    const target = Math.min(Math.max(index, 0), last);
    if (target !== shown.at + 1) refocus.current = focusedDuosControl();
    show(target);
  }

  function goRound(direction: 1 | -1): void {
    goTo(direction === 1 ? nextRound(steps, shown.at) : previousRound(steps, shown.at));
  }

  // Play: the next step comes a gap after the board settles, shortened by the table's speed (R201); any
  // move stops it, as does the last step.
  useEffect(() => {
    if (!playing || busy || shown.at >= last) return undefined;
    const timer = window.setTimeout(() => {
      show(shown.at + 1);
      if (shown.at + 1 >= last) setPlaying(false);
    }, scaleForSpeed(REPLAY_PLAY_GAP_MS, fx.speed));
    return () => {
      window.clearTimeout(timer);
    };
  }, [playing, busy, shown.at, last, fx.speed, show]);

  const keys = useRef<(event: KeyboardEvent) => void>(ignore);
  useLayoutEffect(() => {
    keys.current = (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented || isTyping(event.target)) return;
      event.preventDefault();
      const direction = event.key === "ArrowRight" ? 1 : -1;
      if (event.shiftKey) goRound(direction);
      else goTo(shown.at + direction);
    };
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent): void => {
      keys.current(event);
    };
    window.addEventListener("keydown", listener);
    return () => {
      window.removeEventListener("keydown", listener);
    };
  }, []);

  // A fresh board is new elements, so the control that was pressed has gone: focus its successor.
  const board = shown.board;
  useLayoutEffect(() => {
    const id = refocus.current;
    refocus.current = null;
    if (id !== null) root?.querySelector<HTMLElement>(`[data-testid="${id}"]`)?.focus({ preventScroll: true });
  }, [board, root]);

  const readoutAt = (step: number, round: number): string =>
    t("Step {step} of {steps} · Round {round}", {
      step: formatNumber(step),
      steps: formatNumber(steps.length),
      round: formatNumber(round),
    });
  // While the scrubber is held the label names its target step; every step is in memory (§13.3).
  const previewStep = scrubPreview === null ? shown.at : Math.min(Math.max(scrubPreview, 0), last);
  const previewRound = steps[previewStep]?.round ?? view.round;

  return (
    <div className="app-shell app-shell--wide" ref={setRoot} data-testid={duosTestid.replay} data-step={shown.at} data-board={shown.board}>
      {/* R9625000: the box the toolbar's phone rows are measured in (replay.css); no box elsewhere. */}
      <div className="replay-transport replay-transport--top">
        <ReplayToolbar
          at={shown.at}
          last={last}
          playing={playing}
          onPlaying={setPlaying}
          onGoTo={goTo}
          onTurn={goRound}
          onScrub={setScrubPreview}
          readout={readoutAt(previewStep + 1, previewRound)}
          // No round outnumbers the steps.
          {...(phone ? { widest: readoutAt(steps.length, steps.length) } : {})}
          actions={actions}
        />
      </div>
      <DuosChromeContext.Provider value={{ back }}>
        {/* Replay steps carry no economy: no seat is ever capped. */}
        <DuosBoard key={shown.board} view={view} legal={NOTHING} onAction={ignore} pings={NO_PINGS} onPing={ignore} jloreCapped={false} replay musicKey={musicKey} />
      </DuosChromeContext.Provider>
    </div>
  );
}

export function DuosReplayBack({ onLeave }: { onLeave: () => void }): ReactElement {
  return <BackLink onPress={onLeave} testId={replayTestid.back} showSettings={false} title={t("Replays")} />;
}

export default function DuosReplay({ matchId, onLeave }: { matchId: string; onLeave: () => void }): ReactElement {
  useLocale();
  const [steps, setSteps] = useState<DuosReplaySteps | null>(null);
  const [failure, setFailure] = useState<ReplayFailure | null>(null);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let canceled = false;
    openDuosReplay(matchId).then(
      (loaded) => {
        if (!canceled) setSteps(loaded);
      },
      (cause: unknown) => {
        if (!canceled) setFailure(replayFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
    // One load per mount and per Try again (#1691).
  }, [matchId, attempt]);

  const back = <DuosReplayBack onLeave={onLeave} />;
  if (steps !== null) {
    return (
      <DuosReplayPlayer
        steps={steps}
        back={back}
        actions={
          <button
            type="button"
            data-testid={duosTestid.replayDownload}
            onClick={() => {
              void duosReplayJsonFile(steps).then(downloadFile);
            }}
          >
            {t("Download JSON")}
          </button>
        }
      />
    );
  }
  return (
    <div className="app-shell">
      {back}
      <ReplayLoadStatus
        failure={failure}
        onRetry={() => {
          setFailure(null);
          setAttempt((before) => before + 1);
        }}
      />
    </div>
  );
}
