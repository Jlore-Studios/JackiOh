// The badge a card's field counters wear. The caller translates and formats; this only draws.

import type { HTMLAttributes, ReactElement, ReactNode } from "react";

import { BadgeBubble } from "./badgeBubble.tsx";

type CounterBadgeProps = {
  counter: "plague" | "grade" | "burn" | "toxic";
  /** The words of both the hover title and the touch bubble. */
  note: string;
  children: ReactNode;
  /** Named apart from the extra attributes, so it stays after `title` in the markup. */
  "aria-hidden"?: HTMLAttributes<HTMLSpanElement>["aria-hidden"];
  "data-grade"?: number | undefined;
  "data-grade-letter"?: string | undefined;
};

export function CounterBadge({ counter, note, children, "aria-hidden": ariaHidden, ...rest }: CounterBadgeProps): ReactElement {
  return (
    <BadgeBubble
      note={note}
      className={`counter counter-${counter}`}
      data-counter={counter}
      {...rest}
      title={note}
      aria-hidden={ariaHidden}
    >
      {children}
    </BadgeBubble>
  );
}
