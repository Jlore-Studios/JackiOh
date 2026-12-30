// The toolbar both replays share (#2025). The 1v1 player mounts it afresh with each fresh board, so
// giving focus back after one is the replay's job. It decides nothing: each replay hands it the step, its
// moves (a co-op turn is a round, §13.9) and its readout, and clamps the moves itself. The scrubber moved
// without a pointer (its arrow keys, a `change` with no hold) moves the board at once. The arrow keys are the
// replays' own; the buttons name them in their tooltips and aria-keyshortcuts, and listen for none (R2126000).

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactElement, ReactNode } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { useShortcutHints } from "../shortcuts/Kbd.tsx";
import { ariaKeyshortcuts, SHORTCUTS, shortcutTitle } from "../shortcuts/shortcuts.ts";

export const replayTestid = {
  player: "replay-player",
  controls: "replay-controls",
  start: "replay-start",
  backTurn: "replay-back-turn",
  backStep: "replay-back-step",
  play: "replay-play",
  forwardStep: "replay-forward-step",
  forwardTurn: "replay-forward-turn",
  end: "replay-end",
  scrubber: "replay-scrubber",
  readout: "replay-readout",
  back: "replay-back",
  loading: "replay-loading",
  failure: "replay-failure",
  /** #1568: a failed page offers Try again beside the alert. */
  retry: "replay-retry",
} as const;

/** A key the arrow keys must leave to its own control: a text field, a select, the scrubber. */
export function isTyping(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")
  );
}

export type ReplayToolbarProps = {
  at: number;
  last: number;
  playing: boolean;
  /** Play or Pause pressed; a hold of the scrubber stops Play. */
  onPlaying: (playing: boolean) => void;
  onGoTo: (index: number) => void;
  onTurn: (direction: 1 | -1) => void;
  /** The held scrubber position while it is held, else null: a label preview only, never a move. */
  onScrub?: (index: number | null) => void;
  readout: ReactNode;
  /** The longest the readout can read: its width is held for it, so new digits never resize the scrubber (R9625000). */
  widest?: string;
  actions?: ReactNode;
};

const IGNORE = (): void => undefined;

