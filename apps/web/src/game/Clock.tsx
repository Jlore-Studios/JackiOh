// The match clock (BUILD M7-T1). It decides nothing: R79 fixes the behavior and the server's match
// actor runs it, so a paused turn clock is a `turnDeadline` of `null` in the frame the server pushed,
// not an inference drawn here (CLAUDE.md rule 7). Every length comes from the server's config, the turn
// clock's from the view's turn number (R10197000). Time is
// monotonic: each frame is anchored to `performance.now()` on arrival and every repaint adds the delta
// to the server's `now`, as `protocol.rs`'s `clock` message says, never `Date.now()`.
// The last 30 seconds of a running turn clock (R439): the running side's line turns urgent and the
// viewer's own turn adds an ember fuse; reduced motion keeps the static readout, no fuse.
// The readout repaints once a second, and five times a second while the fuse, a prompt or an
// unanswered mulligan line shows or a running turn clock has 35 seconds or fewer left
// (`tickMsFor`); an answered mulligan still renders its shared countdown (R268) at the slow pace.

import { useEffect, useState, type CSSProperties, type ReactElement } from "react";

import { useTurnClockAlarm } from "../audio/index.ts";
import { useRopeBuzz } from "../haptics/ropeBuzz.ts";

import {
  DISCONNECT_GRACE_MS,
  MATCH_CEILING_MS,
  MULLIGAN_CLOCK_MS,
  PROMPT_CLOCK_MS,
  TURN_CLOCK_ROUNDS_PER_STEP,
  TURN_CLOCK_STEP_SECONDS,
} from "@jackioh/server-config";
import { prefersReducedMotion } from "./animations.ts";
import {
  finalFraction,
  fuseGeometry,
  readUrgency,
  secondsLeft,
  tickMsFor,
  urgencyAccessibleName,
  urgencyLabel,
  type TurnClockUrgency,
  type TurnClockUrgencyLevel,
} from "./clockUrgency.ts";
import { MS_PER_SECOND, PLAYER_TURNS_PER_ROUND } from "./clockConstants.ts";
import { useSetting } from "../settings/index.ts";
import { t, useLocale } from "../i18n/i18n.ts";
import { minuteSecondText, reconnectGraceWord } from "./countWords.ts";
import "./clock.css";

export type Seat = "p1" | "p2";

/** Viewer-relative, as everywhere else in the client (`game/contract.ts`). */
export type ClockSide = "you" | "opponent";

/** `crates/server/src/db/store.rs` `MatchClocks`, restated structurally. */
export type MatchClocksView = {
  /** Epoch ms the active player's turn clock expires, or null while it is paused. */
  turnDeadline: number | null;
  /** Epoch ms the open prompt's own clock expires (R79), or null. */
  promptDeadline: number | null;
  graceDeadline: { p1: number | null; p2: number | null };
  /** Epoch ms the hard ceiling is reached (R79). */
  ceilingAt: number;
};

/** The `clock` WebSocket frame (`crates/server/src/actor/protocol.rs` `ClockMessage`). */
export type ClockFrame = { now: number; clocks: MatchClocksView };

export type ClockProps = {
  /** `PlayerView.clockMs` for the viewer's own side, or null when no clock is running. */
  youMs: number | null;
  /** `PlayerView.clockMs` for the opponent. */
  opponentMs: number | null;
  /** `PlayerView.turn`: which step of the turn clock this turn runs on (R10197000). */
  turn: number;
  /** Per-player disconnect grace remaining (§9.5), or null when nobody is away. */
  graceMs?: { you: number | null; opponent: number | null };
  /** The last `clock` frame, whose deadlines tick between pushes; without one, `youMs`/`opponentMs`. */
  frame?: ClockFrame | null;
  /** The viewer's seat, to map the frame's `p1`/`p2` grace onto `you`/`opponent`. */
  viewer?: Seat;
  /** R79: the seat the turn clock belongs to. */
  activePlayer?: Seat | null;
  /** R79: the seat holding the open prompt, when one is open. */
  promptHolder?: Seat | null;
  /** R265, R268: both mulligans are open; the frame's `promptDeadline` is then the one mulligan deadline. */
  mulligan?: boolean;
  /** R268: the viewer already submitted their mulligan answer; the shared countdown still renders but no longer beats. Absent means unanswered. */
  mulliganAnswered?: boolean;
  /** Monotonic source; `performance.now` in a browser, injected in tests. */
  monotonic?: () => number;
};

