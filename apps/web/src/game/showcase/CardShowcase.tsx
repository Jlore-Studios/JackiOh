// A visual-only, redacted-event display (CLAUDE.md rule 7; R97, R202, R227), held long enough to read (R201).
// R502: casts on draw (Hinder #21, Blood Ridden #27) appear on both seats, gated to the runner without pacing it.
// A card another card casts (C+ #47 Jogg's Box) replaces the current display on its runner entry. Issue #1493:
// a revealed trap reuses that close-up on both seats, gated to its `trapFired` runner entry. R436 announces
// Call to Chaos and shows it still when effects do not draw. R2652001 says how a card's coins or dice landed.
// Per-viewer windows let a hotseat player catch up; the portal is click-through and holds practice's AI via `data-showcase`.
// Reduced motion preserves the information without animation. R10019000: a Heroic ability's pop-up
// follows the runner's own entry, and waits its turn where nothing animates. R8519000: the card behind the
// effects in flight is held up from its cause beat until its last effect ends, wherever the board has no
// place that draws it. R10186000: the opponent's own play lingers past its hold without
// `data-showcase`, so nothing waits for it.

import {
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactElement,
} from "react";
import { createPortal } from "react-dom";

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";

import { CardBack, CardFace, RulesText, costPhrase } from "../../cards/index.ts";
import { readerNameOf } from "../../cards/chinese.ts";
import { FlaggedName } from "../../cards/FlaggedName.tsx";
import { TheirCopy } from "../../cards/loadouts.ts";
import { chaosNames, type ChaosRoll } from "../../fx/chaos.ts";
import { rollWords, type RollBatch } from "../../fx/rolls.ts";
import { FX_BANNER_TAIL_MS } from "../../fx/constants.ts";
import { getFxSettings, normalizeSpeed } from "../../fx/settings.ts";
import {
  ANIMATIONS,
  HEROIC_OPTION_MS,
  HIDDEN_ID,
  reducedMotionNow,
  scaleForSpeed,
  type AnimationEntry,
  type AnimationQueue,
  type RunnerSignal,
} from "../animations.ts";
import { BoardModeContext } from "../boardMode.ts";
import { CatalogContext, type CardLookup } from "../catalog.ts";
import { CAUSE_FLOOR_MS, isBookkeeping } from "../causes.ts";
import { PHONE_BAR_QUERY } from "../config.ts";
import { sideOf, type Side } from "../contract.ts";
import { revealsDraws } from "../drawReveal.ts";
import { namedFace } from "../faces.ts";
import { queryList } from "../mediaQuery.ts";
import { createPlayTracker, type PlayTracker } from "../runs.ts";
import { useSeatDeckCosmetics, useTheirLoadout, useWearerSeat } from "../wearer.ts";
import ChaosBanner from "./ChaosBanner.tsx";
import HeroicBanner from "./HeroicBanner.tsx";
import { heroicCueOf, heroicWordsOf, type HeroicCue } from "./heroic.ts";
import {
  CAST_ON_DRAW_TEXT,
  CAUSE_TEXT,
  CHAOS_TEXT,
  HEROIC_QUEUE_MAX,
  HEROIC_TEXT,
  MULTICAST_TEXT,
  SHOWCASE_BURST_MS,
  SHOWCASE_FADE_MS,
  SHOWCASE_GATE_MAX_MS,
  SHOWCASE_QUEUE_MAX,
  TRAP_REVEAL_TEXT,
  showcaseCastHoldMs,
  showcaseHoldMs,
  showcaseLingerMs,
  showcaseMulticastHoldMs,
  showcaseTestid,
  type ShowcaseKind,
} from "./constants.ts";
import { capQueue, chaosRollsIn, eventsSince, rollsIn, showcasePlays, type ShowcasePlay } from "./plan.ts";
import { formatNumber, joined, openingCapital, t, useLocale } from "../../i18n/i18n.ts";
import "./showcase.css";

export type CardShowcaseProps = {
  view: PlayerView;
  /** Runner for R502 and R436 entries; absent runners present immediately. */
  queue?: AnimationQueue;
};

type Showing = {
  play: ShowcasePlay;
  seq: number;
  holdMs: number;
  /** R10186000: how long it stays past `holdMs`, holding nothing; `lingering` once it does. */
  lingerMs: number;
  lingering?: true;
  /** When it went up, on the page's clock. */
  since: number;
  reduced: boolean;
  viewer: PlayerId;
  side: Side;
  /** R8519002: a nested cause's card is drawn smaller. */
  scale: number;
  /**
   * R8519000: the cause the runner holds it up for, with no timer; `effects` once its beat is over; `tag` once it
   * stood over something they reach, so only its name stays.
   */
  cause?: { key: string; effects: boolean; tag: boolean };
};

type ChaosShowing = { names: string[]; seq: number; holdMs: number; still: boolean };

