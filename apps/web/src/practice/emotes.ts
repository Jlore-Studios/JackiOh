// Practice's emote driver (R642–R645, R1341, R1344), all page side: the persona is presentation, not part of
// the AI's decisions (issue §6). A hand not picked (R10041000) is dealt from the game's seed (R1341)
// as a match deals it.

import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { ActionBody, EmoteId, GameEvent, PlayerId, PlayerView, PortraitId } from "@jackioh/shared";
import { opponentOf, pickPortrait } from "@jackioh/shared";

import { hashId, seededRandom } from "../cards/art/hash.ts";
import { newEventsSince } from "../game/animations.ts";
import { heroOfDeck, useFavoritePortrait } from "../emotes/favorite.ts";
import { dealEmoteHands } from "../emotes/deal.ts";
import { useEmotes, type EmotesApi } from "../emotes/useEmotes.ts";
import { useSetting } from "../settings/index.ts";
import { bots, practiceConstants } from "../wasm/index.ts";
import type { AiEmote } from "../wire/generated/AiEmote.ts";
import type { BotCall } from "../wire/generated/BotCall.ts";
import type { PersonaStream } from "../wire/generated/PersonaStream.ts";
import type { PracticeSnapshot, PracticeStartConfig } from "./protocol.ts";

/** R642: before seats are assigned. R10040000: the favorite is brought by a deck with no hero of its own, a dealt deck among them. */
function dealPortraits(config: PracticeStartConfig, favorite: PortraitId | null): { human: PortraitId; ai: PortraitId } {
  // The tutorial's rule is both `vanilla` (issue §1).
  if (config.lesson !== undefined) return { human: "vanilla", ai: "vanilla" };
  // R9486000: a Tower or Dungeon fight draws from its own seed, so a reload deals the same faces.
  const fight = config.run !== undefined || config.assault !== undefined;
  const draw = fight ? seededRandom(hashId(`portraits:${config.seed}`)) : Math.random;
  // The human's face is drawn first, so the enemy's is the same whatever replaces it.
  const dealt = config.deck.kind === "random" || config.deck.kind === "jlards" ? pickPortrait(draw) : null;
  const human = config.deck.kind === "saved" ? heroOfDeck(config.deck.portrait, favorite) : (favorite ?? dealt ?? "vanilla");
  return { human, ai: pickPortrait(draw) };
}

/**
 * R642, R3976000: the portraits `config` was dealt with (kept for its replay), else a fresh deal. R9486000:
 * `saved` is the portrait of the saved deck a Tower attempt carries (null where it picked none), and undefined for
 * any other deck. R10040000: `favorite` is the account's, which the tutorial never wears.
 */
export function practicePortraits(
  config: PracticeStartConfig,
  saved?: string | null,
  favorite: PortraitId | null = null,
): { p1: PortraitId; p2: PortraitId } {
  if (config.portraits !== undefined) return config.portraits;
  const dealt = dealPortraits(config, favorite);
  const human = saved === undefined ? dealt.human : heroOfDeck(saved, favorite);
  const { ai } = dealt;
  return config.humanSeat === "p1" ? { p1: human, p2: ai } : { p1: ai, p2: human };
}

/** R645, R5269000: held as the `jackioh-shared` module last handed it back. */
type EmotePersona = {
  onEvents: (fresh: readonly GameEvent[], prev: PlayerView | null, view: PlayerView, now: number) => AiEmote[];
  /** The AI cannot reply to a reply. */
  onPlayerEmote: (emote: EmoteId, now: number) => AiEmote[];
  onPlayerTurnLong: (view: PlayerView, now: number) => AiEmote[];
};

function personaAnswer(request: BotCall): { persona: PersonaStream; emotes: AiEmote[] } {
  const answer = bots(request);
  if (answer.answer !== "persona") throw new Error(`the persona's ${request.call} answered ${answer.answer}`);
  return answer;
}

/** R645: the tutorial is always Silent (issue §6); within the AI seat's hand (R1344), on its own stream (R5269000). */
function dealPersona(config: PracticeStartConfig, seat: PlayerId, hand: readonly EmoteId[]): EmotePersona {
  const seed = `practice-persona:${Math.random()}`;
  let stream = personaAnswer({ call: "dealPersona", seed, seat, hand: [...hand], lesson: config.lesson !== undefined }).persona;
  const roll = (request: BotCall): AiEmote[] => {
    const answer = personaAnswer(request);
    stream = answer.persona;
    return answer.emotes;
  };
  return {
    onEvents: (fresh, prev, view, now) =>
      roll({ call: "personaEvents", persona: stream, fresh: [...fresh], prev, view, now }),
    onPlayerEmote: (emote, now) => roll({ call: "personaPlayerEmote", persona: stream, emote, now }),
    onPlayerTurnLong: (view, now) => roll({ call: "personaTurnLong", persona: stream, view, now }),
  };
}

/** MD-D29, R1127: the player's sends; the persona's emotes stay cosmetic (R643) and never reach the game. */
export type PracticeEmotePort = {
  act(action: ActionBody): void;
};

