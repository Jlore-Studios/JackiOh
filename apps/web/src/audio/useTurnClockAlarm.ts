// The hook `game/Clock.tsx` calls for the viewer's own turn and prompt clocks' and shared mulligan countdown's last 30 seconds
// (R439, R506, R4562000, R268; clockAlarm.ts has the schedule). Clock passes the clock as it shows it
// on each repaint, `own` while it is the viewer's own clock and running, and `hidden` while the page
// is hidden, so a throttled repaint still schedules a full second ahead.
// It never throws: with no AudioContext (jsdom), or before the first gesture, it stays silent.

import { useEffect, useRef } from "react";

import { CLOCK_ALARM_IDLE, stepClockAlarm, type ClockAlarmMemory } from "./clockAlarm.ts";
import { useBoardScope } from "./boardScope.ts";
import { getAudioEngine } from "./engine.ts";
import { readAudioSettings } from "./settings.ts";

export function useTurnClockAlarm(remainingMs: number | null, own: boolean, hidden: boolean = false): void {
  const memory = useRef<ClockAlarmMemory>(CLOCK_ALARM_IDLE);
  // R5633000: the board's scope, so a board that leaves cuts the beat it booked; outside a board
  // (or a silent board's null) the engine, as before.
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
