// "Leave the match?": what every way off a live online match opens (R2479000): its question (`title`),
// line of consequence (`body`, R2973000) and testids, the 1v1's unless given (the Assault fight screen
// draws it too, R4582001). Leaving closes the match socket; back within DISCONNECT_GRACE_SECONDS, or the
// match counts as a loss (§9.5). It decides nothing (CLAUDE.md rule 7): Leave makes the held move (R1754000).

import type { ReactElement } from "react";
import { DISCONNECT_GRACE_SECONDS } from "@jackioh/server-config";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import StayConfirm from "./StayConfirm.tsx";

export type ConfirmLeaveMatchProps = {
  onStay(): void;
  onLeave(): void;
  body?: string;
  title?: string;
  testids?: { dialog: string; stay: string; leave: string };
};

export const leaveMatchTestid = { dialog: "leave-match-dialog", stay: "leave-match-stay", leave: "leave-match-leave" } as const;

export default function ConfirmLeaveMatch({
  onStay,
  onLeave,
  body,
  title,
  testids = leaveMatchTestid,
}: ConfirmLeaveMatchProps): ReactElement {
  useLocale();
  return (
    <StayConfirm
      testids={{ dialog: testids.dialog, stay: testids.stay, confirm: testids.leave }}
      title={title ?? t("Leave the match?")}
      description={
        body ??
        t("It goes on without you. Come back within {seconds} seconds or it counts as a loss.", {
          seconds: formatNumber(DISCONNECT_GRACE_SECONDS),
        })
      }
      confirmLabel={t("Leave")}
      onStay={onStay}
      onConfirm={onLeave}
    />
  );
}
