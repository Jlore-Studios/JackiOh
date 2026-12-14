// #2645: whether the board is on one of its two phone layouts, followed live.
//
// board.css keeps the control bar to one row there, so Offer draw, Concede and Friends sit in the match
// menu (`MatchMenu.tsx`) instead of beside End turn. That is a choice of which controls are drawn, so
// the hook reads the same media query the stylesheet does (`PHONE_BAR_QUERY`) and re-renders its
// caller whenever it flips. It only says which layout is showing: every control decides nothing
// (CLAUDE.md rule 7). A host without `matchMedia` reads false.
//
// #2932: `usePhonePortrait` is the same for the portrait block alone (`PHONE_PORTRAIT_QUERY`): on a
// phone held upright a field card's Activate control and keyword marks stand in its zone's corner
// (`FieldBadges.tsx`) and the match bar rides the top strip (`Game.tsx`). Both read the
// `MediaQueryList` `mediaQuery.ts` keeps per query (#6062), asked afresh when a test swaps `matchMedia`.
//
// R7329001: `useTurnPlate` is the same for the turn plate's block (`TURN_PLATE_QUERY`): where the plate says whose
// turn it is, End turn names no turn.

import { useSyncExternalStore } from "react";

import { PHONE_BAR_QUERY, PHONE_PORTRAIT_QUERY, TURN_PLATE_QUERY } from "./config.ts";
import { queryList, subscribeTo } from "./mediaQuery.ts";

function subscribe(onChange: () => void): () => void {
  return subscribeTo(PHONE_BAR_QUERY, onChange);
}

function isPhone(): boolean {
  return queryList(PHONE_BAR_QUERY)?.matches === true;
}

function subscribePortrait(onChange: () => void): () => void {
  return subscribeTo(PHONE_PORTRAIT_QUERY, onChange);
}

function isPortrait(): boolean {
  return queryList(PHONE_PORTRAIT_QUERY)?.matches === true;
}

function subscribePlate(onChange: () => void): () => void {
  return subscribeTo(TURN_PLATE_QUERY, onChange);
}

function isPlate(): boolean {
  return queryList(TURN_PLATE_QUERY)?.matches === true;
}

/** Whether the board is on a phone layout now, kept current by the media query's `change` event. */
export function usePhoneBar(): boolean {
  return useSyncExternalStore(subscribe, isPhone, () => false);
}

/** #2932: whether the board is on the phone portrait layout now (`max-width: 600px`), kept current by the media query's `change` event. */
export function usePhonePortrait(): boolean {
  return useSyncExternalStore(subscribePortrait, isPortrait, () => false);
}

/** R7329001: whether board.css draws the turn plate now (`TURN_PLATE_QUERY`), kept current by the media query's `change` event. */
export function useTurnPlate(): boolean {
  return useSyncExternalStore(subscribePlate, isPlate, () => false);
}
