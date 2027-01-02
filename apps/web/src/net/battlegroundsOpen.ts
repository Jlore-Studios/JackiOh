// Whether the server has Battlegrounds open (R9249050), for all that shows the mode: its routes, their titles, the Play
// hub's card and the command menu. Null until an answer says; every account read does (`gate.ts`), and a
// Battlegrounds address asks for itself (R9262000).

import { toldFlag } from "./toldFlag.ts";

export const { now: battlegroundsOpenNow, note: noteBattlegroundsOpen, useTold: useBattlegroundsOpen } = toldFlag();