export type ClockKind = "turn" | "prompt" | "mulligan" | "idle";

export type ClockLine = {
  /** null when the frame arms a clock nobody has been named the holder of. */
  side: ClockSide | null;
  kind: ClockKind;
  remainingMs: number | null;
  /** The clock's full length, for a bar: R79's own duration for this kind. */
  totalMs: number;
  /** R79: the turn clock is stopped while the non-active player answers a prompt. */
  paused: boolean;
};

export type ClockReadout = {
  you: ClockLine;
  opponent: ClockLine;
  /** The active player's turn clock, when the frame or the props name one. */
  turn: ClockLine | null;
  /** The open prompt's own clock (R79), when the frame arms one. */
  prompt: ClockLine | null;
  grace: { you: number | null; opponent: number | null };
  /** Remaining wall clock before `ceilingReached` (R79), or null without a frame. */
  ceilingMs: number | null;
};

function sideOf(seat: Seat, viewer: Seat): ClockSide {
  return seat === viewer ? "you" : "opponent";
}

function seatOf(side: ClockSide, viewer: Seat): Seat {
  const other: Seat = viewer === "p1" ? "p2" : "p1";
  return side === "you" ? viewer : other;
}

/**
 * R10197000: the turn clock's full length on player-turn `turn`, as `host::clock::turn_clock_ms` picks it:
 * each step covers `TURN_CLOCK_ROUNDS_PER_STEP` rounds and the last one holds.
 */
function turnClockMs(turn: number): number {
  const perStep = TURN_CLOCK_ROUNDS_PER_STEP * PLAYER_TURNS_PER_ROUND;
  const step = Math.min(Math.floor(Math.max(0, turn - 1) / perStep), TURN_CLOCK_STEP_SECONDS.length - 1);
  return (TURN_CLOCK_STEP_SECONDS[step] ?? 0) * MS_PER_SECOND;
}

