// The replay player (#511, §9.3, §10.8, R768): a step at a time from a `ReplaySource` alone (rule 7), drawn
// with `Game` as a board to look at (R2211000: the seat's own prompt read-only). A step forward keeps `Game`'s
// key, so it animates as live play does (R201); any other move remounts it, and the log, which reads a window
// that does not overlap the last as a gap, starts over. R434: the last step shows both hands. R768000: a result
// screen opens it at step 0 or the last. #1568: Try again only for `error`, since a refusal or an expiry cannot
// change; failed pages are not cached (`steps.ts`). R1834004: an online match's board wears both seats' frozen
// loadouts. R3976000: each seat's portrait from the source (the default where it holds none), opening no emote
// menu, and a GIF made from the replay draws the same pair.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactElement, ReactNode } from "react";

import type { ReplayStep } from "@jackioh/engine";
import type { ActionBody } from "@jackioh/shared";

import { useFxSettings } from "../fx/settings.ts";
import { scaleForSpeed } from "../game/animations.ts";
import { useFocusKeeper } from "../game/focusKeeper.ts";
import Game from "../game/Game.tsx";
import { MENU_KEEP_OPEN } from "../game/MatchMenu.tsx";
import { ModifierList } from "../game/ModifierList.tsx";
import { usePhonePortrait } from "../game/phoneBar.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { REPLAY_PLAY_GAP_MS } from "./config.ts";
import { ReplayToolbar, isTyping, replayTestid } from "./ReplayToolbar.tsx";
import { AutomatedSeatsLine } from "../bots/AutomatedBadge.tsx";
import { ReplayFailure, replayFailureOf, replayFailureText } from "./source.ts";
import type { ReplaySource } from "./source.ts";
import { ShareGif, ShareGifSheet, ShareGifToggle, useGifExport } from "./ShareGif.tsx";
import { createStepCache } from "./steps.ts";
import "./replay.css";

export { replayTestid };

export type ReplayPlayerProps = {
  /** One replay. A different replay is a different player: the route keys this by what it opens. */
  source: ReplaySource;
  onLeave: () => void;
  start?: "first" | "last";
  /** R768000: once the opening step is on the board, open "Share as GIF" and make its turn's GIF. */
  shareOnOpen?: boolean;
  /** #936 B59: more controls under the toolbar. */
  actions?: ReactNode;
  /** #3698: the other side's name, already translated. Absent, "Opponent". */
  opponentLabel?: string;
};

type Shown = { step: ReplayStep; board: number };

/** A board to look at is offered nothing, and sends nothing. */
const NOTHING_LEGAL: readonly ActionBody[] = [];
const IGNORE = (): void => undefined;

/** Still playing: an animation's entry, or a voice line (R203). */
const BUSY = "[data-animating], [data-speaking]";

/** Whether the board under `root` is animating or speaking, so Play never overlaps a step. */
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

/** The focused control's test id: a fresh board takes its element away. */
function focusedControl(): string | null {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement) || active.closest(`[data-testid="${replayTestid.player}"]`) === null) return null;
  return active.dataset.testid ?? null;
}

/**
 * R9625000: the transport under an upright phone's board. It stands outside the keyed `Game`, so a jump never
 * remounts it; a control that disables under the keyboard hands its focus to a neighbor (R7363002).
 */
