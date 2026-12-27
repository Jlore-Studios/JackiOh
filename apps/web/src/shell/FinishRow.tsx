// The row that finishes a screen: the button that moves the player on (R1581000, R9712000).

import type { ReactElement, ReactNode } from "react";

import { useToastClearance } from "../toast/Toast.tsx";
import "./finish-row.css";

/**
 * Stays at the foot of what scrolls while the rest scrolls behind it (finish-row.css), and the toasts' stack
 * keeps above it (R7325000). Make it a direct child of the scrolling region, its last: a sticky box cannot
 * leave its parent's, so one inside a section stays wherever that section is.
 */
export function FinishRow({ children }: { children: ReactNode }): ReactElement {
  const clearance = useToastClearance("bottom");
  return (
    <div className="finish-row" ref={clearance}>
      {children}
    </div>
  );
}