/** The whole readout, pure, so R79's pause is testable without a timer: `elapsedMs` is all that moves. */
export function readClock(props: ClockProps, elapsedMs: number): ClockReadout {
  const viewer: Seat = props.viewer ?? "p1";
  const frame = props.frame ?? null;
  const clocks = frame?.clocks ?? null;
  const serverNow = frame === null ? null : frame.now + elapsedMs;
  const mulligan = props.mulligan === true;
  const turnTotalMs = turnClockMs(props.turn);
  const mulliganMs =
    mulligan && clocks !== null && serverNow !== null && clocks.promptDeadline !== null
      ? clocks.promptDeadline - serverNow
      : null;

  const lineFor = (side: ClockSide): ClockLine => {
    const seat = seatOf(side, viewer);
    const fallback = side === "you" ? props.youMs : props.opponentMs;
    const isActive = props.activePlayer === seat;
    const holdsPrompt = props.promptHolder === seat;

    // R268: one clock for both seats, answered or not.
    if (mulligan) {
      return { side, kind: "mulligan", remainingMs: mulliganMs ?? fallback, totalMs: MULLIGAN_CLOCK_MS, paused: false };
    }

    if (clocks !== null && serverNow !== null) {
      if (holdsPrompt && clocks.promptDeadline !== null) {
        return {
          side,
          kind: "prompt",
          remainingMs: clocks.promptDeadline - serverNow,
          totalMs: PROMPT_CLOCK_MS,
          paused: false,
        };
      }
      if (isActive) {
        if (clocks.turnDeadline !== null) {
          return {
            side,
            kind: "turn",
            remainingMs: clocks.turnDeadline - serverNow,
            totalMs: turnTotalMs,
            paused: false,
          };
        }
        // R79, as the server reports it: the turn clock has no deadline right now. What is left on
        // it is whatever the last view carried, and it is not counting down.
        return { side, kind: "turn", remainingMs: fallback, totalMs: turnTotalMs, paused: true };
      }
    }

    const kind: ClockKind = isActive ? "turn" : holdsPrompt ? "prompt" : "idle";
    return {
      side,
      kind,
      remainingMs: fallback,
      totalMs: kind === "prompt" ? PROMPT_CLOCK_MS : turnTotalMs,
      paused: false,
    };
  };

  const you = lineFor("you");
  const opponent = lineFor("opponent");

  const active = props.activePlayer ?? null;
  // §2.1: setup is nobody's turn, so the mulligan window shows no turn clock (R268).
  const turn: ClockLine | null = mulligan
    ? null
    : active === null
      ? clocks === null || clocks.turnDeadline === null || serverNow === null
        ? null
        : {
            side: null,
            kind: "turn",
            remainingMs: clocks.turnDeadline - serverNow,
            totalMs: turnTotalMs,
            paused: false,
          }
      : sideOf(active, viewer) === "you"
        ? you
        : opponent;

  let prompt: ClockLine | null = null;
  if (mulligan) {
    prompt =
      mulliganMs === null
        ? null
        : { side: null, kind: "mulligan", remainingMs: mulliganMs, totalMs: MULLIGAN_CLOCK_MS, paused: false };
  } else if (clocks !== null && serverNow !== null && clocks.promptDeadline !== null) {
    const holder = props.promptHolder ?? null;
    prompt =
      holder === null
        ? {
            side: null,
            kind: "prompt",
            remainingMs: clocks.promptDeadline - serverNow,
            totalMs: PROMPT_CLOCK_MS,
            paused: false,
          }
        : sideOf(holder, viewer) === "you"
          ? you
          : opponent;
  }

  const graceFrom = (side: ClockSide): number | null => {
    if (clocks !== null && serverNow !== null) {
      const deadline = clocks.graceDeadline[seatOf(side, viewer)];
      if (deadline !== null) return deadline - serverNow;
      return null;
    }
    const held = props.graceMs;
    if (held === undefined) return null;
    return side === "you" ? held.you : held.opponent;
  };

  return {
    you,
    opponent,
    turn,
    prompt,
    grace: { you: graceFrom("you"), opponent: graceFrom("opponent") },
    ceilingMs:
      clocks === null || serverNow === null || clocks.ceilingAt === 0
        ? null
        : clocks.ceilingAt - serverNow,
  };
}

/** Whole seconds remaining, never negative. `null` reads as an em dash, not as zero. */
export function formatClock(remainingMs: number | null): string {
  if (remainingMs === null) return "—";
  return minuteSecondText(Math.max(0, Math.ceil(remainingMs / 1000)));
}

function attributes(line: ClockLine): Record<string, string> {
  return {
    "data-kind": line.kind,
    "data-paused": line.paused ? "true" : "false",
    "data-remaining-ms": line.remainingMs === null ? "" : String(Math.max(0, Math.round(line.remainingMs))),
    "data-total-ms": String(line.totalMs),
  };
}

const SIDE_LABEL: Readonly<Record<ClockSide, string>> = { you: "You", opponent: "Opponent" };

/** §9.5: whose disconnect grace a grace line counts down. English; `t()` is called at render. */
const GRACE_LABEL: Readonly<Record<ClockSide, string>> = {
  you: "You're reconnecting",
  opponent: "Opponent reconnecting",
};

