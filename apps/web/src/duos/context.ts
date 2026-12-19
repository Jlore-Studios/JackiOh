// What a route hangs on the Duos board beyond S8's frozen `DuosBoardProps`: the networked route and the dev
// hotseat give different chrome around one board, so it travels by context. Presentation only (rule 7).

import { createContext, type ReactNode } from "react";

import type { DuosAgainStatus } from "../net/duos.ts";

export type DuosPlayAgain = {
  /** R2092000: the route's last status read, null before the first one lands. */
  status: DuosAgainStatus | null;
  offering: boolean;
  /** R2092000: the last offer's refusal, in the server's words, null when none. */
  refusal: string | null;
  offer: () => void;
};

export type DuosChrome = {
  back?: ReactNode;
  status?: ReactNode;
  /** #8289: `status` is always filled (a friend's watch), so a phone keeps it in the control bar, not over the opponent's hand. */
  statusStays?: boolean;
  clock?: ReactNode;
  /** B37: the teammate's socket as last reported; null before. R6428000: `graceMs` is their grace left, null or absent without one. */
  teammate?: { connected: boolean; aiPlaying: boolean; graceMs?: number | null } | null;
  onLeave?: () => void;
  /** #2116: the route `onLeave` goes to, so the button names it for a prefetch (R2116000); absent, none. */
  leaveRoute?: string;
  /** #4742: the result panel's Main menu, out to Play; absent, none (/dev/duos has no route to leave for). */
  onMenu?: () => void;
  /** #965: the result panel's "Watch the replay" (§13.9); absent, none (/dev/duos has no server replay). */
  onWatchReplay?: () => void;
  /** R2092000: the result panel's Play again; absent, it offers none. */
  playAgain?: DuosPlayAgain;
};

export const DuosChromeContext = createContext<DuosChrome | null>(null);