/** R10019000: a Heroic pop-up: `still` where nothing animates, holding for `holdMs` on its own timer. */
type HeroicShowing = { cue: HeroicCue; seq: number; holdMs: number; still: boolean };

function kindOf(play: ShowcasePlay): ShowcaseKind {
  if (play.cause === true) return "cause";
  if (play.castOnDraw === true) return "cast";
  if (play.castBy !== undefined) return "multicast";
  if (play.trapReveal !== undefined) return "trap";
  if (play.defId !== null) return "played";
  return play.set ? "set" : "hidden";
}

const CAPTION: Readonly<Record<Exclude<ShowcaseKind, "cast" | "multicast" | "trap" | "cause">, string>> = {
  played: "Opponent played",
  set: "Opponent set a card",
  hidden: "Opponent played a card",
};

function castCaption(play: ShowcasePlay, viewer: PlayerId): string {
  if (play.player === viewer) return t(CAST_ON_DRAW_TEXT.you);
  return play.defId === null ? t(CAST_ON_DRAW_TEXT.hidden) : t(CAST_ON_DRAW_TEXT.opponent);
}

function multicastCaption(byName: string | undefined): string {
  return byName === undefined ? t(MULTICAST_TEXT.unknown) : t(`${MULTICAST_TEXT.by} {name}`, { name: byName });
}

function captionOf(play: ShowcasePlay, kind: ShowcaseKind, viewer: PlayerId, name: string | undefined, byName: string | undefined): string {
  if (kind === "cause") return name === undefined ? t(CAUSE_TEXT.unknown) : t(CAUSE_TEXT.by, { name });
  if (kind === "cast") return castCaption(play, viewer);
  if (kind === "multicast") return multicastCaption(byName);
  return kind === "trap" ? t(TRAP_REVEAL_TEXT.caption) : t(CAPTION[kind]);
}

/** Each multicast sentence is one sentence for the dictionary, worded from the constants the tests read. */
function multicastSaid(byName: string | undefined, name: string | undefined, ordinal: string): string {
  const said = MULTICAST_TEXT.said;
  if (byName === undefined) {
    return name === undefined ? t(`A card ${said} a card ({ordinal})`, { ordinal }) : t(`A card ${said} {name} ({ordinal})`, { name, ordinal });
  }
  return name === undefined
    ? t(`{by} ${said} a card ({ordinal})`, { by: byName, ordinal })
    : t(`{by} ${said} {name} ({ordinal})`, { by: byName, name, ordinal });
}

function trapSaid(play: ShowcasePlay, viewer: PlayerId, name: string | undefined): string {
  const whose = play.player === viewer ? t("your") : t("the opponent's");
  const total = play.trapReveal?.total ?? 1;
  const ordinal = formatNumber(play.trapReveal?.ordinal ?? 1);
  if (play.defId === null) {
    return total > 1 ? t(TRAP_REVEAL_TEXT.hiddenNumbered, { whose, ordinal }) : t(TRAP_REVEAL_TEXT.hidden, { whose });
  }
  if (name === undefined) {
    return total > 1 ? t(TRAP_REVEAL_TEXT.unnamedNumbered, { whose, ordinal }) : t(TRAP_REVEAL_TEXT.unnamed, { whose });
  }
  return total > 1
    ? t(TRAP_REVEAL_TEXT.namedNumbered, { whose, card: name, ordinal })
    : t(TRAP_REVEAL_TEXT.named, { whose, card: name });
}

/**
 * R7600000: a part's name as the reader reads it, Chinese for a reader of Chinese (R711000), "Radiant" on its
 * Radiant face as the card's list words it (R469); looked up, never worked out.
 */
function partName(lookup: CardLookup | null, view: PlayerView, defId: string, radiant: boolean): string {
  const info = lookup?.(defId, radiant);
  const english = info?.name ?? view.defs?.[defId]?.name ?? defId;
  const name = readerNameOf(defId, english, info?.def ?? view.defs?.[defId]);
  return radiant ? t("Radiant {name}", { name }) : name;
}

function saidOf(
  play: ShowcasePlay,
  kind: ShowcaseKind,
  viewer: PlayerId,
  name: string | undefined,
  byName: string | undefined,
  parts: string | null,
): string {
  if (kind === "cause") return name === undefined ? t(CAUSE_TEXT.unknown) : t(CAUSE_TEXT.by, { name });
  if (kind === "multicast") return multicastSaid(byName, name, formatNumber(play.castBy?.ordinal ?? 1));
  if (kind === "trap") return trapSaid(play, viewer, name);
  if (kind === "cast") {
    const drew = castCaption(play, viewer);
    const said = CAST_ON_DRAW_TEXT.said;
    if (play.defId === null) return t(`{drew}: ${said}`, { drew });
    return name === undefined ? t(`{drew} a card: ${said}`, { drew }) : t(`{drew} {name}: ${said}`, { drew, name });
  }
  if (kind !== "played") return t(CAPTION[kind]);
  if (name === undefined) return t("Opponent played a card");
  return parts === null ? t("Opponent played {name}", { name }) : t("Opponent played {name}: {parts}", { name, parts });
}

