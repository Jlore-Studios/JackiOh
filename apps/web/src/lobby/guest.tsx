// A guest in a private lobby (R10419000, R10420003, R10637001): what they bring, and what they are told where it needs an account.

import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import type { QueueMode } from "../net/api.ts";
import { paths } from "../net/navigate.ts";
import { useOfferedModes } from "../net/queueModes.ts";
import { adoptRoomLink } from "../net/roomLink.ts";
import { PRACTICE_PRESETS } from "../practice/decks.ts";
import { followInApp } from "../routes/nav.tsx";
import type { LobbyData } from "../routes/play.tsx";
import { lobbyTestid } from "./testids.ts";

/** Practice's ready-made decks as a lobby's picker lists saved ones; no collection, so no verdict (R10418000). */
export function guestDecks(): LobbyData {
  return {
    decks: PRACTICE_PRESETS.map(({ id, name, cards }) => ({
      id,
      name,
      cards: [...cards],
      catalogVersion: "",
      portrait: null,
      createdAt: 0,
      updatedAt: 0,
    })),
    trios: [],
    catalog: null,
    collection: null,
  };
}

/** A seat's deck by name: a guest's comes as the ready-made deck's id. */
export function seatDeckName(deck: string): string {
  const ready = PRACTICE_PRESETS.find((preset) => preset.id === deck);
  return ready === undefined ? deck : t(ready.name);
}

/** The 1v1 modes a guest plays, in Casual and in a lobby (R10418000, R10419000, R10637000). */
const GUEST_MODES: readonly QueueMode[] = ["random", "bo1", "jlards"];

/** Those of them the server has open (R10378000). */
export function useGuestModes(): readonly QueueMode[] {
  const offered = useOfferedModes();
  return GUEST_MODES.filter((mode) => offered.includes(mode));
}

/** Whether a guest brings a pick to the lobby's mode; null is a co-op or a 2v2 lobby, which they do. */
export function opensToGuests(mode: QueueMode | null): boolean {
  return mode === null || GUEST_MODES.includes(mode);
}

/** In place of a lobby no guest may enter. A sign-in from here comes back to it (R3730006). */
export function GuestNeedsAccount(): ReactElement {
  return (
    <section className="lobby-card lobby-closed" data-testid={lobbyTestid.needsAccount}>
      <p>{t("This lobby needs an account.")}</p>
      <a className="button-primary" href={paths.login} onClick={followInApp(paths.login, adoptRoomLink)}>
        {t("Sign in")}
      </a>
    </section>
  );
}
