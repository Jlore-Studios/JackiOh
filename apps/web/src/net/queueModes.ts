// The modes a player may pick for a queue, a private lobby or a challenge. Jlore Jlards is among them only where the
// server has it open (R10378000).

import { isQueueMode, type QueueMode } from "./api.ts";
import { useJlardsOpen } from "./jlardsOpen.ts";

export const QUEUE_MODES: readonly QueueMode[] = ["bo1", "bo3", "random", "jlards"];

const WITHOUT_JLARDS: readonly QueueMode[] = QUEUE_MODES.filter((mode) => mode !== "jlards");

/** What is offered to pick now. */
export function useOfferedModes(): readonly QueueMode[] {
  return useJlardsOpen() === true ? QUEUE_MODES : WITHOUT_JLARDS;
}

/** A remembered mode, or the first one while it is not offered. */
export function offeredMode(mode: QueueMode, offered: readonly QueueMode[]): QueueMode {
  return offered.includes(mode) ? mode : "bo1";
}

/** A mode a picker's value names. */
export function pickedMode(value: string): QueueMode | null {
  return isQueueMode(value) ? value : null;
}
