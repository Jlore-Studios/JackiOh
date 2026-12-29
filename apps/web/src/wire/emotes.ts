// Shared emote and portrait wire contract (docs/v0.3.0/SURFACE.md §10.4; SPEC §9.4 D5, §9.5,
// §10.10, §10.11, R641–R645, R1340–R1345, R10041000–R10041003). These cosmetic values never reach `ActionBody`,
// `reduce`, replays, records or `PlayerView` (R643, R1342).
// The deck-checked roster (D5, R641), dealt hand (R1341) and rate limit (R643) must match at both
// separate deployables (§9.2): the hand's and the limit's numbers are the engine's config's,
// generated into `./engineConfig.ts` and re-exported here (CLAUDE.md rule 9). Practice personas
// are `jackioh-shared`'s, rolled through the module by `practice/emotes.ts` (R645, R5269000).

import { EMOTE_COOLDOWN_MS, EMOTE_WINDOW_MAX, EMOTE_WINDOW_MS } from "./engineConfig.ts";

/**
 * The pool (R1340, R643, R10041002): five portrait-specific voice lines, the nineteen emoji that are everybody's (with
 * the lines, MN03's twenty-four, all a deal draws from), then the emoji an account collects, each the account cosmetic
 * `emote-<id>` (`emotes/collected.ts`).
 */
export const VOICE_EMOTE_IDS = ["greetings", "wellPlayed", "oops", "thanks", "threaten"] as const;
export const DEALT_EMOJI_EMOTE_IDS = [
  "sob",
  "yawn",
  "laugh",
  "angry",
  "wahWah",
  "wave",
  "clap",
  "thumbsUp",
  "facepalm",
  "shrug",
  "thinking",
  "heart",
  "fire",
  "skull",
  "sweat",
  "cool",
  "gasp",
  "salute",
  "party",
] as const;
export const COLLECTED_EMOTE_IDS = [
  "popcorn",
  "coffee",
  "dice",
  "mind-blown",
  "clover",
  "melting",
  "snail",
  "vanilla-nod",
  "gary-wink",
  "timmy-dash",
  "dfender-block",
  "shredder-beep",
  "crown",
  "treasure",
  "felinors-purr",
  "silas-juggle",
  "fiender-pounce",
  "wagtoggle-roar",
  "big-max-boom",
  "tyrant-glare",
  "starship-launch",
  "doomsayer-doom",
  "void-stare",
  "yilegpt-think",
] as const;
export const EMOJI_EMOTE_IDS = [...DEALT_EMOJI_EMOTE_IDS, ...COLLECTED_EMOTE_IDS] as const;
export const EMOTE_IDS = [...VOICE_EMOTE_IDS, ...EMOJI_EMOTE_IDS] as const;

export type VoiceEmoteId = (typeof VOICE_EMOTE_IDS)[number];
export type CollectedEmoteId = (typeof COLLECTED_EMOTE_IDS)[number];
export type EmojiEmoteId = (typeof EMOJI_EMOTE_IDS)[number];
export type EmoteId = (typeof EMOTE_IDS)[number];

export function isEmoteId(value: unknown): value is EmoteId {
  return (EMOTE_IDS as readonly unknown[]).includes(value);
}

export function isVoiceEmote(emote: EmoteId): emote is VoiceEmoteId {
  return (VOICE_EMOTE_IDS as readonly string[]).includes(emote);
}

/** R10041002: whether an account must own `emote` to bring it; every other is everybody's. */
export function isCollectedEmote(emote: EmoteId): emote is CollectedEmoteId {
  return (COLLECTED_EMOTE_IDS as readonly string[]).includes(emote);
}

// The engine's `deal_emote_hand`, via `@jackioh/engine`'s `dealEmoteHand`, deals each seat's hand (R1341).

export { EMOTE_HAND_SIZE, EMOTE_HAND_VOICE } from "./engineConfig.ts";

export function handHolds(hand: readonly EmoteId[], emote: EmoteId): boolean {
  return hand.includes(emote);
}

// Hero portraits (R641).

/** R10040001: the portraits a random deal draws from, the first six; the ones added after them are never dealt. */
export const DEALT_PORTRAIT_IDS = ["vanilla", "gary", "timmy", "dfender", "felinors", "shredder"] as const;
/** A saved deck's `null` portrait is the account's favorite, else `vanilla` (R641, R10040000). */
export const PORTRAIT_IDS = [
  ...DEALT_PORTRAIT_IDS,
  "silas",
  "zoomerbin",
  "drakebreeder",
  "jazakus",
  "jlease",
  "pancake",
  "zephrys",
  "freshjack",
  "yates",
  "wagtoggle",
  "ky",
  "yile",
] as const;
export type PortraitId = (typeof PORTRAIT_IDS)[number];