export function ReplayToolbar({ at, last, playing, onPlaying, onGoTo, onTurn, onScrub, readout, widest, actions }: ReplayToolbarProps): ReactElement {
  useLocale();
  const hints = useShortcutHints();
  /** Where the scrubber is while it is held: the board moves when it is let go, not at every tick. */
  const [scrub, setScrub] = useState<number | null>(null);
  /** The readout's width as the hold began: a shorter preview must not widen the scrubber under the pointer. */
  const [heldWidth, setHeldWidth] = useState(0);
  const readoutRef = useRef<HTMLSpanElement>(null);

  // A board mounted afresh at every tick would take the scrubber from under the pointer.
  // The effect below only re-runs when a hold starts or ends, so it reads the callback through a ref.
  const onScrubRef = useRef(onScrub);
  useLayoutEffect(() => {
    onScrubRef.current = onScrub;
  });
  const dropScrub = useRef<() => void>(IGNORE);
  useLayoutEffect(() => {
    dropScrub.current = () => {
      if (scrub === null) return;
      setScrub(null);
      onScrub?.(null);
      onGoTo(scrub);
    };
  });
  const scrubbing = scrub !== null;
  useEffect(() => {
    if (!scrubbing) return;
    const drop = (): void => {
      dropScrub.current();
    };
    const cancel = (): void => {
      setScrub(null);
      onScrubRef.current?.(null);
    };
    window.addEventListener("pointerup", drop);
    window.addEventListener("pointercancel", cancel);
    return () => {
      window.removeEventListener("pointerup", drop);
      window.removeEventListener("pointercancel", cancel);
      // A toolbar unmounted mid-hold hears no release, so its hold ends here.
      onScrubRef.current?.(null);
    };
  }, [scrubbing]);

  const atStart = at <= 0;
  const atEnd = at >= last;
  return (
    <div
      className="replay-controls"
      role="toolbar"
      aria-label={t("Replay controls")}
      data-testid={replayTestid.controls}
      data-actions={actions === undefined ? undefined : "true"}
    >
      {/* R9625000: a box of its own only on an upright phone (replay.css), where the buttons share one row. */}
      <div className="replay-buttons">
        <button
          type="button"
          className="replay-edge"
          data-testid={replayTestid.start}
          aria-label={t("To the start")}
          title={t("To the start")}
          disabled={atStart}
          onClick={() => onGoTo(0)}
        >
          <Icon name="skipBack" />
        </button>
        <button
          type="button"
          data-testid={replayTestid.backTurn}
          aria-label={t("Back a turn")}
          title={shortcutTitle(t("Back a turn"), SHORTCUTS.replayBackTurn, hints)}
          aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.replayBackTurn)}
          disabled={atStart}
          onClick={() => onTurn(-1)}
        >
          <Icon name="turnBack" />
        </button>
        <button
          type="button"
          data-testid={replayTestid.backStep}
          aria-label={t("Back a step")}
          title={shortcutTitle(t("Back a step"), SHORTCUTS.replayBackStep, hints)}
          aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.replayBackStep)}
          disabled={atStart}
          onClick={() => onGoTo(at - 1)}
        >
          <Icon name="stepBack" />
        </button>
        <button
          type="button"
          className="replay-play"
          data-testid={replayTestid.play}
          aria-label={playing ? t("Pause") : t("Play")}
          title={playing ? t("Pause") : t("Play")}
          aria-pressed={playing}
          disabled={atEnd}
          onClick={() => onPlaying(!playing)}
        >
          <Icon name={playing ? "pause" : "play"} />
        </button>
        <button
          type="button"
          data-testid={replayTestid.forwardStep}
          aria-label={t("Forward a step")}
          title={shortcutTitle(t("Forward a step"), SHORTCUTS.replayForwardStep, hints)}
          aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.replayForwardStep)}
          disabled={atEnd}
          onClick={() => onGoTo(at + 1)}
        >
          <Icon name="stepForward" />
        </button>
        <button
          type="button"
          data-testid={replayTestid.forwardTurn}
          aria-label={t("Forward a turn")}
          title={shortcutTitle(t("Forward a turn"), SHORTCUTS.replayForwardTurn, hints)}
          aria-keyshortcuts={ariaKeyshortcuts(SHORTCUTS.replayForwardTurn)}
          disabled={atEnd}
          onClick={() => onTurn(1)}
        >
          <Icon name="turnForward" />
        </button>
        <button
          type="button"
          className="replay-edge"
          data-testid={replayTestid.end}
          aria-label={t("To the end")}
          title={t("To the end")}
          disabled={atEnd}
          onClick={() => onGoTo(last)}
        >
          <Icon name="skipForward" />
        </button>
      </div>
      <input
        type="range"
        data-testid={replayTestid.scrubber}
        aria-label={t("Step")}
        min={0}
        max={last}
        step={1}
        value={scrub ?? at}
        onPointerDown={() => {
          onPlaying(false);
          setHeldWidth(readoutRef.current?.offsetWidth ?? 0);
          setScrub(at);
          onScrub?.(at);
        }}
        onChange={(event) => {
          const value = Number(event.currentTarget.value);
          if (scrub === null) onGoTo(value);
          else {
            setScrub(value);
            onScrub?.(value);
          }
        }}
      />
      <span className="replay-readout-box">
        {widest === undefined ? null : (
          <span className="replay-readout replay-readout--widest" aria-hidden="true">
            {widest}
          </span>
        )}
        <span
          className="replay-readout"
          ref={readoutRef}
          style={scrub === null ? undefined : { minWidth: heldWidth }}
          data-testid={replayTestid.readout}
        >
          {readout}
        </span>
      </span>
      {actions === undefined ? null : <div className="replay-actions">{actions}</div>}
    </div>
  );
}
