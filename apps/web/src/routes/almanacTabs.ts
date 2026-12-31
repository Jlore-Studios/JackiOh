// R10561001: which of the Almanac's tabs is shown, and which have a button.

import type { SetName } from "@jackioh/shared";

import { almanacTabOf, type CardTab } from "../game/deckbuilder/shelf.ts";
import { askBattlegroundsOpen } from "../net/battlegrounds.ts";
import { useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import type { Account } from "../net/gate.ts";
import { askJlardsOpen } from "../net/jlards.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { useModeOpen, type ModeOpen } from "../net/modeOpen.ts";
import { GAME_PARAM } from "../net/navigate.ts";

export type AlmanacTab = CardTab | "battlegrounds";

/** In their order. */
const TABS: readonly AlmanacTab[] = ["cards", "battlegrounds", "jlards", "infinite-assault"];

/** `mode` is what the server says of the shown tab's mode, null for one it cannot close. */
export type AlmanacTabs = { tabs: readonly AlmanacTab[]; shown: AlmanacTab; mode: ModeOpen | null };

/** The open card's tab, else the one the address names; the card game's for a mode the server has closed. */
export function useAlmanacTabs(search: string, openCardSet: SetName | null, account: Account["kind"]): AlmanacTabs {
  const named = new URLSearchParams(search).get(GAME_PARAM);
  const asked = (openCardSet === null ? TABS.find((tab) => tab === named) : almanacTabOf(openCardSet)) ?? "cards";
  // Signed in, the account's own read says which are open, unless the page waits on the answer.
  const signedOut = account !== "ready" && account !== "loading";
  const battlegrounds = useModeOpen(useBattlegroundsOpen(), askBattlegroundsOpen, signedOut || asked === "battlegrounds");
  const jlards = useModeOpen(useJlardsOpen(), askJlardsOpen, signedOut || asked === "jlards");
  const modeOf = (tab: AlmanacTab): ModeOpen | null => (tab === "battlegrounds" ? battlegrounds : tab === "jlards" ? jlards : null);
  const shown = modeOf(asked)?.open === false ? "cards" : asked;
  const tabs = TABS.filter((tab) => {
    const mode = modeOf(tab);
    return mode === null || (mode.open ?? tab === shown);
  });
  return { tabs, shown, mode: modeOf(shown) };
}
