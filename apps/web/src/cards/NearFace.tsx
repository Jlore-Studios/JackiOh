// A holder that draws its children the first time the browser un-skips it, and keeps them after (#263, #9420):
// a skipped holder holds nothing, since reading its style forces a layout of the whole page. The holder's own
// CSS must say `content-visibility: auto`, or the browser never reports it and nothing is drawn. Where the
// browser reports no skips, the children are drawn at once. Imported by path, not cards/'s barrel, which
// would be an import loop for patches/PatchFace.tsx.

import { useLayoutEffect, useRef, useState, type ComponentPropsWithoutRef, type ReactElement } from "react";

import { SKIPPABLE_ATTRIBUTE } from "./fit.ts";

/** Whether the browser reports a `content-visibility: auto` holder nearing the screen. */
function seesNear(): boolean {
  return typeof HTMLElement !== "undefined" && "oncontentvisibilityautostatechange" in HTMLElement.prototype;
}

export function NearFace({ children, ...props }: ComponentPropsWithoutRef<"span">): ReactElement {
  const holder = useRef<HTMLSpanElement>(null);
  const [near, setNear] = useState(() => !seesNear());
  // Before the first frame, which is when the browser decides whether the holder is skipped.
  useLayoutEffect(() => {
    const element = holder.current;
    if (near || element === null) return undefined;
    const onState = (event: Event): void => {
      if ((event as Event & { skipped?: boolean }).skipped === false) setNear(true);
    };
    element.addEventListener("contentvisibilityautostatechange", onState);
    return () => {
      element.removeEventListener("contentvisibilityautostatechange", onState);
    };
  }, [near]);
  return (
    <span {...props} ref={holder} {...{ [SKIPPABLE_ATTRIBUTE]: "" }}>
      {near ? children : null}
    </span>
  );
}
