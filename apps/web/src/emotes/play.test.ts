// What a shown emote sounds and reads like (play.ts, R644): a voice line cuts in the way R204's death
// line does; an emoji is a synthesized effect (R1345). The engine is a pair of spies.

import { beforeAll, describe, expect, it, vi } from "vitest";

import {
  EMOJI_EMOTE_IDS,
  PORTRAIT_IDS,
  VOICE_EMOTE_IDS,
  type EmojiEmoteId,
  type PortraitId,
} from "@jackioh/shared";

import { VOICE_PRIORITY } from "../audio/constants.ts";
import type { SfxId, SoundSink } from "../audio/types.ts";
import { CARD_AUDIO } from "../audio/soundTables.ts";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import { emoteVoiceDef } from "../audio/voiceData.ts";
import {
  EMOTE_BUBBLE_MAX_MS,
  EMOTE_BUBBLE_MIN_MS,
  EMOTE_EMOJI_MS,
  FELINORS_ECHO_TAIL_MS,
  KOKORO_BASELINE_WPM,
} from "./config.ts";
import {
  EMOJI_SFX,
  emoteShowInfo,
  playEmote,
  voiceBubbleMs,
  voiceBubbleText,
} from "./play.ts";

beforeAll(async () => {
  await loadSoundTables();
});

/** A SoundSink that records. */
function sink(): SoundSink & {
  playSfx: ReturnType<typeof vi.fn>;
  playVoice: ReturnType<typeof vi.fn>;
  playEffect: ReturnType<typeof vi.fn>;
} {
  return {
    playSfx: vi.fn(() => true),
    playVoice: vi.fn(() => true),
    playEffect: vi.fn(() => true),
  };
}

