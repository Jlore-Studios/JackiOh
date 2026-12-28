// What one emote looks and sounds like once shown (issue §3, §4); session.ts decides whether it shows.

import type { EmojiEmoteId, EmoteId, PortraitId, VoiceEmoteId } from "@jackioh/shared";
import { isVoiceEmote } from "@jackioh/shared";

import type { SfxId, SoundSink } from "../audio/types.ts";
import { VOICE_PRIORITY } from "../audio/constants.ts";
import { soundTablesNow } from "../audio/soundTablesLoader.ts";
import type { CardAudioTable, VoiceManifest } from "../audio/types.ts";
import { emoteLineFor, emoteVoiceDef } from "../audio/voiceData.ts";
import {
  EMOTE_BUBBLE_MAX_MS,
  EMOTE_BUBBLE_MIN_MS,
  EMOTE_EMOJI_MS,
  FELINORS_ECHO_TAIL_MS,
  KOKORO_BASELINE_WPM,
  SAPI_BASELINE_WPM,
} from "./config.ts";

/** Every emoji id's sound on the effects channel: the issue's five (§4), MN03's fourteen (R1345), then the collected
 * twenty-four (R10041003). */
export const EMOJI_SFX: Record<EmojiEmoteId, SfxId> = {
  sob: "emoteSob",
  yawn: "emoteYawn",
  laugh: "emoteLaugh",
  angry: "emoteAngry",
  wahWah: "emoteWahWah",
  wave: "emoteWave",
  clap: "emoteClap",
  thumbsUp: "emoteThumbsUp",
  facepalm: "emoteFacepalm",
  shrug: "emoteShrug",
  thinking: "emoteThinking",
  heart: "emoteHeart",
  fire: "emoteFire",
  skull: "emoteSkull",
  sweat: "emoteSweat",
  cool: "emoteCool",
  gasp: "emoteGasp",
  salute: "emoteSalute",
  party: "emoteParty",
  popcorn: "emotePopcorn",
  coffee: "emoteCoffee",
  dice: "emoteDice",
  "mind-blown": "emoteMindBlown",
  clover: "emoteClover",
  melting: "emoteMelting",
  snail: "emoteSnail",
  "vanilla-nod": "emoteVanillaNod",
  "gary-wink": "emoteGaryWink",
  "timmy-dash": "emoteTimmyDash",
  "dfender-block": "emoteDfenderBlock",
  "shredder-beep": "emoteShredderBeep",
  crown: "emoteCrown",
  treasure: "emoteTreasure",
  "felinors-purr": "emoteFelinorsPurr",
  "silas-juggle": "emoteSilasJuggle",
  "fiender-pounce": "emoteFienderPounce",
  "wagtoggle-roar": "emoteWagtoggleRoar",
  "big-max-boom": "emoteBigMaxBoom",
  "tyrant-glare": "emoteTyrantGlare",
  "starship-launch": "emoteStarshipLaunch",
  "doomsayer-doom": "emoteDoomsayerDoom",
  "void-stare": "emoteVoidStare",
  "yilegpt-think": "emoteYilegptThink",
};

/**
 * A voice line's bubble hold (issue §3): its length plus Felinors' echoed tail, clamped. The length is
 * the voice manifest's `ms` (R5526000), else estimated, its words at its persona's pace.
 */
export function voiceBubbleMs(
  portrait: PortraitId,
  emote: VoiceEmoteId,
  table?: CardAudioTable,
  manifest: VoiceManifest | undefined = soundTablesNow()?.voiceManifest,
): number {
  const t = table ?? soundTablesNow()?.cardAudio;
  if (!t) return EMOTE_BUBBLE_MIN_MS;
  const line = emoteLineFor(t, portrait, emote);
  if (line === null) return EMOTE_BUBBLE_MIN_MS;
  const recorded = manifest?.files[`${emoteVoiceDef(portrait)}-${emote}`]?.ms;
  const words = line.text.split(/\s+/).filter((word) => word.length > 0).length;
  const persona = line.persona;
  const wpm =
    persona.backend === "kokoro"
      ? KOKORO_BASELINE_WPM * persona.speed
      : persona.backend === "sapi"
        ? SAPI_BASELINE_WPM * (persona.rate / 100)
        : persona.rate;
  const spokenMs = recorded ?? (wpm > 0 ? (words / wpm) * 60_000 : EMOTE_BUBBLE_MIN_MS);
  const echoMs = portrait === "felinors" ? FELINORS_ECHO_TAIL_MS : 0;
  return Math.min(EMOTE_BUBBLE_MAX_MS, Math.max(EMOTE_BUBBLE_MIN_MS, Math.round(spokenMs + echoMs)));
}

/** Null when the voice table can't resolve it. */
export function voiceBubbleText(portrait: PortraitId, emote: VoiceEmoteId, table?: CardAudioTable): string | null {
  const t = table ?? soundTablesNow()?.cardAudio;
  if (!t) return null;
  return emoteLineFor(t, portrait, emote)?.text ?? null;
}

/** What an emote shows: voice lines' bubble, emoji's sticker and their spans. */
export function emoteShowInfo(
  portrait: PortraitId,
  emote: EmoteId,
  table?: CardAudioTable,
): { text: string | null; holdMs: number } {
  if (!isVoiceEmote(emote)) return { text: null, holdMs: EMOTE_EMOJI_MS };
  return {
    text: voiceBubbleText(portrait, emote, table),
    holdMs: voiceBubbleMs(portrait, emote, table),
  };
}

/**
 * Plays a shown emote: a voice line at react priority, cutting in on a card line the way R204's death
 * line does, or an emoji's synth on the effects channel. Callers gate muting.
 */
export function playEmote(engine: SoundSink, portrait: PortraitId, emote: EmoteId): void {
  if (isVoiceEmote(emote)) {
    engine.playVoice(emoteVoiceDef(portrait), emote, 0, VOICE_PRIORITY.react);
  } else {
    engine.playSfx(EMOJI_SFX[emote]);
  }
}
