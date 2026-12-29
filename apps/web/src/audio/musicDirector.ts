// The music director (SPEC §10.11, R631; musicPlan.ts) follows one board, the viewer's screen (R203),
// switching stations at readable cards' R204 moments; a hidden card counts as it reveals (R2722002). No
// themes (R822000): a Legendary's or Mythic's intro (R1350) is its music; R1351 stops it on result,
// hand-over, dynamic off or exit. R3332002: off or at zero its opening stings; R9799000: end, hand-over cut it.

import type { GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { HERO_HEALTH } from "@jackioh/engine/config";

import { firstReveal, isFaceDownSet } from "../game/entrance.ts";
import { seatOutcome } from "../game/outcome.ts";
import { HIDDEN_DEF_ID, MUSIC_LOW_HEALTH_FRACTION } from "./constants.ts";
import type { MusicRequest } from "./music.ts";
import { RESULT_TRACKS, dangerTrack, nextRotation, startTrack } from "./musicData.ts";
import { chooseMusic, type MusicMoment } from "./musicPlan.ts";
import { readAudioSettings, subscribeAudioSettings } from "./settings.ts";
import { onSoundTablesLoaded, soundTablesNow } from "./soundTablesLoader.ts";
import type { AudioSettings, CardAudioTable, MusicCardEntry, MusicManifest, MusicStation } from "./types.ts";
import { entryFor } from "./voiceData.ts";

const EMPTY_CARDS: Readonly<Record<string, MusicCardEntry>> = {};
const EMPTY_LINES: CardAudioTable = { voices: {}, effects: {}, cards: {}, emotes: {} };

/** Where the director's choices go: the scene, which plays them while this board holds the music. */
export type MusicSink = {
  request(request: MusicRequest): void;
  resetResume(): void;
  preload(ids: readonly string[]): void;
  /** R1350: a card's intro, on top of the music. */
  playIntro(id: string): void;
  /** R3332002: a card's intro cut to its opening, the card's sting, on the effects bus. */
  playSting(id: string): void;
  /** The sting playing, or loading, is cut: the board leaving (R3332002), end or hand-over (R9799000). */
  stopSting(): void;
  /** R1351: the intro playing is cut short. */
  stopIntro(): void;
  /** R1350: intros the viewer may soon play, fetched ahead. */
  preloadIntros(ids: readonly string[]): void;
};

export type MusicDirector = {
  /** Every newest view (Game's props.view). */
  onView(view: PlayerView): void;
  /** The runner is idle: the newest view is what the board shows. */
  settle(): void;
  /** An event the sound director has just resolved, against the view it was planned on. */
  onEvent(event: GameEvent, view: PlayerView): void;
  dispose(): void;
};

export type MusicDirectorOptions = {
  sink: MusicSink;
  manifest?: MusicManifest;
  cards?: Readonly<Record<string, MusicCardEntry>>;
  lines?: CardAudioTable;
  settings?: () => AudioSettings;
  subscribeSettings?: (listener: (s: AudioSettings) => void) => () => void;
  /** The rotation the match whose first view this is uses (default: `rotationFor`). */
  rotation?: (first: PlayerView) => number;
  /** R4606000: one per match; remounts under it share the rotation and skip the reset and sting. */
  musicKey?: object;
};

export const LOW_HEALTH_AT = Math.floor(HERO_HEALTH * MUSIC_LOW_HEALTH_FRACTION);

const rotations = new WeakMap<PlayerView, number>();

/** The device's counter, moved once per match; a StrictMode double mount on one first view reuses it. */
export function rotationFor(first: PlayerView): number {
  const known = rotations.get(first);
  if (known !== undefined) return known;
  const n = nextRotation();
  rotations.set(first, n);
  return n;
}

const keyRotations = new WeakMap<object, number>();
const startedMusicKeys = new WeakSet<object>();

/** R4606000: the counter, moved once per match key; remounts (a replay step, a portal flip) reuse it. */
export function rotationForKey(key: object): number {
  const known = keyRotations.get(key);
  if (known !== undefined) return known;
  const n = nextRotation();
  keyRotations.set(key, n);
  return n;
}

/** The card a cast names and its caster at R204's moments; a trap or (R2722002) Cloaked card's at its firing. */
function castOf(event: GameEvent, lines: CardAudioTable, fired: Set<string>): { defId: string; player: PlayerId } | null {
  if (event.type === "cardPlayed") {
    // A face-down set is cast when it fires; R2722002: so is a Cloaked card's (`formerId` or sentinel).
    if (isFaceDownSet(event)) return null;
    return entryFor(lines, event.defId)?.kind === "trap" ? null : { defId: event.defId, player: event.player };
  }
  if (event.type === "trapFired") {
    // R2657001: a Field Trap firing `again` reveals nothing.
    if (!firstReveal(event) || fired.has(event.instanceId)) return null;
    fired.add(event.instanceId);
    return { defId: event.defId, player: event.controller };
  }
  return null;
}

/** R1350: a readable Unit put onto a units row without a play (token, copy, Recruit, Reborn), voiced per R204. */
function arrivalOf(event: GameEvent, playedUnits: ReadonlySet<string>): string | null {
  if (event.type !== "summoned" || event.row !== "units" || event.defId === HIDDEN_DEF_ID) return null;
  return playedUnits.has(event.instanceId) ? null : event.defId;
}

export function createMusicDirector(options: MusicDirectorOptions): MusicDirector {
  const { sink } = options;
  const getManifest = (): MusicManifest | undefined => options.manifest ?? soundTablesNow()?.musicManifest;
  const getCards = (): Readonly<Record<string, MusicCardEntry>> => options.cards ?? soundTablesNow()?.musicCards ?? EMPTY_CARDS;
  const getLines = (): CardAudioTable => options.lines ?? soundTablesNow()?.cardAudio ?? EMPTY_LINES;
  const settings = options.settings ?? readAudioSettings;
  const subscribeSettings = options.subscribeSettings ?? subscribeAudioSettings;
  const key = options.musicKey;
  const rotationOf = options.rotation ?? (key !== undefined ? () => rotationForKey(key) : rotationFor);

  let viewer: PlayerId | null = null;
  let latest: PlayerView | null = null;
  let rotation = 0;
  const stations = new Map<PlayerId, MusicStation>();
  const fired = new Set<string>();
  /** R1350: the Units whose own play was heard, so their `summoned` opens nothing again (R204). */
  const playedUnits = new Set<string>();
  const preloaded = new Set<string>();
  let lowHealth = false;
  let opponentTurn = false;
  let result: MusicMoment["result"] = null;
  let intro: string | null = null;
  let disposed = false;

  function station(): MusicStation {
    const own = settings().station;
    if (!settings().dynamicMusic || viewer === null) return own;
    return stations.get(viewer) ?? own;
  }

  function push(): void {
    if (disposed || viewer === null) return;
    // #4158: ask nothing until the music manifest loads; keep the opening sting for then.
    const manifest = getManifest();
    if (manifest === undefined) return;
    const dynamic = settings().dynamicMusic;
    if (!dynamic) sink.stopIntro();
    const choice = chooseMusic({ station: station(), rotation, dynamic, result, lowHealth, opponentTurn }, manifest);
    sink.request({ track: choice.track, intro, opponentTurn: choice.opponentTurn });
    intro = null;
  }

  function read(view: PlayerView): void {
    viewer = view.viewer;
    lowHealth = view.you.hero.health > 0 && view.you.hero.health <= LOW_HEALTH_AT;
    const inPlay = view.phase === "start" || view.phase === "main" || view.phase === "end";
    opponentTurn = inPlay && view.active !== view.viewer;
    // R1843004: as the game ended for this seat, so the other player's `fled` plays the draw.
    // R8352001: a submitted puzzle has no winner, so the match's music goes on.
    const ended = view.result !== null && view.result.reason !== "puzzle-submitted" ? view.result : null;
    const outcome = ended === null ? null : seatOutcome(ended.winner, ended.reason, view.viewer);
    result = outcome === null ? null : outcome === "draw" ? "draw" : outcome === "win" ? "victory" : "defeat";
    if (result !== null) {
      sink.stopIntro();
      sink.stopSting();
    }
  }

  /** R1350: the viewer's hand's intros, fetched ahead once; R3332002: also with dynamic music off (stings). */
  function preloadHand(view: PlayerView): void {
    if (!Array.isArray(view.you.hand)) return;
    const ids: string[] = [];
    const cards = getCards();
    for (const card of view.you.hand) {
      const id = cards[card.defId]?.intro;
      if (id === undefined || preloaded.has(id)) continue;
      preloaded.add(id);
      ids.push(id);
    }
    if (ids.length > 0) sink.preloadIntros(ids);
  }

  const unsubscribe = subscribeSettings(() => push());
  const unsubscribeTables = onSoundTablesLoaded(() => push());

  return {
    onView(view) {
      if (disposed) return;
      latest = view;
      if (viewer === null) {
        rotation = rotationOf(view);
        // R4606000: only the key's first mount resets resume points and asks for the sting.
        const fresh = key === undefined ? true : !startedMusicKeys.has(key);
        if (key !== undefined) startedMusicKeys.add(key);
        if (fresh) sink.resetResume();
        read(view);
        const s = station();
        if (fresh && settings().dynamicMusic && view.result === null && view.turn <= 1) intro = startTrack(s);
        push();
        // What this match may need next; the sting and the in-game track were just asked for.
        sink.preload([dangerTrack(s), ...Object.values(RESULT_TRACKS)]);
        return;
      }
      if (view.viewer !== viewer) {
        // A hotseat hand-over: the arriving seat's own music, at once, and nothing of the last seat's.
        sink.stopIntro();
        sink.stopSting();
        playedUnits.clear();
        read(view);
        push();
      }
    },

    settle() {
      if (disposed || latest === null) return;
      read(latest);
      push();
      preloadHand(latest);
    },

    onEvent(event, view) {
      if (disposed || viewer === null || view.viewer !== viewer) return;
      const lines = getLines();
      const cards = getCards();
      const cast = castOf(event, lines, fired);
      if (cast !== null && event.type === "cardPlayed" && entryFor(lines, cast.defId)?.kind === "unit") playedUnits.add(event.instanceId);
      // R1350: the intro first, so a station switch comes in under it. R3332002: where it will not
      // play (dynamic off, music at zero) its opening stings instead.
      const opens = cast?.defId ?? arrivalOf(event, playedUnits);
      const intro = opens === null ? undefined : cards[opens]?.intro;
      const { dynamicMusic, music } = settings();
      if (intro !== undefined) {
        if (dynamicMusic && music > 0) sink.playIntro(intro);
        else sink.playSting(intro);
      }
      if (!dynamicMusic) return;
      const switched = cast === null ? undefined : cards[cast.defId]?.station;
      if (cast === null || switched === undefined) return;
      stations.set(cast.player, switched);
      if (cast.player === viewer) sink.preload([dangerTrack(switched)]);
      push();
    },

    dispose() {
      if (disposed) return;
      disposed = true;
      sink.stopIntro();
      unsubscribe();
      unsubscribeTables();
    },
  };
}