function effectsDrawing(): boolean {
  const settings = getFxSettings();
  return !reducedMotionNow(settings) && settings.intensity !== "off";
}

export function chaosHoldMs(speed: number): number {
  return Math.round(ANIMATIONS.chaosRolled.durationMs / normalizeSpeed(speed)) + FX_BANNER_TAIL_MS;
}

/** R8519000: whether `card` stands over the middle of anything `ids` name on the board. */
function standsOver(card: HTMLElement | null, ids: readonly string[]): boolean {
  if (card === null) return false;
  const over = card.getBoundingClientRect();
  return ids.some((id) => {
    const box = document.querySelector(`[data-testid="${id}"]`)?.getBoundingClientRect();
    if (box === undefined || box.width === 0) return false;
    const [x, y] = [box.left + box.width / 2, box.top + box.height / 2];
    return x > over.left && x < over.right && y > over.top && y < over.bottom;
  });
}

/** `reached` distinguishes runner-started entries from other gate releases. */
type Gated = { event: GameEvent; release: (reached: boolean) => void };

function holdFor(play: ShowcasePlay, speed: number): number {
  if (play.castOnDraw === true) return showcaseCastHoldMs(speed);
  if (play.castBy !== undefined || play.trapReveal !== undefined) return showcaseMulticastHoldMs(speed);
  return showcaseHoldMs(speed);
}

/**
 * R10186000: only the opponent's own play lingers, never a cast's or a Trap's close-up, which hold longer already;
 * on a phone the card covers the board, and without full card motion (R10185000's rule) it keeps to its hold.
 */
function lingerFor(play: ShowcasePlay): number {
  const kind = kindOf(play);
  if (kind !== "played" && kind !== "set" && kind !== "hidden") return 0;
  const { speed, intensity } = getFxSettings();
  if (!revealsDraws(reducedMotionNow(), intensity) || queryList(PHONE_BAR_QUERY)?.matches === true) return 0;
  return showcaseLingerMs(speed);
}

function sameEvent(a: GameEvent, b: GameEvent): boolean {
  return a === b || JSON.stringify(a) === JSON.stringify(b);
}

