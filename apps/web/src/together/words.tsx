// Words Play together's screens share (R330 calls `bo3` Conquest).

import type { ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { MODE_LABEL } from "../net/liveGame.ts";
import type { Friend } from "../net/social.ts";

/** `MODE_LABEL` in `net/liveGame.ts` under another name; wrapped in `t()` where shown. */
export const MODE_WORDS = MODE_LABEL;

/** A friend's status (B47) in a player's words; wrapped in `t()` where shown. */
export const STATUS_WORDS: Readonly<Record<Friend["status"], string>> = {
  online: "Online",
  inMatch: "In a game",
  offline: "Offline",
};

/**
 * A translated sentence holding `{name}`, with the username drawn through `auth/Username.tsx` in its
 * place (R1436), so the sentence stays one dictionary entry.
 */
export function Named({ text, name }: { text: string; name: string }): ReactElement {
  const [before = "", after = ""] = text.split("{name}");
  return (
    <>
      {before}
      <Username name={name} />
      {after}
    </>
  );
}
