// Test helper: an engine whose voice channel talks in real lengths by the rules of the page's own (audio/engine.ts), so
// a test may hear a whole fight. Its times are the fake timers'.

import { vi } from "vitest";

import { VOICE_FILE_MAX_MS, VOICE_PRIORITY } from "../../audio/constants.ts";
import { SOUND_TABLES } from "../../audio/soundTables.ts";
import { fakeAudioEngine, fakeScope, type FakeAudioEngine } from "../../audio/test/fakeAudio.ts";
import type { AudioScope, PlayableLineKind, SfxId } from "../../audio/types.ts";
import { voiceKey } from "../../audio/voiceData.ts";
import barRecordings from "../bartender/recordings.json";

const LENGTHS: Readonly<Record<string, { ms?: number }>> = { ...SOUND_TABLES.voiceManifest.files, ...barRecordings.files };

export type Heard = { defId: string; line: PlayableLineKind; priority: number; at: number; ends: number };

export type Talking = { engine: FakeAudioEngine; heard: Heard[]; sfx: SfxId[]; /** Lines that would have had to queue, or were spoken over an equal. */ overlaps: string[]; muted: boolean };

export function talkingEngine(): Talking {
  const listeners = new Set<() => void>();
  const tell = (): void => {
    for (const listener of [...listeners]) listener();
  };
  let speaker: { heard: Heard; owner: object; timer: ReturnType<typeof setTimeout> } | null = null;
  const stop = (): void => {
    if (speaker === null) return;
    clearTimeout(speaker.timer);
    speaker.heard.ends = performance.now();
    speaker = null;
  };
  const talking: Talking = {
    engine: fakeAudioEngine({
      speaking: vi.fn(() => speaker !== null),
      subscribeSpeaking: vi.fn((listener: () => void) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      }),
      scope: vi.fn(() => scope()),
    }),
    heard: [],
    sfx: [],
    overlaps: [],
    muted: false,
  };
  function scope(): AudioScope {
    const out = fakeScope();
    out.playSfx.mockImplementation((id) => {
      talking.sfx.push(id);
      return true;
    });
    out.playVoice.mockImplementation((defId, line, delayMs = 0, priority = VOICE_PRIORITY.play) => {
      if (talking.muted) return false;
      if (speaker !== null && priority <= speaker.heard.priority) talking.overlaps.push(`${defId} ${line} over ${speaker.heard.defId} ${speaker.heard.line}`);
      stop();
      const at = performance.now() + delayMs;
      const ms = LENGTHS[voiceKey(defId, line)]?.ms ?? VOICE_FILE_MAX_MS;
      const heard: Heard = { defId, line, priority, at, ends: at + ms };
      talking.heard.push(heard);
      const timer = setTimeout(() => {
        speaker = null;
        tell();
      }, delayMs + ms);
      speaker = { heard, owner: out, timer };
      tell();
      return true;
    });
    out.close.mockImplementation(() => {
      if (speaker?.owner !== out) return;
      stop();
      tell();
    });
    return out;
  }
  return talking;
}
