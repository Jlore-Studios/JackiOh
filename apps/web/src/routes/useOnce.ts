import { useEffect, useEffectEvent, useRef } from "react";

/** `work` once, as the screen opens. */
export function useOnce(wanted: boolean, work: () => void): void {
  const done = useRef(false);
  const run = useEffectEvent(work);
  useEffect(() => {
    if (!wanted || done.current) return;
    done.current = true;
    run();
  }, [wanted]);
}