function graceAccessibleName(side: ClockSide, seconds: number): string {
  return reconnectGraceWord(side, seconds);
}

/** The gauge round the hourglass (R439): a ring that empties with the final stretch. Decoration. */
function UrgencyGauge({ fraction }: { fraction: number }): ReactElement {
  return (
    <svg className="clock-gauge" viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <circle className="clock-gauge-track" cx="12" cy="12" r="10" pathLength={1} />
      <circle
        className="clock-gauge-fill"
        cx="12"
        cy="12"
        r="10"
        pathLength={1}
        strokeDasharray={`${String(fraction)} 1`}
        transform="rotate(-90 12 12)"
      />
      <path className="clock-gauge-glass" d="M8 6.5h8M8 17.5h8M9 6.5c0 3 6 3.5 6 5.5s-6 2.5-6 5.5M15 6.5c0 3-6 3.5-6 5.5s6 2.5 6 5.5" />
    </svg>
  );
}

/** One side's line; in the turn clock's final stretch (R439), its digits keyed on the second to pop in. */
function SideLine({
  side,
  line,
  urgency,
}: {
  side: ClockSide;
  line: ClockLine;
  urgency: TurnClockUrgency;
}): ReactElement {
  const urgent = urgency.side === side && urgency.level !== "none" ? urgency.level : "none";
  const text = formatClock(line.remainingMs);
  if (urgent === "none" || line.remainingMs === null) {
    return (
      <span className="clock-line clock-side" data-testid={`clock-${side}`} data-urgency="none" {...attributes(line)}>
        <span className="clock-side-label">{t(SIDE_LABEL[side])}</span>
        <span className="clock-digits">{text}</span>
      </span>
    );
  }
  const seconds = secondsLeft(line.remainingMs);
  return (
    <span
      className="clock-line clock-side"
      data-testid={`clock-${side}`}
      data-urgency={urgent}
      role="timer"
      aria-label={urgencyAccessibleName(side, seconds)}
      {...attributes(line)}
    >
      <UrgencyGauge fraction={finalFraction(line.remainingMs)} />
      <span className="clock-side-label">{t(urgencyLabel(side))}</span>
      <span key={seconds} className="clock-digits">
        {text}
      </span>
    </span>
  );
}

/** §9.5: one seat's disconnect grace while its socket is away, as a timer with a name. */
function GraceLine({ side, remainingMs }: { side: ClockSide; remainingMs: number }): ReactElement {
  return (
    <span
      className="clock-line clock-grace"
      data-testid={`grace-${side}`}
      data-remaining-ms={String(Math.max(0, Math.round(remainingMs)))}
      data-total-ms={String(DISCONNECT_GRACE_MS)}
      role="timer"
      aria-label={graceAccessibleName(side, secondsLeft(remainingMs))}
    >
      <span className="clock-grace-label">{t(GRACE_LABEL[side])}</span>
      <span className="clock-digits">{formatClock(remainingMs)}</span>
    </span>
  );
}

/** R439: the ember fuse, on the viewer's own turn clock only and never under reduced motion. */
function TurnFuse({ remainingMs, level }: { remainingMs: number; level: TurnClockUrgencyLevel }): ReactElement {
  // #7552: the spark rides the standalone `translate` (compositor-only), never `left`/`top`: the fuse
  // box is the viewport (`.clock-fuse` is `position: fixed; inset: 0`), so `fuseGeometry`'s 0–100
  // numbers convert to viewport units, while `translate` percentages would resolve against the spark itself.
  const { edges, spark } = fuseGeometry(finalFraction(remainingMs));
  const edge = (name: string, lit: number): ReactElement => (
    <span className={`clock-fuse-edge clock-fuse-edge--${name}`} style={{ "--lit": lit } as CSSProperties} />
  );
  return (
    <div className="clock-fuse" data-testid="turn-clock-fuse" data-urgency={level} aria-hidden="true">
      {edge("top", edges[0])}
      {edge("right", edges[1])}
      {edge("bottom", edges[2])}
      {edge("left", edges[3])}
      <span
        className="clock-fuse-spark"
        style={{ left: 0, top: 0, translate: `${String(spark.x)}vw ${String(spark.y)}vh` }}
      />
    </div>
  );
}

