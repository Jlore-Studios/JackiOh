// useEmotes: the React half of the emote session (R643, R644): re-rendering, expiry and sound. A send
// outside the seat's hand is dropped before the gate, as the server's relay drops it (R1342); so is one
// while the route cannot send (R7097000).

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
   * Gate, show and play the local seat's emote, then `emit` it; false is the silent drop. While
   * `canSend` is false it does nothing and spends none of the limit (R7097000).
   */
  send: (player: PlayerId, emote: EmoteId) => boolean;
  /** Shows and plays unless `player` is muted. */
  receive: (player: PlayerId, emote: EmoteId) => boolean;
  /** For the rest of the match; their current show leaves too. */
  mute: (player: PlayerId) => void;
  muted: (player: PlayerId) => boolean;
  /** R7097000: false while the route's emit has nowhere to go (the match socket is not open). */
  canSend: boolean;
  /** The live limiter reading: the menu's grey-out. */
  gate: (player: PlayerId) => EmoteGate;
  portraitOf: (player: PlayerId) => PortraitId;
  handOf: (player: PlayerId) => readonly EmoteId[];
  /** For tests and drivers that schedule their own shows. */
  session: EmoteSession;
};

export function useEmotes(opts: {
  /** The portraits frame the match sent ({ p1, p2 }), or the route's own deal; null → vanilla. */
  portraits?: { p1: PortraitId; p2: PortraitId } | null;
  /** R1341, R1342: a match's frame gives the local seat's hand alone; a seat with none shows the default (R1343). */
  hands?: EmoteHands | null;
  /** `MatchClient.sendEmote`, the AI hook, or nothing. */
  emit?: (emote: EmoteId) => void;
  /** R7097000: false while `emit` would be dropped (socket down), so a pick does nothing. Omitted, true. */
  canSend?: boolean;
  /** Null silences every emote (they still show). */
  engine?: SoundSink | null;
  /** The device setting: mutes every player but `you`, live. */
  globalMute?: boolean;
  /** The local player. Hotseat passes the seat on move. */
  you?: PlayerId;
  /** Compared by identity: a new value starts a fresh session (R643). Omitted, one session per mount. */
  match?: unknown;
}): EmotesApi {
  const { portraits = null, hands = null, emit, canSend = true, engine = null, globalMute = false, you = "p1", match = undefined } = opts;
  // R643: a new `match` (by identity) gets a fresh session, so the mutes, the limiter and a standing
  // bubble never cross games. It swaps during render (React's "adjust state when a prop changes"), so no
  // render hands a consumer the last game's session.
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

  // One expiry timeout per player; expire checks the show's key, so stale timers need no canceling.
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
