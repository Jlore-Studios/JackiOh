// The audio numbers' contract (audio/constants.ts, CLAUDE.md rule 9): every number another
// module or a test reads is named here, so a silent change to one is a contract change. Each value
// below is the shipped one; a mutant moving any of them fails here by name.

import { describe, expect, it } from "vitest";

import {
  AUDIO_FETCH_TIMEOUT_MS,
  AUDIO_SETTINGS_KEY,
  BANNED_RULES_WORDS,
  BANNED_WORDS_MAX_SHARE,
  BLOOD_BEAN_DEF_ID,
  CARD_EFFECT_DELAY_MS,
  CARD_HOOK_NAMES,
  CARD_HOOKS,
  CENSUS_SOUND_FLOOR,
  CENSUS_VOICE_CEILING,
  CHAOS_REVEAL_MAX,
  CLOCK_ALARM_BEAT_MS,
  CLOCK_ALARM_FROM_MS,
  CLOCK_ALARM_HIDDEN_LOOKAHEAD_MS,
  CLOCK_ALARM_LATE_MS,
  CLOCK_ALARM_LOOKAHEAD_MS,
  CLOCK_ALARM_SHARP_FROM_MS,
  DEATH_VOICE_DELAY_MS,
  EFFECT_PITCH_JITTER,
  EFFECT_SEQUENCE_GAP_MS,
  FLUSH_GAP_MS,
  FLUSH_MAX_SFX,
  GAIN_SMOOTHING_S,
  GOLD_BURST_DELAY_MS,
  HIDDEN_DEF_ID,
  HINDER_DEF_ID,
  IMPACT_AMOUNT_CAP,
  IMPACT_HEADROOM,
  LANE_PAN_MAX,
  LOG_LIMIT,
  MUSIC_BAR_WAIT_MAX_S,
  MUSIC_BUDGET_BYTES,
  MUSIC_BYTES_MAX,
  MUSIC_DECODED_MAX,
  MUSIC_DUCK_ATTACK_TC_S,
  MUSIC_DUCK_GAIN,
  MUSIC_DUCK_RELEASE_TC_S,
  MUSIC_DUCK_SFX,
  MUSIC_FADE_S,
  MUSIC_FOCUS_TC_S,
  MUSIC_HANDOFF_FADE_S,
  MUSIC_LEAD_S,
  MUSIC_LOW_HEALTH_FRACTION,
  MUSIC_RETRY_FIRST_MS,
  MUSIC_RETRY_MAX,
  MUSIC_OPEN_LOWPASS_HZ,
  MUSIC_OPPONENT_GAIN,
  MUSIC_OPPONENT_LOWPASS_HZ,
  MUSIC_ROTATION_KEY,
  MUSIC_STATIONS,
  MUSIC_TURN_TC_S,
  NEXT_REFRESH_MODIFIER_ID,
  PAIR_OFFSET_MS,
  PICKUP_MIN_GAP_MS,
  PLAY_IMPACT_DELAY_MS,
  PLAY_IMPACT_OPPONENT_GAIN,
  PLAY_STACK_MAX,
  QUIET_SFX_GAIN,
  RAPID_SFX,
  RECURRING_HOOKS,
  REVERB_CHANNELS,
  REVERB_DECAY_POWER,
  REVERB_SECONDS,
  REVERB_SEED,
  REVERB_SFX_SEND,
  REVERB_VOICE_SEND,
  RIFFLE_SOUND_DELAY_MS,
  SCHEDULED_SFX,
  SOUND_TABLES_GZIP_BUDGET_BYTES,
  SFX_MAX_VOICES,
  SFX_RETRIGGER_MS,
  SFX_VOICE_DUCK_GAIN,
  STING_DELAY_MS,
  TRIGGER_LINE_CHANCE,
  UI_HOVER_THROTTLE_MS,
  VOICE_BUDGET_BYTES,
  VOICE_DECODED_MAX,
  VOICE_DELAY_MS,
  VOICE_FADE_S,
  VOICE_FILE_MAX_MS,
  VOICE_LATE_MS,
  VOICE_MAX_WORDS,
  VOICE_NEW_LINE_MAX_WORDS,
  VOICE_PREVIEW_DEF_ID,
  VOICE_PREFETCH_CONCURRENCY,
  VOICE_PREFETCH_DELAY_MS,
  VOICE_PREFETCH_MAX_BYTES,
  VOICE_PRELOAD_MAX,
  VOICE_PRIORITY,
  VOICE_QUEUE_MAX,
  VOICE_QUEUE_WAIT_MS,
  VOICE_SPEECH_MAX_MS,
  VOICE_TRIM_LEAD_S,
  VOICE_TRIM_TAIL_S,
  VOICE_TRIM_THRESHOLD,
} from "./constants.ts";

