// `game/Clock.tsx`'s hook for the last 30 seconds (R439, R506, R4562000, R268; clockAlarm.ts schedules):
// `own` for the viewer's running clock, `hidden` so a throttled repaint schedules a second ahead. Never throws.

import { useEffect, useRef } from "react";

import { CLOCK_ALARM_IDLE, stepClockAlarm, type ClockAlarmMemory } from "./clockAlarm.ts";
import { useBoardScope } from "./boardScope.ts";
import { getAudioEngine } from "./engine.ts";
import { readAudioSettings } from "./settings.ts";

export function useTurnClockAlarm(remainingMs: number | null, own: boolean, hidden: boolean = false): void {
  const memory = useRef<ClockAlarmMemory>(CLOCK_ALARM_IDLE);
  // R5633000: the board's scope, so a leaving board cuts its beat; else the engine.
  const scope = useBoardScope();
  const sink = scope ?? getAudioEngine();
  useEffect(() => {
    try {
      memory.current = stepClockAlarm(sink, readAudioSettings(), memory.current, remainingMs, own, hidden);
    } catch {
      // Sound is never a rule: a failure drops the beat and keeps the clock.
    }
  }, [sink, remainingMs, own, hidden]);
}
