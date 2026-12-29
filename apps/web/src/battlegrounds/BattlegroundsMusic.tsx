// The mode's music, mounted at its top for as long as a game is on screen (R9953000). It draws nothing.

import { useContext, useLayoutEffect } from "react";

import { followGame } from "./modeMusic.ts";
import { BattlegroundsContext } from "./store.ts";

export function BattlegroundsMusic(): null {
  const store = useContext(BattlegroundsContext);
  useLayoutEffect(() => (store === null ? undefined : followGame(store)), [store]);
  return null;
}
