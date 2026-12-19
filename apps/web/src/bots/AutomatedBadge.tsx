// The Automated badge (SPEC §9.14, What a person sees; #7863): on every seat and row the server marks
// `automated`, beside the name, naming the person who runs the bot. It decides nothing: it is drawn only
// where the server's frame or row says a token drove the seat (CLAUDE.md rule 7), and not at all while the
// Bot API is off. A tap shows the same words as the hover title (BadgeBubble, #6988).

import type { ReactElement } from "react";

import { BadgeBubble } from "../game/badgeBubble.tsx";
import { t } from "../i18n/i18n.ts";
import { botApiLive } from "./api.ts";
import { automatedTestid } from "./testids.ts";
import "./bots.css";

export type AutomatedBadgeProps = {
  /** Whether the server marked this seat or row `automated`; nothing is drawn when it did not. */
  automated: boolean | undefined;
  /** The username of the person who runs the bot. */
  owner: string | undefined;
  /** The server's switch; a test passes it. */
  live?: boolean;
};

/** The badge's tooltip: who runs the bot. */
export function automatedNote(owner: string | undefined): string {
  return owner === undefined || owner === ""
    ? t("This player is a bot run through the Bot API")
    : t("This player is a bot run by {owner} through the Bot API", { owner });
}

export function AutomatedBadge({ automated, owner, live = botApiLive }: AutomatedBadgeProps): ReactElement | null {
  if (!live || automated !== true) return null;
  const note = automatedNote(owner);
  return (
    <BadgeBubble note={note} className="automated-badge" data-testid={automatedTestid.badge} title={note}>
      {t("Automated")}
    </BadgeBubble>
  );
}

export type AutomatedSeatsLineProps = {
  /** The server's mark, by seat; null when it marked none. */
  automated: Readonly<Record<"p1" | "p2", boolean>> | null;
  /** The seat the board is drawn from. */
  viewer: "p1" | "p2";
  /** What the board calls each side, and the username behind each when the screen has it. */
  own: { label: string; username?: string | undefined };
  other: { label: string; username?: string | undefined };
  live?: boolean;
};

/** A board rail's line for each seat the server marked `automated`: its side's label and the badge. */
export function AutomatedSeatsLine({ automated, viewer, own, other, live = botApiLive }: AutomatedSeatsLineProps): ReactElement | null {
  if (!live || automated === null) return null;
  const otherSeat: "p1" | "p2" = viewer === "p1" ? "p2" : "p1";
  const sides: { side: "p1" | "p2"; label: string; username?: string | undefined }[] = [
    { side: viewer, ...own },
    { side: otherSeat, ...other },
  ].filter(({ side }) => automated[side]);
  if (sides.length === 0) return null;
  return (
    <>
      {sides.map(({ side, label, username }) => (
        <p key={side} className="match-automated" data-seat={side}>
          {label}
          <AutomatedBadge automated owner={username} live={live} />
        </p>
      ))}
    </>
  );
}
