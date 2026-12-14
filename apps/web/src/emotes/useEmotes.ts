// useEmotes: the React half of the emote session (R643, R644): re-rendering, expiry and sound
// (`playEmote`, on a shown emote only). A send outside the seat's hand is dropped before the
// gate, as the server's relay drops it (R1342); so is one while the route cannot send (R7097000).

import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";

import type { EmoteGate, EmoteId, PlayerId, PortraitId } from "@jackioh/shared";
import { DEFAULT_PORTRAIT, handHolds } from "@jackioh/shared";

import type { SoundSink } from "../audio/types.ts";
import { handFor, type EmoteHands } from "./hand.ts";
import { createEmoteSession, type EmoteSession, type EmoteShow } from "./session.ts";
import { emoteShowInfo, playEmote } from "./play.ts";

export type EmotesApi = {
  visible: (player: PlayerId) => EmoteShow | null;
  /**
   * The local seat's emote: shared-gate it, show + play on admit, then `emit` it; false is the silent drop.
   * While `canSend` is false it shows, plays and emits nothing and spends none of the limit (R7097000).
   */
  send: (player: PlayerId, emote: EmoteId) => boolean;
  /** An emote arrived from `player`: shows + plays unless that player is muted. */
  receive: (player: PlayerId, emote: EmoteId) => boolean;
  /** Mute `player`'s emotes for the rest of the match (their current show leaves too). */
  mute: (player: PlayerId) => void;
  muted: (player: PlayerId) => boolean;
  /** R7097000: false while the route's emit has nowhere to go (an online match's socket is not open); the menu greys. */
  canSend: boolean;
  /** The live limiter reading for `player` — the menu's grey-out. */
  gate: (player: PlayerId) => EmoteGate;
  portraitOf: (player: PlayerId) => PortraitId;
  handOf: (player: PlayerId) => readonly EmoteId[];
  /** Raw session, for tests and for drivers that schedule their own shows. */
  session: EmoteSession;
};

export function useEmotes(opts: {
  /** The portraits frame the match sent ({ p1, p2 }), or the route's own deal; null → vanilla. */
  portraits?: { p1: PortraitId; p2: PortraitId } | null;
  /**
   * R1341, R1342: each seat's emote hand — a match's frame gives the local seat's alone, hotseat
   * and practice deal both; a seat with none shows the default hand (R1343).
   */
  hands?: EmoteHands | null;
  /** Where an admitted local emote goes — `MatchClient.sendEmote`, the AI hook, or nothing. */
  emit?: (emote: EmoteId) => void;
  /**
   * R7097000: false while `emit` would be dropped (the match socket is down), so a pick shows and plays
   * nothing, as the opponent sees nothing. Omitted, true: practice, hotseat and the AI have no socket.
   */
  canSend?: boolean;
  /** The audio engine; null silences every emote (they still show). */
  engine?: SoundSink | null;
  /** The device setting (settings store): mutes every player that isn't `you`, live. */
  globalMute?: boolean;
  /** The seat `globalMute` spares: the local player. Hotseat passes the seat on move. */
  you?: PlayerId;
  /** The match this session belongs to, compared by identity: a new value starts a fresh session (R643). Omitted, one session per mount. */
  match?: unknown;
}): EmotesApi {
  const { portraits = null, hands = null, emit, canSend = true, engine = null, globalMute = false, you = "p1", match = undefined } = opts;
  // R643: the session belongs to `match`, compared by identity — a new match is a new game with a
  // fresh session, so the mutes, the shared limiter and any standing bubble never cross games.
  // Omitted, one session per mount. A new match swaps the session during render (React's "adjust
  // state when a prop changes"), so no render ever hands a consumer the last game's session.
  const [owned, setOwned] = useState(() => ({ match, session: createEmoteSession() }));
  if (owned.match !== match) setOwned({ match, session: createEmoteSession() });
  const session = owned.session;
  const [, bump] = useReducer((tick: number) => tick + 1, 0);
  const timers = useRef(new Map<PlayerId, number>());

  const portraitOf = useCallback(
    (player: PlayerId): PortraitId => portraits?.[player] ?? DEFAULT_PORTRAIT,
    [portraits],
  );
  const handOf = useCallback((player: PlayerId): readonly EmoteId[] => handFor(hands, player), [hands]);

  // Expiry: one timeout per player, keyed to its show. Replaced shows leave stale timers that
  // expire checks the key on, so nothing needs canceling except on unmount.
  const armExpiry = useCallback(
    (player: PlayerId, show: EmoteShow): void => {
      const existing = timers.current.get(player);
      if (existing !== undefined) window.clearTimeout(existing);
      const holdMs = Math.max(0, show.until - Date.now());
      timers.current.set(
        player,
        window.setTimeout(() => {
          session.expire(player, show.key);
        }, holdMs),
      );
    },
    [session],
  );
  useEffect(() => session.subscribe(bump), [session]);
  useEffect(() => {
    const held = timers.current;
    return () => {
      for (const timer of held.values()) window.clearTimeout(timer);
      held.clear();
    };
  }, []);

  const showAndPlay = useCallback(
    (player: PlayerId, emote: EmoteId): void => {
      const portrait = portraitOf(player);
      const show = session.visible(player);
      if (show !== null) armExpiry(player, { ...show, until: show.until });
      if (engine !== null) playEmote(engine, portrait, emote);
    },
    [armExpiry, engine, portraitOf, session],
  );

  const send = useCallback(
    (player: PlayerId, emote: EmoteId): boolean => {
      // R1342: before the gate, so a refused emote spends none of the limit.
      if (!handHolds(handOf(player), emote)) return false;
      // R7097000: likewise before the gate and before any show, so an offline pick is not a local-only reaction.
      if (!canSend) return false;
      const info = emoteShowInfo(portraitOf(player), emote);
      if (!session.send(player, emote, info.text, info.holdMs)) return false;
      showAndPlay(player, emote);
      emit?.(emote);
      return true;
    },
    [canSend, emit, handOf, portraitOf, session, showAndPlay],
  );

  const receive = useCallback(
    (player: PlayerId, emote: EmoteId): boolean => {
      const info = emoteShowInfo(portraitOf(player), emote);
      if (!session.receive(player, emote, info.text, info.holdMs)) return false;
      showAndPlay(player, emote);
      return true;
    },
    [portraitOf, session, showAndPlay],
  );

  const mute = useCallback(
    (player: PlayerId): void => {
      session.mute(player);
      const timer = timers.current.get(player);
      if (timer !== undefined) window.clearTimeout(timer);
      timers.current.delete(player);
    },
    [session],
  );

  // The device setting (issue §5) silences everyone but the local seat, a standing bubble included.
  // Off only stops muting NEW emotes; a menu mute lasts the match.
  useEffect(() => {
    if (!globalMute) return;
    for (const player of ["p1", "p2"] as const) {
      if (player !== you) session.mute(player);
    }
  }, [globalMute, session, you]);

  const gate = useCallback(
    (player: PlayerId) => session.gate(player),
    [session],
  );

  return useMemo(
    () => ({
      visible: (player: PlayerId) => session.visible(player),
      send,
      receive,
      mute,
      muted: (player: PlayerId) => session.muted(player),
      canSend,
      gate,
      portraitOf,
      handOf,
      session,
    }),
    [session, send, receive, mute, canSend, gate, portraitOf, handOf],
  );
}
