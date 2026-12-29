// What a mode decides about its board's spoken lines (#9967): `useGameAudio` asks whoever stands in the context. With
// none, a board speaks as R204 and R655 say.

import { createContext } from "react";

import type { GameEvent } from "@jackioh/shared";

import type { PlayableLineKind, SoundCue, SoundSink, VoicePriority } from "./types.ts";

export type BoardLine = { defId: string; line: PlayableLineKind; delayMs: number; priority: VoicePriority };

export type BoardLines = {
  /** A new view is on the board, for `ms` at most. */
  onView(ms: number | undefined): void;
  /** What the readable `attacker`'s blow adds to its row's sounds, as it starts. */
  onAttack(event: GameEvent, attacker: string): readonly SoundCue[];
  /** Says `line` on `out`, now or in a moment, or lets it go. True when it was taken. */
  speak(out: SoundSink, line: BoardLine): boolean;
};

export const BoardLinesContext = createContext<BoardLines | null>(null);
