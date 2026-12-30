// The table's own numbers for Jlore Jlards (CLAUDE.md rule 9). The rules' are the view's.

import { over } from "../breakpoints.ts";

/** Where the board has its sidebar (board.css), which the docked shop takes the log's place in. */
export const SHOP_DOCK_QUERY = `${over("tablet")} and ${over("short")}, ${over("medium")} and (orientation: landscape) and ${over("short")}`;

/** The end-of-turn draw's chips (`flights.ts`): each one's flight, and what all of a draw's may take together. */
export const CHIP_FLIGHT_MS = 420;
export const CHIP_STAGGER_MS = 90;
export const CHIP_BUDGET_MS = 900;
