// Game's audio hook (SPEC §10.11): feeds the sound director and shares events with music (R631) and
// haptics (R669). ORDER MATTERS: call after `const runner = queue.current;` but before Game's layout
// effects, so cues are owed by the runner's first entry and a reduced-motion burst flushes with its own
// view. No AudioContext (jsdom) or sound failure is a no-op.

import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { PlayerView } from "@jackioh/shared";

import { landingOf, type AnimationQueue } from "../game/animations.ts";
import { slamTierFor } from "../game/slamResolver.ts";
import { CatalogContext, type CardLookup } from "../game/catalog.ts";
import type { CueCard } from "./cues.ts";
import { retainAppAudio } from "./appAudio.ts";
import { BoardLinesContext } from "./boardLines.ts";
import { exposeAudioDebug } from "./debug.ts";
import { sharedHaptics, type Haptics } from "../haptics/haptics.ts";
import { createSoundDirector, type SoundDirector } from "./director.ts";
import { getAudioEngine } from "./engine.ts";
import { VOICE_PRIORITY } from "./constants.ts";
import type { AudioScope, SoundSink } from "./types.ts";
import { createCrowdDirector, type CrowdDirector } from "./crowd.ts";
import { getMusicPlayer } from "./music.ts";
import { createMusicDirector, type MusicDirector } from "./musicDirector.ts";
import { enterGameMusic } from "./musicScene.ts";
import { useSoundTables } from "./soundTablesLoader.ts";
import { shownCardsOfView, voiceKeysForView } from "./voiceData.ts";

function quietly(run: () => void): void {
  try {
    run();
  } catch {
    // Sound is never a rule and never worth an error boundary: drop the cue, keep the game.
  }
}

/** Cue facts from the public base face, including printed token rarity (B2.5, R506). */
export function cueCard(lookup: CardLookup | null, defId: string): CueCard | undefined {
  const info = lookup?.(defId, false);
  if (info === undefined) return undefined;
  const card: CueCard = { type: info.type, tags: info.tags };
  if (info.rarity !== undefined) card.rarity = info.rarity;
  const printed = info.def?.printedRarity;
  if (printed !== undefined) card.printedRarity = printed;
  if (info.text !== "") card.text = info.text;
  return card;
}

/**
 * `viewMs`: the most the board gives a view (`Game`'s `maxViewMs`), for a mode's lines (`BoardLinesContext`).
 * R2095000: `silent` (the Duos teammate board) feeds no audio; the hook still runs, its effects return early.
 */