/**
 * R8492000: whether this tab still holds its seat on the socket's state: `open`, or on its way (`connecting`,
 * `reconnecting`: the game's clock really is running). `elsewhere`, `refused` and `closed` do not, and what a
 * state added later does not name reads as not held, so it stays quiet.
 */
export function holdsSeat(connection: string): boolean {
  return connection === "open" || connection === "connecting" || connection === "reconnecting";
}

/**
 * R8492000: the latest `clock` frame while the seat is held, else null. A frame the seat was lost on is not
 * read again after it comes back (Play here): it is the old deadline, so only a frame that lands after is.
 */
export function useSeatFrame<F>(frame: F | null, held: boolean): F | null {
  const [lostOn, setLostOn] = useState<F | null>(null);
  if (!held && lostOn !== frame) setLostOn(frame);
  return !held || frame === lostOn ? null : frame;
}

/**
 * The latest `clock` frame, or null while it belongs to an earlier turn than the view beside it: the
 * server pushes views then clocks, so the old turn's frame would count down on the new turn's view
 * (and sound R439's alarm).
 */
export function useFrameFor<F>(frame: F | null, turnKey: string | null): F | null {
  const [paired, setPaired] = useState<{ frame: F; turnKey: string | null } | null>(null);
  let current = paired;
  if (frame === null) current = null;
  else if (paired === null || paired.frame !== frame) current = { frame, turnKey };
  if (current !== paired) setPaired(current);
  return current !== null && current.turnKey === turnKey ? frame : null;
}

/** The turn a view is on, for `useFrameFor`: whose it is and its number; null once the game is over. */
export function turnKeyOf(view: { active: Seat; turn: number; result: unknown } | null): string | null {
  if (view === null || view.result !== null) return null;
  return `${view.active}:${String(view.turn)}`;
}

/** R439: the media query or the settings panel's "Reduce motion": nothing of the urgency moves. */
export function useReducedMotion(): boolean {
  const panel = useSetting("reduceMotion");
  return panel || prefersReducedMotion();
}