/** Keyed to `config`'s identity: a new game is a new config object, and the controller hands `state.config` back verbatim. */
export function usePracticeEmotes(
  config: PracticeStartConfig | null,
  snapshot: PracticeSnapshot | null,
  aiSeat: PlayerId | null,
  port?: PracticeEmotePort | null,
): EmotesApi {
  const globalMuteEmotes = useSetting("muteOpponentEmotes");
  const favorite = useFavoritePortrait();
  const view = snapshot?.view ?? null;

  // Dealt once the AI seat is known (render-adjust), so the first painted board wears the portraits.
  const [deal, setDeal] = useState<{
    config: PracticeStartConfig;
    persona: EmotePersona;
    portraits: { p1: PortraitId; p2: PortraitId };
    hands: { p1: readonly EmoteId[]; p2: readonly EmoteId[] };
  } | null>(null);
  if (config !== null && aiSeat !== null && deal?.config !== config) {
    const portraits = practicePortraits(config, undefined, favorite);
    const dealt = dealEmoteHands(config.seed);
    // R10041000: the player's own seat brings the picked hand; the AI's is always dealt (R1344).
    const hands = config.emoteHand === undefined ? dealt : { ...dealt, [opponentOf(aiSeat)]: config.emoteHand };
    setDeal({
      config,
      persona: dealPersona(config, aiSeat, hands[aiSeat]),
      portraits,
      hands,
    });
  }
  // Synced in a layout effect, before any passive effect or timer reads them.
  const dealRef = useRef(deal);
  const configRef = useRef(config);
  useLayoutEffect(() => {
    dealRef.current = deal;
    configRef.current = config;
  });

  // Each timer is cleared when its deal or config changes or on unmount, and checks its game at fire time.
  const timers = useRef<number[]>([]);
  const emotesRef = useRef<EmotesApi | null>(null);
  const portRef = useRef(port);
  useLayoutEffect(() => {
    portRef.current = port;
  });
  const schedule = useCallback((intent: AiEmote, seat: PlayerId) => {
    const owner = dealRef.current;
    const timer = window.setTimeout(() => {
      const at = timers.current.indexOf(timer);
      if (at !== -1) timers.current.splice(at, 1);
      if (owner === null || dealRef.current !== owner) return;
      if (configRef.current !== owner.config) return;
      emotesRef.current?.receive(seat, intent.emote);
    }, intent.delayMs);
    timers.current.push(timer);
  }, []);
  useEffect(() => {
    // `schedule` mutates `held` in place, so this capture still clears what is pending.
    const held = timers.current;
    return () => {
      for (const timer of held) window.clearTimeout(timer);
      held.length = 0;
    };
  }, [deal, config]);

  // §6's replies answer the player; the module never replies to a reply.
  const onPlayerEmote = useCallback(
    (emote: EmoteId) => {
      // MD-D29, R1127: an action only while the view hears emotes.
      if (view?.emotesHeard === true) portRef.current?.act({ type: "emote", emote });
      const current = dealRef.current;
      if (current === null || current.config !== config) return;
      // R677: a Glitch swap moves the player off the dealt seat.
      const seat = opponentOf(view?.viewer ?? config?.humanSeat ?? "p1");
      for (const intent of current.persona.onPlayerEmote(emote, Date.now())) {
        schedule(intent, seat);
      }
    },
    [config, schedule, view],
  );

  const emotes = useEmotes({
    portraits: deal?.portraits ?? null,
    hands: deal?.hands ?? null,
    emit: onPlayerEmote,
    // R5633000: sound comes from the board's audio scope; null shows silently.
    engine: null,
    globalMute: globalMuteEmotes,
    you: view?.viewer ?? config?.humanSeat ?? "p1",
    match: config,
  });
  useLayoutEffect(() => {
    emotesRef.current = emotes;
  });

  // Each snapshot's new events run the table once (`newEventsSince`).
  const fed = useRef<{ config: PracticeStartConfig | null; prev: PlayerView | null }>({
    config: null,
    prev: null,
  });
  useEffect(() => {
    const current = dealRef.current;
    if (view === null || current === null || current.config !== config) {
      fed.current = { config, prev: null };
      return;
    }
    if (fed.current.prev === view) return;
    const prev = fed.current.config === config ? fed.current.prev : null;
    const fresh = prev === null ? [] : newEventsSince(prev.events, view.events);
    fed.current = { config, prev: view };
    const seat = opponentOf(view.viewer);
    for (const intent of current.persona.onEvents(fresh, prev, view, Date.now())) {
      schedule(intent, seat);
    }
  }, [view, config, schedule]);

  // §6's long-turn trigger; the persona's turn check makes a second arm harmless.
  const longTurn = useRef<{ config: PracticeStartConfig | null; turn: number; timer: number | null }>({
    config: null,
    turn: -1,
    timer: null,
  });
  const latestView = useRef(view);
  useLayoutEffect(() => {
    latestView.current = view;
  });
  useEffect(() => {
    const armed = longTurn.current;
    if (armed.timer !== null) {
      window.clearTimeout(armed.timer);
      armed.timer = null;
    }
    if (view === null || config === null || view.result !== null || view.active === undefined) {
      longTurn.current = { config, turn: -1, timer: null };
      return;
    }
    if (view.active !== view.viewer) {
      longTurn.current = { config, turn: view.turn, timer: null };
      return;
    }
    const timer = window.setTimeout(() => {
      const current = dealRef.current;
      const now = latestView.current;
      if (current === null || now === null) return;
      const seat = opponentOf(now.viewer);
      for (const intent of current.persona.onPlayerTurnLong(now, Date.now())) {
        schedule(intent, seat);
      }
    }, practiceConstants().AI_EMOTE.longTurnMs);
    longTurn.current = { config, turn: view.turn, timer };
    return () => window.clearTimeout(timer);
  }, [view, config, schedule]);

  return emotes;
}