describe("audio constants", () => {
  it("names the card hooks in card-audio.json5 order, with the kinds each may carry", () => {
    expect(CARD_HOOK_NAMES).toEqual([
      "play",
      "attack",
      "death",
      "cast",
      "trigger",
      "startOfTurn",
      "endOfTurn",
      "whenever",
      "activate",
      "hurt",
      "hit",
      "onPlayHook",
      "whenAttacks",
      "afterAttack",
      "afterAttacked",
      "allyAttacked",
      "allyAttack",
      "startOfGame",
      "entersHand",
      "delayed",
    ]);
    expect(CARD_HOOKS.play).toEqual({ kinds: ["unit"] });
    expect(CARD_HOOKS.attack).toEqual({ kinds: ["unit"] });
    expect(CARD_HOOKS.death).toEqual({ kinds: ["unit"] });
    expect(CARD_HOOKS.cast).toEqual({ kinds: ["spell", "trap"] });
    expect(CARD_HOOKS.trigger).toEqual({ kinds: ["spell", "trap", "unit"] });
    // R5188000: the recurring hooks, a Unit's hurt alone kept to Units.
    for (const hook of ["startOfTurn", "endOfTurn", "whenever", "activate", "hit"] as const) {
      expect(CARD_HOOKS[hook], hook).toEqual({ kinds: ["unit", "spell", "trap"] });
    }
    expect(CARD_HOOKS.hurt).toEqual({ kinds: ["unit"] });
  });

  it("R5189001 names the nine marked hooks after R5188000's, recurring, Unit-only where only a Unit attacks or is attacked, four words each", () => {
    const marked = ["onPlayHook", "whenAttacks", "afterAttack", "afterAttacked", "allyAttacked", "allyAttack", "startOfGame", "entersHand", "delayed"] as const;
    expect(CARD_HOOK_NAMES.slice(CARD_HOOK_NAMES.indexOf("hit") + 1)).toEqual(marked);
    for (const hook of marked) {
      expect(RECURRING_HOOKS.has(hook), hook).toBe(true);
      expect(VOICE_MAX_WORDS[hook], hook).toBe(4);
      const unitOnly = hook === "whenAttacks" || hook === "afterAttack" || hook === "afterAttacked";
      expect(CARD_HOOKS[hook], hook).toEqual({ kinds: unitOnly ? ["unit"] : ["unit", "spell", "trap"] });
    }
  });

  it("R5188000 pins the recurring rule's constants", () => {
    expect([...RECURRING_HOOKS].slice(0, 6)).toEqual(["startOfTurn", "endOfTurn", "whenever", "activate", "hurt", "hit"]);
    expect(TRIGGER_LINE_CHANCE).toBe(1 / 3);
    expect(EFFECT_SEQUENCE_GAP_MS).toBe(60);
    // R204's lowest: level with a summon's line, below every line that may cut in.
    expect(VOICE_PRIORITY.recurring).toBe(0);
    expect(Math.min(...Object.values(VOICE_PRIORITY))).toBe(VOICE_PRIORITY.recurring);
  });

  it("pins the store key, the log cap and the voice concurrency guards", () => {
    expect(AUDIO_SETTINGS_KEY).toBe("jackioh.audio.v1");
    expect(LOG_LIMIT).toBe(100);
    expect(SFX_MAX_VOICES).toBe(12);
    expect(SFX_RETRIGGER_MS).toBe(40);
    expect(VOICE_LATE_MS).toBe(600);
    expect(PLAY_STACK_MAX).toBe(8);
  });

  it("R655 ranks a pickup over every other line, and caps the queue behind the channel", () => {
    expect(VOICE_PRIORITY).toEqual({ recurring: 0, summon: 0, play: 1, react: 2, pickup: 3 });
    expect(VOICE_QUEUE_MAX).toBe(2);
    expect(VOICE_QUEUE_WAIT_MS).toBe(1500);
    expect(VOICE_FADE_S).toBe(0.04);
  });

  it("pins the trim window, the preview line and the preload caps", () => {
    expect(VOICE_TRIM_THRESHOLD).toBe(0.005);
    expect(VOICE_TRIM_LEAD_S).toBe(0.02);
    expect(VOICE_TRIM_TAIL_S).toBe(0.08);
    expect(VOICE_PREVIEW_DEF_ID).toBe("core-008");
    expect(VOICE_DECODED_MAX).toBe(32);
    expect(VOICE_PREFETCH_DELAY_MS).toBe(2000);
    expect(VOICE_PREFETCH_CONCURRENCY).toBe(2);
    expect(VOICE_PREFETCH_MAX_BYTES).toBe(4_000_000);
    expect(VOICE_SPEECH_MAX_MS).toBe(4000);
    expect(VOICE_PRELOAD_MAX).toBe(24);
  });

  it("pins the impact, delay and pairing numbers the cues read", () => {
    expect(IMPACT_AMOUNT_CAP).toBe(10);
    expect(IMPACT_HEADROOM).toBe(0.9);
    expect(GAIN_SMOOTHING_S).toBe(0.015);
    expect(VOICE_DELAY_MS).toBe(150);
    expect(DEATH_VOICE_DELAY_MS).toBe(120);
    expect(PAIR_OFFSET_MS).toBe(220);
    expect(CARD_EFFECT_DELAY_MS).toBe(200);
    expect(EFFECT_PITCH_JITTER).toBe(0.03);
    expect(PICKUP_MIN_GAP_MS).toBe(300);
  });

  it("pins the flush cap R3346000 raised for the cost impact", () => {
    expect(FLUSH_MAX_SFX).toBe(5);
    expect(FLUSH_GAP_MS).toBe(90);
    expect(UI_HOVER_THROTTLE_MS).toBe(80);
  });

  it("R5222002 pins the voice budget R501 caps and the per-hook word caps", () => {
    expect(VOICE_BUDGET_BYTES).toBe(37 * 1024 * 1024); // R5222002: 32 MiB until the Felinors vs Humans lines (R5188001)
    expect(VOICE_FILE_MAX_MS).toBe(4000);
    expect(VOICE_MAX_WORDS).toEqual({
      play: 8,
      attack: 4,
      death: 6,
      cast: 8,
      trigger: 8,
      startOfTurn: 4,
      endOfTurn: 4,
      whenever: 4,
      activate: 4,
      hurt: 4,
      hit: 4,
      onPlayHook: 4,
      whenAttacks: 4,
      afterAttack: 4,
      afterAttacked: 4,
      allyAttacked: 4,
      allyAttack: 4,
      startOfGame: 4,
      entersHand: 4,
      delayed: 4,
    });
  });

  it("R5188001 R5663000 R5677001 R7758001 R8144001 R9663170 R10371000 pins the new lines' word cap, the tables' gzip cap and the census's floors and ceilings", () => {
    expect(VOICE_NEW_LINE_MAX_WORDS).toBe(4);
    expect(SOUND_TABLES_GZIP_BUDGET_BYTES).toBe(26 * 8192); // R10371000: 25 × 8192 (R9663170) until the Jlore Jlards cards from the document; R9663170: 24 × 8192 (R8144001) until the Vainglorious+ entries; R8144001: 23 × 8192 (R7758001) until the release's rendered lines; R7758001: 22 × 8192 (R5677001) until Vainglorious's complete list; R5677001: 21 × 8192 (R5663000) until the Stinkyscape++ entries
    expect(CENSUS_SOUND_FLOOR).toEqual({ Token: 1, Common: 2, Rare: 3, Epic: 4, Legendary: 5, Mythic: 6 });
    expect(CENSUS_VOICE_CEILING).toEqual({ Token: 0, Common: 1, Rare: 1, Epic: 2, Legendary: 3, Mythic: 4 });
  });

  it("pins the def ids the web reaches no engine module for", () => {
    expect(HIDDEN_DEF_ID).toBe("hidden");
    expect(HINDER_DEF_ID).toBe("core-021");
    expect(BLOOD_BEAN_DEF_ID).toBe("core-027");
    expect(NEXT_REFRESH_MODIFIER_ID).toBe("nextTurnMana");
    expect(GOLD_BURST_DELAY_MS).toBe(280);
    expect(CHAOS_REVEAL_MAX).toBe(3);
  });

  it("R439 pins the turn clock alarm's schedule", () => {
    expect(CLOCK_ALARM_FROM_MS).toBe(30_000);
    expect(CLOCK_ALARM_SHARP_FROM_MS).toBe(10_000);
    expect(CLOCK_ALARM_BEAT_MS).toBe(1_000);
    expect(CLOCK_ALARM_LOOKAHEAD_MS).toBe(400);
    expect(CLOCK_ALARM_LATE_MS).toBe(250);
    expect(CLOCK_ALARM_HIDDEN_LOOKAHEAD_MS).toBe(1_000);
    expect(CLOCK_ALARM_HIDDEN_LOOKAHEAD_MS + CLOCK_ALARM_LATE_MS).toBeGreaterThanOrEqual(CLOCK_ALARM_BEAT_MS);
  });

  it("R631 pins the stations, the rotation key and the mix schedule", () => {
    expect(MUSIC_STATIONS).toEqual(["tavern", "edm", "lofi", "epic"]);
    expect(MUSIC_ROTATION_KEY).toBe("jackioh.music.rotation.v1");
    expect(MUSIC_FADE_S).toBe(1.5);
    expect(MUSIC_BAR_WAIT_MAX_S).toBe(3);
    expect(MUSIC_LEAD_S).toBe(0.05);
    expect(MUSIC_HANDOFF_FADE_S).toBe(0.05);
    expect(MUSIC_OPPONENT_LOWPASS_HZ).toBe(1400);
    expect(MUSIC_OPPONENT_GAIN).toBe(0.75);
    expect(MUSIC_OPEN_LOWPASS_HZ).toBe(20000);
    expect(MUSIC_TURN_TC_S).toBe(0.3);
    expect(MUSIC_DUCK_GAIN).toBe(0.6);
    expect(MUSIC_DUCK_ATTACK_TC_S).toBe(0.03);
    expect(MUSIC_DUCK_RELEASE_TC_S).toBe(0.25);
  });

  it("R2722000 keeps the entrance out of the duck set, and the taps in the rapid set", () => {
    expect(MUSIC_DUCK_SFX).toEqual(["trapSting", "victory", "defeat"]);
    expect(RAPID_SFX.has("sand")).toBe(true);
    expect(RAPID_SFX.has("tapWood")).toBe(true);
    expect(RAPID_SFX.has("tapNeon")).toBe(true);
    expect(RAPID_SFX.has("uiClick")).toBe(false);
    expect(SCHEDULED_SFX.has("starshipDock")).toBe(true);
    expect(SCHEDULED_SFX.has("sand")).toBe(false);
  });

  it("pins the riffle, quiet-cue, focus and low-health numbers", () => {
    expect(RIFFLE_SOUND_DELAY_MS).toBe(300);
    expect(QUIET_SFX_GAIN).toBe(0.35);
    expect(MUSIC_FOCUS_TC_S).toBe(0.15);
    expect(MUSIC_LOW_HEALTH_FRACTION).toBe(0.25);
    expect(MUSIC_DECODED_MAX).toBe(3);
    expect(MUSIC_BYTES_MAX).toBe(8);
    expect(MUSIC_BUDGET_BYTES).toBe(79 * 1024 * 1024); // R9997000: 77 until the newly rated tokens' intros; R9953002: 68 until Battlegrounds' own music; R9663172: 67 until the Vainglorious+ intros; R8016000: 66 until #162 to #196's intros (R8014000: 65 until #81-#96, R8015000: 64 until #97-#159, R8011000: 63 until #4-#44, R8017000: 62 until #209-#215, R8012000: 61 until #54-#80, R5677002: 60, R5222001: 54, R4596000: 51, R3572000: 49)
  });

  it("R9098000 pins the failed track's timed tries", () => {
    expect(MUSIC_RETRY_MAX).toBe(3);
    expect(MUSIC_RETRY_FIRST_MS).toBe(15_000);
    expect(MUSIC_RETRY_FIRST_MS).toBeGreaterThan(AUDIO_FETCH_TIMEOUT_MS);
  });

  it("pins the v0.2.X polish stings, pans and ducks", () => {
    expect(STING_DELAY_MS).toBe(40);
    expect(PLAY_IMPACT_DELAY_MS).toBe(0);
    expect(PLAY_IMPACT_OPPONENT_GAIN).toBe(0.6);
    expect(LANE_PAN_MAX).toBe(0.6);
    expect(SFX_VOICE_DUCK_GAIN).toBe(0.7);
  });

  it("pins the reverb recipe B57 measured", () => {
    expect(REVERB_SECONDS).toBe(1.1);
    expect(REVERB_DECAY_POWER).toBe(3);
    expect(REVERB_CHANNELS).toBe(2);
    expect(REVERB_SFX_SEND).toBe(0.3);
    expect(REVERB_VOICE_SEND).toBe(0.3);
    expect(REVERB_SEED).toBe(0x52564242);
  });

  it("bans rules vocabulary from voice lines, with the odd one standing (B34)", () => {
    expect(BANNED_RULES_WORDS).toContain("Taunt");
    expect(BANNED_RULES_WORDS).toContain("Embiggened");
    expect(BANNED_RULES_WORDS).toContain("mana");
    expect(BANNED_RULES_WORDS).not.toContain("hello");
    expect(BANNED_WORDS_MAX_SHARE).toBe(0.02);
  });
});