export const DEFAULT_PORTRAIT: PortraitId = "vanilla";

export function isPortraitId(value: unknown): value is PortraitId {
  return (PORTRAIT_IDS as readonly unknown[]).includes(value);
}

export function portraitOrDefault(portrait: string | null | undefined): PortraitId {
  return isPortraitId(portrait) ? portrait : DEFAULT_PORTRAIT;
}

/** The roster: catalog lookup is by card name, never number; `flavour` guides `emote-<id>`'s voice and lines (`card-text.yaml`). */
export const PORTRAITS: Record<PortraitId, { cardName: string; flavour: string }> = {
  vanilla: { cardName: "Mr. Vanilla", flavour: "Flat, polite, unbothered" },
  gary: { cardName: "Gary the Gambler", flavour: "Fast-talking card sharp" },
  timmy: { cardName: "Tempo Timmy", flavour: "Hyper, rushed" },
  dfender: { cardName: "Big D-fender", flavour: "Low, steady bodyguard" },
  felinors: { cardName: "Duplicating Felinors", flavour: "Two cats talking at once" },
  shredder: { cardName: "Jlockeed Shredder-10", flavour: "Robot, all caps" },
  silas: { cardName: "Silly Silas", flavour: "Lanky dancer, always spinning" },
  zoomerbin: { cardName: "Zoomerbin Oomen", flavour: "All slang, no cap" },
  drakebreeder: { cardName: "Drake Breeder", flavour: "Warm farmhand with a hatchery" },
  jazakus: { cardName: "Jazakus", flavour: "Courtly brewer, dubious bottles" },
  jlease: { cardName: "J-lease J-Jungle EX-plorer", flavour: "Breathless explorer" },
  pancake: { cardName: "The Mother Pancake", flavour: "Diner mother, sweet and firm" },
  zephrys: { cardName: "Zephrys", flavour: "A genie choosing his words" },
  freshjack: { cardName: "xxFreshJack", flavour: "Streamer talking to chat" },
  yates: { cardName: "Yates", flavour: "A low growl, never hurried" },
  wagtoggle: { cardName: "King Wagtoggle", flavour: "A candle king, shrill and proud" },
  ky: { cardName: "KY's Private Tutor", flavour: "Dry, exact, disappointed" },
  yile: { cardName: "Yile, Acceleration Supremacist", flavour: "Clipped, already leaving" },
};

export function pickPortrait(rng: () => number): PortraitId {
  const index = Math.min(DEALT_PORTRAIT_IDS.length - 1, Math.floor(rng() * DEALT_PORTRAIT_IDS.length));
  return DEALT_PORTRAIT_IDS[index] ?? DEFAULT_PORTRAIT;
}

// Shared client/server rate limit (R643).

export { EMOTE_COOLDOWN_MS, EMOTE_WINDOW_MAX, EMOTE_WINDOW_MS };

export type EmoteGate =
  | { ok: true; sentAt: readonly number[] }
  | { ok: false; retryAfterMs: number; sentAt: readonly number[] };

/** A rate limit's three numbers (R643): the engine's `EmoteLimits`. A watcher's are the server's own (R2990002). */
export type EmoteLimits = { readonly cooldownMs: number; readonly windowMs: number; readonly windowMax: number };

/** A seat's limit (R643), the engine config's three numbers: the engine's `SEAT_EMOTE_LIMITS`. */
export const SEAT_EMOTE_LIMITS: EmoteLimits = {
  cooldownMs: EMOTE_COOLDOWN_MS,
  windowMs: EMOTE_WINDOW_MS,
  windowMax: EMOTE_WINDOW_MAX,
};

/**
 * Shared pure gate (R643): returns a window-pruned history so client and server cannot disagree.
 * `limits` is a seat's unless handed another, as the engine's `emote_gate_within` takes (R2990002).
 */
export function emoteGate(sentAt: readonly number[], now: number, limits: EmoteLimits = SEAT_EMOTE_LIMITS): EmoteGate {
  const kept = sentAt.filter((at) => now - at < limits.windowMs);
  // With nothing kept there is no cooldown to wait out.
  const last = kept[kept.length - 1] ?? Number.NEGATIVE_INFINITY;
  if (now - last < limits.cooldownMs) {
    return { ok: false, retryAfterMs: limits.cooldownMs - (now - last), sentAt: kept };
  }
  if (kept.length >= limits.windowMax) {
    return { ok: false, retryAfterMs: limits.windowMs - (now - (kept[0] ?? now)), sentAt: kept };
  }
  return { ok: true, sentAt: kept };
}
