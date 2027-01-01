// R10343025: a Two-Man pair on the client. The view lists the cards that act from behind a zone's top as its `rears`,
// and the board draws them beside it in the same zone, each a `card-<id>` of its own.

import type { BackrowView, PlayerView, Row, UnitView } from "@jackioh/shared";

type Seat = PlayerView["you"];

export type PlacedRear = { unit: UnitView; row: Row; lane: number };

/** The cards acting from behind a zone's top, left to right. */
export function rearsOf(entry: UnitView | BackrowView | null | undefined): readonly UnitView[] {
  return entry !== null && entry !== undefined && "rears" in entry ? (entry.rears ?? []) : [];
}

/** Every rear on a side with the zone it shares, unit zones then backrow, by lane. */
export function placedRears(seat: Seat): PlacedRear[] {
  const inRow = (row: Row, entries: readonly (UnitView | BackrowView | null)[]): PlacedRear[] =>
    entries.flatMap((entry, at) => rearsOf(entry).map((unit) => ({ unit, row, lane: at + 1 })));
  return [...inRow("units", seat.units), ...inRow("backrow", seat.backrow)];
}

/** R10742012: the face-down Traps lying on a unit zone, the one that tops it first, or behind a backrow zone's Unit. */
export function setInZone(seat: Seat, row: Row, lane: number): NonNullable<Seat["setInUnits"]> {
  return (seat.setInUnits ?? []).filter((set) => (set.row ?? "units") === row && set.lane === lane).sort((a, b) => Number(a.behind === true) - Number(b.behind === true));
}

/** What the backrow zones show, then the Traps lying on unit zones or behind a Unit (R10742012). */
export function backrowShown(seat: Seat): (BackrowView | null)[] {
  return [...seat.backrow, ...(seat.setInUnits ?? []).map((set) => set.card)];
}

/** What the unit zones show, then every rear on the side. */
export function unitsShown(seat: Seat): (UnitView | null)[] {
  return [...seat.units, ...placedRears(seat).map((rear) => rear.unit)];
}
