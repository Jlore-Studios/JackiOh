// The practice start config that plays a lesson (§9.10, R291). The worker plays the lesson's own decks with
// `AI_TUTORIAL` (R290) and `TUTORIAL_HUMAN` (R1705005), ignoring `deck` and `difficulty`'s handicap, which
// carry placeholders. The lesson's own seed and seat deal the same hands every time; `?seed=` never overrides them.

import { emoteHandField, pickedEmoteHand } from "../emotes/picked.ts";
import type { PracticeStartConfig } from "../practice/protocol.ts";
import type { TutorialLesson } from "./lessons.ts";

export function lessonStartConfig(lesson: TutorialLesson): PracticeStartConfig {
  return {
    seed: lesson.seed,
    difficulty: "easy",
    humanSeat: lesson.humanSeat,
    deck: { kind: "random" },
    lesson: lesson.id,
    // R10041000: as every game, with the picked hand of emotes.
    ...emoteHandField(pickedEmoteHand()),
  };
}
