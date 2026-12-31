// Whether the shop stands beside the board or opens over it, read from the query its stylesheet uses (as phoneBar.ts).

import { useSyncExternalStore } from "react";

import { queryList, subscribeTo } from "../game/mediaQuery.ts";
import { SHOP_DOCK_QUERY } from "./config.ts";

const subscribe = (onChange: () => void): (() => void) => subscribeTo(SHOP_DOCK_QUERY, onChange);
const docked = (): boolean => queryList(SHOP_DOCK_QUERY)?.matches === true;

export function useShopDocked(): boolean {
  return useSyncExternalStore(subscribe, docked, () => false);
}
