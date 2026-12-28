// The lines of a fight (R9967000): Units say their attack lines sometimes, and every line takes its turn on the floor.
// It hears of a blow as the board starts it, and knows no more of the fight than the board shows (R203).

import type { BoardLines } from "../../audio/boardLines.ts";
import { CARD_EFFECT_DELAY_MS, VOICE_FILE_MAX_MS, VOICE_PRIORITY, VOICE_QUEUE_WAIT_MS } from "../../audio/constants.ts";
import { soundTablesNow } from "../../audio/soundTablesLoader.ts";
import type { PlayableLineKind, SoundCue } from "../../audio/types.ts";
import type { VoiceFloor } from "../../audio/voiceFloor.ts";
import { hookFor, pickLine, voiceKey } from "../../audio/voiceData.ts";
import { bgConstants, bgContent } from "../content.ts";
import { endsFight } from "../playback.ts";
import { ATTACK_LINE_CHANCE, FLOOR, LINE_TRAIL_MS } from "./config.ts";
import type { LineDice } from "./lineDice.ts";

const NONE: readonly SoundCue[] = [];

/** How long a line lasts; the longest there is where its length is not known. */
function lengthOf(defId: string, line: PlayableLineKind): number {
  return soundTablesNow()?.voiceManifest.files[voiceKey(defId, line)]?.ms ?? VOICE_FILE_MAX_MS;
}

const isTopTier = (defId: string): boolean => {
  const top = bgConstants().tierMax;
  return Object.values(bgContent().units).some((unit) => unit !== undefined && unit.def === defId && unit.tier >= top);
};

export function createFightLines(floor: VoiceFloor, dice: LineDice, now: () => number = () => performance.now()): BoardLines {
  let stepEnds = Infinity;

  /** How long a line may still wait, `delayMs` from now its start, and end near the blow it is about. */
  const slack = (defId: string, line: PlayableLineKind, delayMs: number): number =>
    stepEnds + LINE_TRAIL_MS - now() - delayMs - lengthOf(defId, line);

  return {
    onView(ms) {
      // Whole ms, as the timer that ends the step counts them.
      stepEnds = ms === undefined ? Infinity : now() + Math.floor(ms);
    },

    onAttack(event, attacker) {
      const table = soundTablesNow()?.cardAudio;
      const line = table === undefined ? null : pickLine(table, attacker, "attack", dice.random);
      if (table === undefined || line === null) return NONE;
      const effect = hookFor(table, attacker, "attack")?.effect !== undefined;
      const delayMs = effect ? CARD_EFFECT_DELAY_MS : 0;
      const ending = endsFight(event);
      if (!ending && (!floor.open(FLOOR.card) || slack(attacker, line, delayMs) < 0)) return NONE;
      if (!dice.wants(attacker, ATTACK_LINE_CHANCE, ending ? "always" : isTopTier(attacker) ? "usually" : undefined)) return NONE;
      const priority = ending ? FLOOR.ending : FLOOR.card;
      const spoken: SoundCue = { kind: "voice", defId: attacker, line, delayMs, priority };
      return effect ? [{ kind: "effect", defId: attacker, hook: "attack", delayMs: 0, priority }, spoken] : [spoken];
    },

    speak(out, { defId, line, delayMs, priority }) {
      // A death answers a blow as a Trap does, but here the blow may be talking: it waits, and cuts nobody short.
      const claim = priority === VOICE_PRIORITY.react && line.startsWith("death") ? FLOOR.card : priority;
      const blow = line.startsWith("attack") && claim !== FLOOR.ending;
      const asked = now();
      floor.ask({
        priority: claim,
        waitMs: Math.min(VOICE_QUEUE_WAIT_MS, Math.max(0, slack(defId, line, delayMs))),
        speak: () => {
          const left = Math.max(0, delayMs - (now() - asked));
          // `onAttack` could not know what the board adds to the delay for a blow it shows with another event.
          if (blow && slack(defId, line, left) < 0) return false;
          const spoke = out.playVoice(defId, line, left, claim);
          if (spoke) dice.said(defId);
          return spoke;
        },
      });
      return true;
    },
  };
}
