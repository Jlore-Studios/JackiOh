// R9110000: the question over a live run, for the move `useLeaveGuard` holds. A file of its own, so the lists that
// ask it import no board (R9337000).

import type { Dispatch, ReactElement, SetStateAction } from "react";

import ConfirmLeaveMatch from "../game/ConfirmLeaveMatch.tsx";
import { puzzlesTestid } from "./testids.ts";

export function LeaveQuestion({
  leaving,
  setLeaving,
  title,
  body,
}: {
  leaving: { leave: () => void } | null;
  setLeaving: Dispatch<SetStateAction<{ leave: () => void } | null>>;
  title: string;
  body: string;
}): ReactElement | null {
  if (leaving === null) return null;
  return (
    <ConfirmLeaveMatch
      title={title}
      body={body}
      testids={{ dialog: puzzlesTestid.leaveDialog, stay: puzzlesTestid.leaveStay, leave: puzzlesTestid.leaveConfirm }}
      onStay={() => {
        setLeaving(null);
      }}
      onLeave={() => {
        // Closed first: a held move may be a request that fails and leaves the player here.
        const go = leaving.leave;
        setLeaving(null);
        go();
      }}
    />
  );
}
