// A place on the table: the outer box of a lane or a backrow slot, its lock, and the press on it. The match's zones
// (Zone.tsx) and Battlegrounds' (battlegrounds/ShopScreen.tsx) draw through it. It decides nothing: whether the place is
// locked, glows or takes a press is its caller's.

import type { ReactElement, ReactNode } from "react";

import type { Row } from "@jackioh/shared";

import type { Side } from "./contract.ts";

export type ZoneFrameProps = {
  testId: string;
  side: Side;
  row: Row;
  lane: number;
  /** Its place in words, already translated. */
  label: string;
  locked: boolean;
  /** R64: held for a Unit that comes back. */
  reserved?: boolean;
  /** It glows as a place to go. */
  legal: boolean;
  /** It takes a press: where it glows, unless the caller answers a press anywhere (Battlegrounds shows a refusal). */
  pickable?: boolean;
  /** WCAG 4.1.2 (#757): a card in it takes the focus, which a button may not hold, so the place is a group. */
  occupied: boolean;
  selected?: boolean;
  /** The other `data-*` attributes. */
  data?: Readonly<Record<`data-${string}`, string | undefined>>;
  onPick: () => void;
  children?: ReactNode;
};

export function ZoneFrame(props: ZoneFrameProps): ReactElement {
  const { testId, side, row, lane, label, locked, reserved = false, legal, pickable = legal, occupied, selected = false, data, onPick, children } = props;
  return (
    <div
      className={["zone", `zone-${row}`, locked && "zone-locked", reserved && "zone-reserved"].filter(Boolean).join(" ")}
      data-testid={testId}
      data-side={side}
      data-row={row}
      data-lane={lane}
      data-locked={locked ? "true" : undefined}
      data-reserved={reserved ? "true" : undefined}
      data-legal={legal ? "true" : "false"}
      data-selected={selected ? "true" : undefined}
      {...data}
      role={pickable && !occupied ? "button" : "group"}
      aria-disabled={pickable ? undefined : "true"}
      aria-label={label}
      tabIndex={pickable ? 0 : undefined}
      onClick={() => {
        if (pickable) onPick();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        // A key on a button inside the zone (a unit's "+n" fold, #6896) is that button's: `preventDefault` would cancel its click,
        // and a pick would target through it. The card's own root is a div, so its keys still fall through (R3821000).
        if (event.target instanceof HTMLButtonElement) return;
        event.preventDefault();
        if (pickable) onPick();
      }}
    >
      {children}
    </div>
  );
}