export function useGameAudio(
  runner: AnimationQueue,
  view: PlayerView,
  silent = false,
  musicKey?: object,
  viewMs?: number,
): AudioScope | null {
  const soundTables = useSoundTables();
  // Use a ref so the persistent director sees a catalog that arrives after it.
  const lookup = useContext(CatalogContext);
  const lookupRef = useRef(lookup);
  const viewRef = useRef(view);
  const tablesRef = useRef(soundTables);
  const boardLines = useContext(BoardLinesContext);
  const boardLinesRef = useRef(boardLines);
  useLayoutEffect(() => {
    boardLinesRef.current = boardLines;
    lookupRef.current = lookup;
    viewRef.current = view;
    tablesRef.current = soundTables;
  }, [lookup, view, soundTables, boardLines]);

  // The board's music director (R631), reached through this ref by the sound director.
  const musicRef = useRef<MusicDirector | null>(null);
  const crowdRef = useRef<CrowdDirector | null>(null);

  // Haptics (R669) hear each event when the singleton sound director resolves its cues.
  const [haptics] = useState<Haptics>(sharedHaptics);
  // R5633000: one scope per non-silent board, reached through a stable forwarder so `close()` on unmount
  // cuts what this board started. `??=` is the render-phase lazy init the hooks rules allow.
  const scopeRef = useRef<AudioScope | null>(null);
  const boardScope = silent ? null : (scopeRef.current ??= getAudioEngine().scope());
  const sinkRef = useRef<SoundSink | null>(null);
  sinkRef.current ??= {
    playSfx: (id, params, delayMs, options) => (scopeRef.current ?? getAudioEngine()).playSfx(id, params, delayMs, options),
    playVoice: (defId, line, delayMs, priority) => {
      const out = scopeRef.current ?? getAudioEngine();
      const lines = boardLinesRef.current;
      if (lines === null) return out.playVoice(defId, line, delayMs, priority);
      return lines.speak(out, { defId, line, delayMs: delayMs ?? 0, priority: priority ?? VOICE_PRIORITY.play });
    },
    playEffect: (defId, hook, delayMs) => (scopeRef.current ?? getAudioEngine()).playEffect(defId, hook, delayMs),
  };
  const sink = sinkRef.current;
  const directorRef = useRef<SoundDirector | null>(null);
  directorRef.current ??= createSoundDirector(
    sink,
    soundTables?.cardAudio,
    (defId) => cueCard(lookupRef.current, defId),
    (event, planned) => {
      quietly(() => musicRef.current?.onEvent(event, planned));
      quietly(() => haptics.onEvent(event, planned));
      if (event.type === "damage") quietly(() => crowdRef.current?.observeDamage(event.amount));
      // A Unit lands at the queue's newest-view slam tier, under a hit's same quiet period.
      const landing = landingOf(event);
      if (landing !== null) quietly(() => crowdRef.current?.observeSlam(slamTierFor(landing, viewRef.current, lookupRef.current)));
    },
    undefined,
    (event, attacker) => boardLinesRef.current?.onAttack(event, attacker) ?? [],
  );

  // R8890000: the crowd ends once the board has shown the result. Call after `onIdle()`, which may
  // flush the winning hit to the crowd; `viewRef`, since the runner's subscription outlives its view.
  const endCrowdIfOver = useCallback((): void => {
    if (viewRef.current.result !== null) crowdRef.current?.end();
  }, []);

  useLayoutEffect(() => {
    if (!silent) quietly(() => boardLinesRef.current?.onView(viewMs));
  }, [view, viewMs, silent]);

  // Every view, before Game's enqueue layout effect.
  useLayoutEffect(() => {
    if (silent) return undefined;
    const director = directorRef.current!;
    quietly(() => director.onView(view));
    quietly(() => musicRef.current?.onView(view));
  }, [view, silent]);

  // Keep engine and music busy during entries (B58), so the idle flush preempts preload/prefetch.
  useLayoutEffect(() => {
    if (silent) return undefined;
    const engine = getAudioEngine();
    const music = getMusicPlayer();
    const director = directorRef.current!;
    let last = runner.inFlight();
    quietly(() => engine.setBusy(last !== null));
    quietly(() => music.setBusy(last !== null));
    const stop = runner.subscribe(() => {
      const entry = runner.inFlight();
      if (entry !== null) {
        quietly(() => engine.setBusy(true));
        quietly(() => music.setBusy(true));
        if (entry !== last) quietly(() => director.onEntryStart(entry));
      } else {
        quietly(() => director.onIdle());
        quietly(() => musicRef.current?.settle());
        quietly(endCrowdIfOver);
        quietly(() => engine.setBusy(false));
        quietly(() => music.setBusy(false));
      }
      last = entry;
    });
    return () => {
      stop();
      quietly(() => engine.setBusy(false));
      quietly(() => music.setBusy(false));
    };
  }, [runner, silent, endCrowdIfOver]);

  // Cover a view for which the runner starts no entry.
  useEffect(() => {
    if (silent) return;
    if (runner.idle()) {
      const director = directorRef.current!;
      quietly(() => director.onIdle());
      quietly(() => musicRef.current?.settle());
      quietly(endCrowdIfOver);
    }
  }, [view, runner, silent, endCrowdIfOver]);

  // Keep app-level gesture unlock, UI ticks and debug handle for this component's lifetime.
  useEffect(() => {
    if (silent) return undefined;
    const engine = getAudioEngine();
    const removers = [retainAppAudio(), exposeAudioDebug(engine)];
    return () => {
      for (const remove of removers) remove();
    };
  }, [silent]);

  // Crowd audio belongs to this match, not menu audio; release it on route leave.
  useEffect(() => {
    if (silent) return undefined;
    const crowd = createCrowdDirector({ engine: getAudioEngine() });
    crowdRef.current = crowd;
    crowd.start();
    // R8890000: a board opened on a finished game has no idle left to end it: this runs after that effect.
    quietly(endCrowdIfOver);
    return () => {
      crowd.dispose();
      if (crowdRef.current === crowd) crowdRef.current = null;
    };
  }, [silent, endCrowdIfOver]);

  // Enter board music before the first draw, then return control to the menu on unmount.
  // R4606000: a new key is a new match even without a remount; a stable key never re-runs this.
  useLayoutEffect(() => {
    if (silent) return undefined;
    let leave: (() => void) | null = null;
    quietly(() => {
      const sink = enterGameMusic();
      leave = () => sink.leave();
      musicRef.current = createMusicDirector({ sink, musicKey });
      musicRef.current.onView(viewRef.current);
    });
    return () => {
      quietly(() => musicRef.current?.dispose());
      musicRef.current = null;
      quietly(() => leave?.());
    };
  }, [silent, musicKey]);

  // Busy bursts hold preloads until the context runs and the burst ends. R9521000: every view's cards reach
  // the sweep, a locked one's too; the tables arriving (the catalog with them) tells it their sets again.
  useEffect(() => {
    if (silent) return;
    quietly(() => getAudioEngine().showCards(boardLines === null ? shownCardsOfView(view) : { ...shownCardsOfView(view), unseen: false }));
    if (soundTables === null) return;
    quietly(() => {
      const engine = getAudioEngine();
      if (engine.state() === "running") engine.preloadVoices(voiceKeysForView(view, soundTables.cardAudio, boardLines !== null));
    });
  }, [view, soundTables, silent, boardLines]);

  // A view that arrived while locked preloads once the engine runs, with no second view change.
  useEffect(() => {
    if (silent) return undefined;
    const engine = getAudioEngine();
    return engine.subscribeState(() => {
      quietly(() => {
        if (engine.state() !== "running") return;
        const tables = tablesRef.current;
        if (tables === null) return;
        engine.preloadVoices(voiceKeysForView(viewRef.current, tables.cardAudio, boardLinesRef.current !== null));
      });
    });
  }, [silent]);

  // R5633000: a leaving board cuts what it started; re-run recreates after StrictMode's unmount.
  useEffect(() => {
    if (scopeRef.current === null && !silent) scopeRef.current = getAudioEngine().scope();
    return () => {
      scopeRef.current?.close();
      scopeRef.current = null;
    };
  }, [silent]);

  return boardScope;
}