export default function Clock(props: ClockProps) {
  useLocale();
  const monotonic = props.monotonic ?? defaultMonotonic;
  const frame = props.frame ?? null;
  const reduced = useReducedMotion();

  // Anchored during render so the first paint is right: a new frame's render stores its anchor and
  // renders again at once, before anything is drawn.
  const [kept, setAnchor] = useState<{ frame: ClockFrame; at: number } | null>(null);
  let anchor = kept;
  if (frame === null) anchor = null;
  else if (kept === null || kept.frame !== frame) anchor = { frame, at: monotonic() };
  if (anchor !== kept) setAnchor(anchor);

  const [, setTick] = useState(0);

  const elapsed = anchor === null ? 0 : Math.max(0, monotonic() - anchor.at);
  const readout = readClock(props, elapsed);
  const urgency = readUrgency(readout);
  const turnRemaining = readout.turn?.remainingMs ?? null;
  // The page repaints at most once a second while hidden (R506), so every hook schedules on the
  // hidden-tab lookahead then; under jsdom `document` is undefined and the page reads as visible.
  const hidden = typeof document === "undefined" ? false : document.visibilityState === "hidden";
  // R439, R506: the viewer's own running turn clock beats in its last 30 seconds (audio/clockAlarm.ts).
  // The kind gate keeps an own-turn prompt's countdown on the prompt hook below, never on both.
  // #6125: the same own running turn clock buzzes once as it enters its last 10 seconds (haptics/ropeBuzz.ts).
  const ownTurnRunning = readout.turn !== null && readout.turn.side === "you" && readout.turn.kind === "turn" && !readout.turn.paused;
  useTurnClockAlarm(turnRemaining, ownTurnRunning, hidden);
  useRopeBuzz(turnRemaining, ownTurnRunning);
  const promptRemaining = readout.prompt?.remainingMs ?? null;
  // R4562000: the viewer's own open prompt counts down with the same beats. `side === "you"`
  // is false for the opponent's prompt and for a holderless non-mulligan prompt, so those stay
  // silent; a null prompt (answered, expired, left) resets the schedule.
  useTurnClockAlarm(promptRemaining, readout.prompt !== null && readout.prompt.side === "you" && readout.prompt.kind === "prompt", hidden);
  // R268: the shared mulligan countdown beats like the viewer's own (each client hears its own copy)
  // while the viewer still owes an answer; once answered there is nothing left to miss, so it stays
  // silent while the countdown still renders.
  const mulliganRemaining = readout.prompt !== null && readout.prompt.kind === "mulligan" ? readout.prompt.remainingMs : null;
  useTurnClockAlarm(mulliganRemaining, mulliganRemaining !== null && props.mulliganAnswered !== true, hidden);
  const fuseMs = !reduced && urgency.side === "you" && urgency.level !== "none" ? turnRemaining : null;
  // The pace follows what this render shows (`tickMsFor`), so the interval restarts when it changes.
  // It keeps running while the tab is hidden: the alarms above plan ahead from each render (R506).
  const tickMs = tickMsFor(readout, fuseMs, props.mulliganAnswered === true);
  useEffect(() => {
    if (frame === null) return;
    const id = setInterval(() => {
      setTick((tick) => tick + 1);
    }, tickMs);
    return () => {
      clearInterval(id);
    };
  }, [frame, tickMs]);

  return (
    <div
      className="clock"
      data-clock-urgency={urgency.level}
      data-clock-side={urgency.side ?? ""}
      data-motion={reduced ? "reduced" : "full"}
    >
      <SideLine side="you" line={readout.you} urgency={urgency} />
      <SideLine side="opponent" line={readout.opponent} urgency={urgency} />

      {/* The turn and prompt lines repeat a side's line (the active player's, the prompt holder's)
          and the ceiling is hours off, so clock.css keeps these three for tools and tests only. */}
      {readout.turn === null ? null : (
        <span
          className="clock-line clock-line--aux"
          data-testid="turn-clock"
          data-side={readout.turn.side ?? ""}
          data-urgency={urgency.level}
          {...attributes(readout.turn)}
        >
          {formatClock(readout.turn.remainingMs)}
        </span>
      )}

      {readout.prompt === null ? null : (
        <span
          className="clock-line clock-line--aux"
          data-testid="prompt-clock"
          data-side={readout.prompt.side ?? ""}
          {...attributes(readout.prompt)}
        >
          {formatClock(readout.prompt.remainingMs)}
        </span>
      )}

      {readout.grace.you === null ? null : <GraceLine side="you" remainingMs={readout.grace.you} />}

      {readout.grace.opponent === null ? null : <GraceLine side="opponent" remainingMs={readout.grace.opponent} />}

      {readout.ceilingMs === null ? null : (
        <span
          className="clock-line clock-line--aux"
          data-testid="match-ceiling"
          data-remaining-ms={String(Math.max(0, Math.round(readout.ceilingMs)))}
          data-total-ms={String(MATCH_CEILING_MS)}
        >
          {formatClock(readout.ceilingMs)}
        </span>
      )}

      {fuseMs === null ? null : <TurnFuse remainingMs={fuseMs} level={urgency.level} />}
    </div>
  );
}

export function defaultMonotonic(): number {
  if (typeof performance !== "undefined" && typeof performance.now === "function") {
    return performance.now();
  }
  return 0;
}