/** The issue §4 mapping, MN03's (R1345) and the collected (R10041003): each emoji's own recipe on the effects channel. */
const EMOJI_RECIPE: Record<EmojiEmoteId, SfxId> = {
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

describe("R644 the voice emotes", () => {
  it("R644 every VOICE_EMOTE_IDS id plays on the voice channel as emote-<portrait>, at react priority", () => {
    const engine = sink();

    for (const portrait of PORTRAIT_IDS) {
      for (const emote of VOICE_EMOTE_IDS) {
        playEmote(engine, portrait, emote);
      }
    }

    expect(engine.playVoice).toHaveBeenCalledTimes(PORTRAIT_IDS.length * VOICE_EMOTE_IDS.length);
    for (const portrait of PORTRAIT_IDS) {
      for (const emote of VOICE_EMOTE_IDS) {
        expect(engine.playVoice).toHaveBeenCalledWith(
          `emote-${portrait}`,
          emote,
          0,
          VOICE_PRIORITY.react,
        );
      }
    }
    expect(engine.playSfx).not.toHaveBeenCalled();
  });

  it("R644 a voice emote's bubble carries its portrait's own line text and holds its audible span", () => {
    for (const portrait of PORTRAIT_IDS) {
      const entry = CARD_AUDIO.emotes[portrait];
      if (entry === undefined) throw new Error(`card-audio.json5 has no emotes.${portrait}`);
      for (const emote of VOICE_EMOTE_IDS) {
        const text = voiceBubbleText(portrait, emote);
        expect(text, `${portrait}.${emote}`).toBe(entry[emote]);
        const info = emoteShowInfo(portrait, emote);
        expect(info.text, `${portrait}.${emote}`).toBe(entry[emote]);
        // §3's 2–4s: the line's words at its persona's rate, clamped.
        expect(info.holdMs, `${portrait}.${emote}`).toBe(voiceBubbleMs(portrait, emote));
        expect(info.holdMs, `${portrait}.${emote}`).toBeGreaterThanOrEqual(EMOTE_BUBBLE_MIN_MS);
        expect(info.holdMs, `${portrait}.${emote}`).toBeLessThanOrEqual(EMOTE_BUBBLE_MAX_MS);
      }
    }
  });

  it("R5526000 a voice emote's bubble holds its file's length from the voice manifest, and estimates a line it gives none", () => {
    const manifest = (files: Record<string, { hash: string; bytes: number; ms?: number }>) => ({ version: 1 as const, format: "m4af aac@22050 mono 32000", files });
    expect(voiceBubbleMs("gary", "thanks", CARD_AUDIO, manifest({ "emote-gary-thanks": { hash: "0", bytes: 1, ms: 3100 } }))).toBe(3100);
    expect(voiceBubbleMs("felinors", "oops", CARD_AUDIO, manifest({ "emote-felinors-oops": { hash: "0", bytes: 1, ms: 2500 } }))).toBe(
      2500 + FELINORS_ECHO_TAIL_MS,
    );
    expect(voiceBubbleMs("gary", "thanks", CARD_AUDIO, manifest({ "emote-gary-thanks": { hash: "0", bytes: 1, ms: 9000 } }))).toBe(EMOTE_BUBBLE_MAX_MS);

    // No length recorded: the line's words at Kokoro's baseline pace times the voice's speed, clamped.
    const persona = CARD_AUDIO.voices[CARD_AUDIO.emotes.gary?.persona ?? ""];
    const text = CARD_AUDIO.emotes.gary?.thanks ?? "";
    if (persona?.backend !== "kokoro") throw new Error("gary's emote voice should be a Kokoro one");
    const words = text.split(/\s+/).filter((word) => word.length > 0).length;
    const estimate = Math.round((words / (KOKORO_BASELINE_WPM * persona.speed)) * 60_000);
    expect(voiceBubbleMs("gary", "thanks", CARD_AUDIO, manifest({}))).toBe(
      Math.min(EMOTE_BUBBLE_MAX_MS, Math.max(EMOTE_BUBBLE_MIN_MS, estimate)),
    );
  });

  it("R644 a line the voice table cannot resolve shows no text and holds the bubble minimum", () => {
    const nobody = "nobody" as PortraitId;
    expect(emoteLineCheck(nobody)).toBeUndefined();
    expect(voiceBubbleText(nobody, "oops")).toBeNull();
    expect(voiceBubbleMs(nobody, "oops")).toBe(EMOTE_BUBBLE_MIN_MS);
    expect(emoteShowInfo(nobody, "oops")).toEqual({ text: null, holdMs: EMOTE_BUBBLE_MIN_MS });
  });
});

/** Read back what `play.ts` reads, so the fallback test states its premise. */
function emoteLineCheck(portrait: string): unknown {
  return CARD_AUDIO.emotes[portrait];
}

describe("R644 the emoji emotes", () => {
  it("R644 R1345 every EMOJI_EMOTE_IDS id plays its own synthesized effect on the effects channel", () => {
    const engine = sink();

    for (const emote of EMOJI_EMOTE_IDS) {
      playEmote(engine, "gary", emote);
    }

    expect(engine.playSfx).toHaveBeenCalledTimes(EMOJI_EMOTE_IDS.length);
    for (const emote of EMOJI_EMOTE_IDS) {
      expect(engine.playSfx).toHaveBeenCalledWith(EMOJI_RECIPE[emote]);
      expect(EMOJI_SFX[emote]).toBe(EMOJI_RECIPE[emote]);
    }
    expect(engine.playVoice).not.toHaveBeenCalled();
    // Each sticker its own sound: no two emoji share a recipe.
    expect(new Set(Object.values(EMOJI_SFX)).size).toBe(EMOJI_EMOTE_IDS.length);
  });

  it("R644 an emoji's show is the sticker's two seconds and no text — the same for every portrait", () => {
    for (const portrait of PORTRAIT_IDS) {
      for (const emote of EMOJI_EMOTE_IDS) {
        expect(emoteShowInfo(portrait, emote), `${portrait}.${emote}`).toEqual({
          text: null,
          holdMs: EMOTE_EMOJI_MS,
        });
      }
    }
    expect(EMOTE_EMOJI_MS).toBe(2000);
  });

  it("R644 playVoice is handed the emote-<portrait> defId the voice table resolves", () => {
    // The SoundSink receives the defId verbatim; voiceData's lineFor splits it back off the end.
    for (const portrait of PORTRAIT_IDS) {
      expect(emoteVoiceDef(portrait)).toBe(`emote-${portrait}`);
    }
  });
});