export default function CardShowcase({ view, queue }: CardShowcaseProps): ReactElement {
  const lookup = useContext(CatalogContext);
  const mode = useContext(BoardModeContext);
  // R1655000: a card the viewer played is their own copy, enlarged: it wears its picks.
  const wearer = useWearerSeat();
  const [showing, setShowing] = useState<Showing | null>(null);
  const [chaos, setChaos] = useState<ChaosShowing | null>(null);
  const [chaosSaid, setChaosSaid] = useState<readonly string[] | null>(null);
  // R2652000: said to one seat; a hotseat device handed over never carries it to the other.
  const [rollSaid, setRollSaid] = useState<{ viewer: PlayerId; words: string } | null>(null);
  // R10019000: the pop-up of the entry in flight, and those waiting their turn where nothing animates.
  const [heroicNow, setHeroicNow] = useState<HeroicShowing | null>(null);
  const timedHeroic = useRef<HeroicShowing | null>(null);
  const [heroicStill, setHeroicStill] = useState<readonly HeroicShowing[]>([]);
  const current = useRef<Showing | null>(null);
  const waiting = useRef<ShowcasePlay[]>([]);
  const seen = useRef(new Map<PlayerId, readonly GameEvent[]>());
  const trackers = useRef(new Map<PlayerId, PlayTracker>());
  const lastViewer = useRef<PlayerId | null>(null);
  const counter = useRef(0);
  const cardRef = useRef<HTMLSpanElement | null>(null);
  /** R8519000: the causes whose card a press put away, until the runner is idle. */
  const dismissed = useRef(new Set<string>());
  const viewRef = useRef<PlayerView>(view);
  useLayoutEffect(() => {
    viewRef.current = view;
  }, [view]);

  const show = useCallback((next: Showing | null) => {
    current.current = next;
    setShowing(next);
  }, []);

  const showingOf = useCallback((play: ShowcasePlay): Showing => {
    counter.current += 1;
    const now = viewRef.current;
    return {
      play,
      seq: counter.current,
      holdMs: holdFor(play, getFxSettings().speed),
      // One with another waiting behind it fades out at the end of its hold.
      lingerMs: waiting.current.length > 0 ? 0 : lingerFor(play),
      since: performance.now(),
      reduced: reducedMotionNow(),
      viewer: now.viewer,
      side: sideOf(now, play.player),
      scale: 1,
    };
  }, []);

  const advance = useCallback(() => {
    const play = waiting.current.shift();
    show(play === undefined ? null : showingOf(play));
  }, [show, showingOf]);

  const hold = useCallback(
    (plays: readonly ShowcasePlay[]) => {
      if (plays.length === 0) return;
      waiting.current = capQueue([...waiting.current, ...plays], SHOWCASE_QUEUE_MAX);
      // R10186000: a play that is only lingering makes way at once.
      if (current.current === null || current.current.lingering === true) advance();
    },
    [advance],
  );

  const replace = useCallback(
    (play: ShowcasePlay) => {
      waiting.current = [play, ...waiting.current];
      advance();
    },
    [advance],
  );

  const announceChaos = useCallback((roll: ChaosRoll) => {
    const names = chaosNames(roll);
    counter.current += 1;
    setChaosSaid(names);
    setChaos({ names, seq: counter.current, holdMs: chaosHoldMs(getFxSettings().speed), still: !effectsDrawing() });
  }, []);

  // R2652001: how a card's coins or dice landed, named as the reader reads the card (R711000); a card
  // the view hides is a hidden card (R97). Said only to the seat whose view brought it (R2652000).
  const announceRoll = useCallback(
    (batch: RollBatch, viewer: PlayerId) => {
      if (viewRef.current.viewer !== viewer) return;
      const defs = viewRef.current.defs;
      let who = t("a hidden card");
      if (batch.defId !== HIDDEN_ID) {
        const info = lookup?.(batch.defId, false);
        const english = info?.name ?? defs?.[batch.defId]?.name ?? batch.defId;
        who = readerNameOf(batch.defId, english, info?.def ?? defs?.[batch.defId]);
      }
      const words = rollWords(batch, who);
      setRollSaid({ viewer, words: openingCapital(words) });
    },
    [lookup],
  );

  const heroicOf = useCallback((cue: HeroicCue, still: boolean): HeroicShowing => {
    counter.current += 1;
    return { cue, seq: counter.current, holdMs: scaleForSpeed(HEROIC_OPTION_MS, getFxSettings().speed), still };
  }, []);

  const showTimed = useCallback((next: HeroicShowing | null) => {
    timedHeroic.current = next;
    setHeroicNow(next);
  }, []);

  /** R10019000: queues pop-ups that no runner entry holds, each shown for its hold, one at a time. */
  const holdHeroic = useCallback(
    (cues: readonly HeroicCue[]) => {
      if (cues.length === 0) return;
      const shown = cues.map((cue) => heroicOf(cue, true));
      setHeroicStill((queued) => capQueue([...queued, ...shown], HEROIC_QUEUE_MAX));
    },
    [heroicOf],
  );

  /** The cues of `entries` that the viewer's seat may read (a hand-over leaves the other seat's behind). */
  const cuesOf = useCallback((entries: readonly AnimationEntry[]): HeroicCue[] => {
    const now = viewRef.current;
    return entries.flatMap((entry) => {
      const event = entry.events[0];
      if (entry.heroic !== true || event === undefined || entry.view.viewer !== now.viewer) return [];
      const cue = heroicCueOf(event, entry.view, now);
      return cue === null ? [] : [cue];
    });
  }, []);

  // R10019000: a press takes down the card and the still pop-up up, never the rest of the queue nor a
  // pop-up whose entry still holds the board.
  const dismiss = useCallback(() => {
    waiting.current = [];
    // R8519000: a card put away stays away for the rest of its cause.
    if (current.current?.cause !== undefined) dismissed.current.add(current.current.cause.key);
    if (current.current !== null) show(null);
    setChaos(null);
    if (timedHeroic.current === null) setHeroicStill((queued) => queued.slice(1));
  }, [show]);

  // R502 and R436 wait for their runner entry; restarting the gate on each entry prevents long cast bursts timing out.
  const gated = useRef<Gated[]>([]);
  const gateTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const release = useCallback((match?: (event: GameEvent) => boolean) => {
    const go: Gated[] = [];
    const keep: Gated[] = [];
    for (const item of gated.current) (match === undefined || match(item.event) ? go : keep).push(item);
    gated.current = keep;
    if (keep.length === 0 && gateTimer.current !== null) {
      clearTimeout(gateTimer.current);
      gateTimer.current = null;
    }
    for (const item of go) item.release(match !== undefined);
  }, []);
  const refreshGate = useCallback(() => {
    if (gated.current.length === 0) return;
    if (gateTimer.current !== null) clearTimeout(gateTimer.current);
    gateTimer.current = setTimeout(() => {
      gateTimer.current = null;
      release();
    }, SHOWCASE_GATE_MAX_MS);
  }, [release]);
  const gate = useCallback(
    (event: GameEvent, then: (reached: boolean) => void) => {
      if (queue === undefined) {
        then(false);
        return;
      }
      gated.current.push({ event, release: then });
      refreshGate();
    },
    [queue, refreshGate],
  );

  /**
   * R8519000: the cause held up is done: its card stays for what is left of the time it is owed (a play's own
   * hold, R201; the floor for any other while the runner moves on), at least its fade.
   */
  const letGo = useCallback(
    (idle: boolean) => {
      const up = current.current;
      if (up === null || up.cause === undefined) return;
      const { cause: done, ...rest } = up;
      const { castBy, castOnDraw, trapReveal, cause } = up.play;
      const played = castBy === undefined && castOnDraw === undefined && trapReveal === undefined && cause === undefined;
      const owed = idle || played ? up.holdMs : CAUSE_FLOOR_MS;
      const been = performance.now() - up.since;
      const holdMs = Math.max(SHOWCASE_FADE_MS, Math.round(owed - been));
      // R10186000: it lingers for what is left of its whole time, unless it stood over what its effects reached.
      const lingerMs = done.tag ? 0 : Math.max(0, Math.min(up.lingerMs, Math.round(owed + up.lingerMs - been) - holdMs));
      show({ ...rest, holdMs, lingerMs });
    },
    [show],
  );

  /**
   * R8519000: holds up the card behind the entry in flight where the board has no place that draws it: the
   * showing already up when it is that card's, else the one waiting its turn, else a new one. R8519004: a
   * hidden card is only ever its own cast's back, never named, and nothing after it is laid at its door.
   */
  const follow = useCallback(
    (entry: AnimationEntry) => {
      const { cause } = entry;
      if (cause === undefined) {
        // A play's bookkeeping between two of its effects leaves the card up.
        if (!isBookkeeping(entry)) letGo(false);
        return;
      }
      const effects = entry.beat === undefined;
      const before = current.current;
      if (before?.cause?.key === cause.key) {
        const tag = before.cause.tag || (effects && standsOver(cardRef.current, cause.targets));
        if (before.cause.effects !== effects || before.cause.tag !== tag) show({ ...before, cause: { key: cause.key, effects, tag } });
        return;
      }
      if (dismissed.current.has(cause.key) || (cause.at !== null && entry.cast === undefined)) {
        letGo(false);
        return;
      }
      const { instanceId } = cause;
      const own = (play: ShowcasePlay): boolean =>
        instanceId === null ? entry.cast !== undefined && play.castBy !== undefined && play.defId === null : play.instanceId === instanceId;
      // Under reduced motion a Trap's own entry takes no time, so its reveal may still wait at the gate.
      if (instanceId !== null) release((event) => event.type === "trapFired" && event.instanceId === instanceId);
      let next = current.current;
      if (next === null || !own(next.play)) {
        const at = waiting.current.findIndex(own);
        const [held] = at === -1 ? [] : waiting.current.splice(at, 1);
        next = showingOf(
          held ?? {
            player: cause.player,
            defId: cause.defId,
            ...(instanceId === null ? {} : { instanceId }),
            radiant: cause.radiant,
            set: false,
            cause: true,
          },
        );
      }
      const { lingering: _over, ...held } = next;
      show({ ...held, scale: cause.scale, cause: { key: cause.key, effects, tag: false } });
    },
    [letGo, release, show, showingOf],
  );

  /** A game over takes it down, with whatever still waits for its runner entry. */
  const takeDown = useCallback(() => {
    gated.current = [];
    dismiss();
    showTimed(null);
    setHeroicStill([]);
  }, [dismiss, showTimed]);

  // Subscribe before Game feeds this view's runner events. Issue #1146: the showcase goes once the board
  // shows the burst that ended the game.
  useLayoutEffect(() => {
    if (queue === undefined) return undefined;
    const onSignal = (signal: RunnerSignal): void => {
      // R2785000: a skipped set piece starts the next entry, whose `start` releases what waits for it.
      if (signal.kind === "skip") return;
      // R2789000: a still entry (reduced motion) is for the effects layer's callouts alone, and, R10019000,
      // a Heroic ability's pop-up.
      if (signal.kind === "still") {
        holdHeroic(cuesOf([signal.entry]));
        return;
      }
      // R3407002: nor is an entry that plays nothing (a hook's marker).
      // R10440001: nor does a board shown mid-chain end anything.
      if (signal.kind === "pass" || signal.kind === "show") return;
      if (signal.kind === "start") {
        // R10019000: each entry ends the pop-up before it, so none ever overlaps.
        const [cue] = cuesOf([signal.entry]);
        showTimed(cue === undefined ? null : heroicOf(cue, false));
        release((event) => signal.entry.events.some((played) => sameEvent(played, event)));
        follow(signal.entry);
        refreshGate();
        return;
      }
      showTimed(null);
      letGo(true);
      dismissed.current.clear();
      // R10019000: a drain cuts entries short (a hidden tab, a reconnect): their pop-ups are still owed.
      if (signal.kind === "drain") holdHeroic(cuesOf(signal.entries));
      if (viewRef.current.result !== null) takeDown();
      else {
        if (signal.kind === "reset") setHeroicStill([]);
        release();
      }
    };
    const unsubscribe = queue.subscribeSignals(onSignal);
    return () => {
      unsubscribe();
      release();
    };
  }, [queue, release, refreshGate, takeDown, holdHeroic, cuesOf, heroicOf, showTimed, follow, letGo]);

  useEffect(
    () => () => {
      if (gateTimer.current !== null) clearTimeout(gateTimer.current);
    },
    [],
  );

  // Show a play in the same paint as its view.
  useLayoutEffect(() => {
    // R2652000: a hand-over leaves the arriving seat none of the other's roll words, nor brings old ones back.
    const handedOver = lastViewer.current !== null && lastViewer.current !== view.viewer;
    if (lastViewer.current !== view.viewer) setRollSaid(null);
    // R10019000: nor its pop-ups; the arriving seat's own come from what it has not seen.
    if (handedOver) {
      showTimed(null);
      setHeroicStill([]);
    }
    lastViewer.current = view.viewer;
    const previous = seen.current.get(view.viewer);
    seen.current.set(view.viewer, view.events);
    let tracker = trackers.current.get(view.viewer);
    if (tracker === undefined) {
      tracker = createPlayTracker();
      trackers.current.set(view.viewer, tracker);
    }
    const fresh = previous === undefined ? [] : eventsSince(previous, view.events);
    // A finished view with nothing left for a runner to play is the board's at once.
    if (view.result !== null && (queue === undefined || (fresh.length === 0 && queue.idle()))) {
      takeDown();
      return;
    }
    // Seed the tracker from the first window so its next casts are identified.
    if (previous === undefined) {
      for (const event of view.events) tracker.see(event);
      return;
    }
    const now: ShowcasePlay[] = [];
    for (const item of showcasePlays(fresh, view, tracker)) {
      if (queue !== undefined && item.play.castOnDraw === true) gate(item.event, () => hold([item.play]));
      else if (queue !== undefined && (item.play.castBy !== undefined || item.play.trapReveal !== undefined)) {
        const play = item.play;
        gate(item.event, (reached) => (reached ? replace(play) : hold([play])));
      } else now.push(item.play);
    }
    hold(now);
    // R10019000: a hand-over's events reach no runner, and without one nothing else would show them.
    if (queue === undefined || handedOver) {
      holdHeroic(
        fresh.flatMap((event) => {
          const cue = heroicCueOf(event, view, view, fresh);
          return cue === null ? [] : [cue];
        }),
      );
    }
    for (const { roll, event } of chaosRollsIn(fresh)) gate(event, () => announceChaos(roll));
    const viewer = view.viewer;
    for (const { batch, event } of rollsIn(fresh)) gate(event, () => announceRoll(batch, viewer));
  }, [view, queue, hold, replace, gate, announceChaos, announceRoll, takeDown, holdHeroic, showTimed]);

  useEffect(() => {
    if (showing === null || showing.cause !== undefined) return undefined;
    // R10186000: past its hold it lingers, unless another play waits for its place.
    const lingers = showing.lingering !== true && showing.lingerMs > 0;
    const over = (): void => {
      if (lingers && waiting.current.length === 0) show({ ...showing, lingering: true });
      else advance();
    };
    const timer = setTimeout(over, showing.lingering === true ? showing.lingerMs : showing.holdMs);
    return () => {
      clearTimeout(timer);
    };
  }, [showing, advance, show]);

  useEffect(() => {
    if (chaos === null) return undefined;
    const timer = setTimeout(() => setChaos(null), chaos.holdMs);
    return () => {
      clearTimeout(timer);
    };
  }, [chaos]);

  // R10019000: the pop-up of the entry in flight comes before any still one, whose hold starts when it shows.
  const heroic = heroicNow ?? heroicStill[0] ?? null;
  const stillSeq = heroicNow === null ? heroicStill[0]?.seq : undefined;
  const stillHoldMs = heroicStill[0]?.holdMs;
  useEffect(() => {
    if (stillSeq === undefined || stillHoldMs === undefined) return undefined;
    const timer = setTimeout(() => setHeroicStill((queued) => (queued[0]?.seq === stillSeq ? queued.slice(1) : queued)), stillHoldMs);
    return () => {
      clearTimeout(timer);
    };
  }, [stillSeq, stillHoldMs]);

  const up = showing !== null || (chaos !== null && chaos.still) || stillSeq !== undefined;
  useEffect(() => {
    if (!up) return undefined;
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key === "Escape") dismiss();
    };
    const onPointerDown = (): void => {
      dismiss();
    };
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [up, dismiss]);

  // R502: measure before paint so casts burst from their deck pile when both boxes exist.
  useLayoutEffect(() => {
    const element = cardRef.current;
    if (showing === null || showing.play.castOnDraw !== true || showing.reduced || element === null) return;
    const pile = document.querySelector(`[data-testid="library-${showing.side}"]`);
    const card = element.getBoundingClientRect();
    const box = pile?.getBoundingClientRect();
    if (box === undefined || box.width === 0 || card.width === 0 || card.height === 0) return;
    element.style.setProperty("--showcase-from-x", `${(box.left + box.width / 2 - (card.left + card.width / 2)).toFixed(1)}px`);
    element.style.setProperty("--showcase-from-y", `${(box.top + box.height / 2 - (card.top + card.height / 2)).toFixed(1)}px`);
    element.style.setProperty("--showcase-from-s", (box.height / card.height).toFixed(3));
  }, [showing]);

  const play = showing?.play ?? null;
  // R1834004: another seat's play wears that seat's loadout, and a card it set that seat's card back (B16).
  const worn = wearer !== null && play !== null && play.player === wearer;
  const theirs = useTheirLoadout(play === null || worn ? null : play.player);
  const { cardBack } = useSeatDeckCosmetics(play?.player ?? null);
  // A language change rebuilds the face, as CardFace's labels redraw (R711000).
  const locale = useLocale();
  const heroicSaid = useMemo(
    () => (heroic === null ? null : heroicWordsOf(lookup, view, heroic.cue, locale)),
    [lookup, view, heroic, locale],
  );
  // SPEC §10.10: use the current face, or the paid-cost definition once it has left the view.
  // #8678: memoized on the play's named fields and the view: the hold timer's advance and the
  // chaos/roll announcements re-render with the same view and build no face.
  const playDefId = play?.defId ?? null;
  const playRadiant = play?.radiant ?? false;
  const playInstanceId = play?.instanceId;
  const playCostPaid = play?.costPaid;
  const face = useMemo(
    () =>
      playDefId === null
        ? null
        : namedFace(
            lookup,
            view,
            {
              defId: playDefId,
              radiant: playRadiant,
              ...(playInstanceId === undefined ? {} : { instanceId: playInstanceId }),
              ...(playCostPaid === undefined ? {} : { cost: playCostPaid }),
            },
            locale,
          ),
    [lookup, view, playDefId, playRadiant, playInstanceId, playCostPaid, locale],
  );
  const kind = play === null ? null : kindOf(play);
  const castBy = play?.castBy;
  // A lone trap gets no badge; a trap never gets the cast-on-draw ribbon.
  const badge = castBy !== undefined ? castBy.ordinal : play?.trapReveal !== undefined && play.trapReveal.total > 1 ? play.trapReveal.ordinal : undefined;
  const castDefId = castBy?.defId ?? null;
  const byInfo = castDefId === null ? undefined : lookup?.(castDefId, false);
  const byEnglish = castDefId === null ? undefined : (byInfo?.name ?? view.defs?.[castDefId]?.name);
  // The caster's name as the reader reads it (R711000).
  const byName =
    castDefId !== null && byEnglish !== undefined
      ? readerNameOf(castDefId, byEnglish, byInfo?.def ?? view.defs?.[castDefId])
      : byEnglish;
  // R7600000: the Fruits its `cardPlayed` named, joined as the reader reads a list.
  const parts =
    face === null || play?.runs === undefined
      ? null
      : joined(play.runs.map((part) => partName(lookup, view, part.defId, part.radiant)), t(", "));
  const said = play === null || kind === null || showing === null ? "" : saidOf(play, kind, showing.viewer, face?.name, byName, parts);

  // Inline click-through keeps the board usable before its stylesheet loads.
  const style = {
    pointerEvents: "none",
    "--showcase-ms": `${String((showing?.holdMs ?? 0) + (showing?.lingerMs ?? 0))}ms`,
    "--showcase-fade-ms": `${String(SHOWCASE_FADE_MS)}ms`,
    "--cause-scale": showing?.scale ?? 1,
    "--showcase-burst-ms": `${String(SHOWCASE_BURST_MS)}ms`,
  } as CSSProperties;

  return (
    <>
      <p className="showcase-live" data-testid={showcaseTestid.live} role="status" aria-live="polite">
        {said}
      </p>
      <p className="showcase-live" data-testid={showcaseTestid.chaosLive} role="status" aria-live="polite">
        {chaosSaid === null ? "" : t(`${CHAOS_TEXT.said}: {names}`, { names: joined(chaosSaid.map((name) => t(name)), t(", ")) })}
      </p>
      <p className="showcase-live" data-testid={showcaseTestid.rollLive} role="status" aria-live="polite">
        {rollSaid !== null && rollSaid.viewer === view.viewer ? rollSaid.words : ""}
      </p>
      <p className="showcase-live" data-testid={showcaseTestid.heroicLive} role="status" aria-live="polite">
        {heroicSaid === null
          ? ""
          : t(heroicSaid.mighty ? HEROIC_TEXT.mighty : HEROIC_TEXT.said, {
              card: heroicSaid.cardName,
              ability: heroicSaid.abilityName,
              words: heroicSaid.words,
            })}
      </p>
      {heroic !== null && heroicSaid !== null ? (
        <HeroicBanner
          key={heroic.seq}
          said={heroicSaid}
          option={heroic.cue.option}
          seq={heroic.seq}
          holdMs={heroic.holdMs}
          still={heroic.still}
        />
      ) : null}
      {chaos !== null && chaos.still ? <ChaosBanner key={chaos.seq} names={chaos.names} seq={chaos.seq} /> : null}
      {showing !== null && kind !== null
        ? createPortal(
            <div
              key={showing.seq}
              className="showcase"
              data-testid={showcaseTestid.root}
              // R10186000: whatever waits on it (the practice AI, the coach) goes on once it only lingers.
              data-showcase={showing.lingering === true ? undefined : kind}
              data-showcase-def={face?.defId}
              data-showcase-instance={showing.play.instanceId}
              data-seq={showing.seq}
              data-held={showing.cause === undefined ? undefined : showing.cause.effects ? "effects" : "beat"}
              data-tag={showing.cause?.tag === true ? "true" : undefined}
              data-motion={showing.reduced ? "reduce" : "full"}
              aria-hidden="true"
              style={style}
            >
              <span className="showcase-caption" data-testid={showcaseTestid.caption}>
                {captionOf(showing.play, kind, showing.viewer, face?.name, byName)}
              </span>
              {face !== null ? (
                <span ref={cardRef} className="showcase-card" data-testid={showcaseTestid.face}>
                  <TheirCopy loadout={theirs}>
                    <CardFace face={face} layout="full" worn={worn} />
                  </TheirCopy>
                  {showing.cause?.tag === true ? (
                    <span className="showcase-name" data-testid={showcaseTestid.name}>
                      <FlaggedName text={face.name} name={face.chinese === true ? face.name : null} />
                    </span>
                  ) : null}
                  {kind === "cast" ? <CastRibbon /> : null}
                  {badge === undefined ? null : <ShowcaseOrdinal ordinal={badge} total={castBy?.total} />}
                </span>
              ) : (
                <span ref={cardRef} className="showcase-card showcase-card--back" data-testid={showcaseTestid.back}>
                  <CardBack back={cardBack} />
                  {/* R370: a card set face down shows the cost its back shows on the board. */}
                  {showing.play.cost === undefined ? null : (
                    <span
                      className="facedown-cost facedown-cost--large"
                      data-testid={showcaseTestid.cost}
                      data-cost={showing.play.cost}
                      title={t(costPhrase(showing.play.cost))}
                    >
                      {formatNumber(showing.play.cost)}
                    </span>
                  )}
                  {kind === "cast" ? <CastRibbon /> : null}
                  {badge === undefined ? null : <ShowcaseOrdinal ordinal={badge} total={castBy?.total} />}
                </span>
              )}
              {/* R10317004: a fight has no room for a readable card beside its lanes on a phone held upright. */}
              {face !== null && mode === "battlegrounds" ? (
                <span className="showcase-words" data-testid={showcaseTestid.words}>
                  <strong>{face.name}</strong>
                  <span>
                    <RulesText rich={face.text} />
                  </span>
                </span>
              ) : null}
              {face !== null && parts !== null ? (
                <span className="showcase-caption" data-testid={showcaseTestid.runs}>
                  <FlaggedName text={t("{name}: {parts}", { name: face.name, parts })} name={face.chinese === true ? face.name : null} />
                </span>
              ) : null}
            </div>,
            document.body,
          )
        : null}
    </>
  );
}

/** R8519002: a cast's place among its caster's, "3/16", or "#3" where how many there will be is not known. */
function ShowcaseOrdinal({ ordinal, total }: { ordinal: number; total?: number | undefined }): ReactElement {
  return (
    <span className="showcase-ordinal" data-testid={showcaseTestid.ordinal} data-ordinal={ordinal} data-total={total}>
      {total === undefined ? `${MULTICAST_TEXT.ordinal}${formatNumber(ordinal)}` : `${formatNumber(ordinal)}/${formatNumber(total)}`}
    </span>
  );
}

function CastRibbon(): ReactElement {
  return (
    <span className="showcase-ribbon" data-testid={showcaseTestid.ribbon}>
      {t(CAST_ON_DRAW_TEXT.ribbon)}
    </span>
  );
}