function Transport({ children }: { children: ReactNode }): ReactElement {
  const root = useRef<HTMLDivElement>(null);
  useFocusKeeper(root);
  return (
    <div className="replay-transport" ref={root} tabIndex={-1} data-focus-home="turn">
      {children}
    </div>
  );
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
  // R9625000: an upright phone's layout: Back and ⋯ above the board, the transport below it.
  const phone = usePhonePortrait();
  const cache = useMemo(() => createStepCache(source), [source]);
  // R4606000: one music key per replay (its step cache), so remounts keep the match's music and a
  // different replay moves the rotation on.
  const musicKey: object = cache;
  const total = cache.total;
  const last = Math.max(0, total - 1);
  const [at, setAt] = useState<Shown | null>(null);
  /** The scrubber's held target while it is held: the readout's preview only, never the board. */
  const [scrubPreview, setScrubPreview] = useState<number | null>(null);
  const [failure, setFailure] = useState<ReplayFailure | null>(null);
  const [playing, setPlaying] = useState(false);
  const [root, setRoot] = useState<HTMLDivElement | null>(null);
  /** The newest move asked for: an older one's answer (a slow page) is dropped. */
  const wanted = useRef(0);
  /** The step on the board as the newest move left it, which a held-back answer has not reached yet. */
  const shownAt = useRef<number | null>(null);
  const refocus = useRef<string | null>(null);
  /** For Try again (#1568). */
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
    // Already on the board: still the newest move, so an older one's late answer is dropped.
    else wanted.current += 1;
  }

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
        // Play pressed while the turn's page was out does not bump `wanted`: a failure stops it, as `show`'s does.
        setPlaying(false);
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

  /** #6598: Pause bumps `wanted` so a step Play asked for arrives out of date; Play asks anew, so must not bump. */
  function handlePlaying(next: boolean): void {
    setPlaying(next);
    if (!next) wanted.current += 1;
  }

  const keys = useRef<(event: KeyboardEvent) => void>(IGNORE);
  keys.current = (event) => {
    // #6598: while no step is on the board, as under a failure, the keys do nothing, leaving the event to the browser.
    if (at === null || failure !== null) return;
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

  const shared = useRef(false);
  const onOpening = at !== null && at.step.step === opening;
  useEffect(() => {
    if (!shareOnOpen || shared.current || !onOpening) return;
    shared.current = true;
    if (!gif.open) gif.toggle();
    gif.make();
  }, [shareOnOpen, onOpening, gif]);

  // A fresh board drops the pressed control: focus its successor.
  const board = at?.board ?? 0;
  useLayoutEffect(() => {
    const id = refocus.current;
    refocus.current = null;
    if (id !== null) root?.querySelector<HTMLElement>(`[data-testid="${id}"]`)?.focus({ preventScroll: true });
  }, [board, root]);

  // Play: the next step a gap after the board settles, shortened by the speed (R201); any move or failure stops it.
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

  const readoutAt = (step: number, turn: number): string =>
    t("Step {step} of {steps} · Turn {turn}", {
      step: formatNumber(step),
      steps: formatNumber(total),
      turn: formatNumber(turn),
    });
  // While the scrubber is held the label names its target step, whose turn is read from the steps
  // already in memory; a target whose page is not held yet names its step alone.
  const previewStep = scrubPreview === null ? current : Math.min(Math.max(scrubPreview, 0), last);
  const previewTurn = previewStep === current ? at.step.turn : cache.get(previewStep)?.turn;
  const readout =
    previewTurn === undefined
      ? t("Step {n} of {total}", { n: formatNumber(previewStep + 1), total: formatNumber(total) })
      : readoutAt(previewStep + 1, previewTurn);
  const toolbar = (
    <ReplayToolbar
      at={current}
      last={last}
      playing={playing}
      onPlaying={handlePlaying}
      onGoTo={goTo}
      onTurn={goTurn}
      onScrub={setScrubPreview}
      readout={readout}
      // No turn outnumbers the steps.
      {...(phone ? { widest: readoutAt(total, total) } : {})}
    />
  );
  /* R169: the step's live modifiers, one tap away. */
  const modifiers = <ModifierList view={at.step.view} opponentLabel={opponentLabel ?? t("Opponent")} />;
  /* #7863: each seat a bot token drove, as the server marked it. */
  const automated = (
    <AutomatedSeatsLine
      automated={source.automated?.() ?? null}
      viewer={at.step.view.viewer}
      own={{ label: t("You") }}
      other={{ label: opponentLabel ?? t("Opponent"), username: opponentLabel }}
    />
  );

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
        phoneRailTop={!phone}
        transportBelow={phone}
        controlExtras={
          phone ? (
            <>
              <ShareGifToggle gif={gif} />
              {/* These open in place, so ⋯ stays open over them. */}
              <div className="replay-menu-extras" {...{ [MENU_KEEP_OPEN]: true }}>
                {modifiers}
                {automated}
                {actions}
              </div>
            </>
          ) : undefined
        }
        boardRail={
          phone ? (
            back
          ) : (
            <>
              {back}
              {modifiers}
              {automated}
              {toolbar}
              <ShareGif gif={gif} />
              {actions}
            </>
          )
        }
      />
      {phone ? (
        <Transport>
          {gif.open ? <ShareGifSheet gif={gif} /> : null}
          {toolbar}
        </Transport>
      ) : null}
    </div>
  );
}
