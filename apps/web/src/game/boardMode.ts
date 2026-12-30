// Which game a board is played in, for the few parts of it that not every game has: a Battlegrounds fight is drawn on the
// card game's board, and nobody plays on it (R10317000, R10317001).

import { createContext } from "react";

export type BoardMode = "cards" | "battlegrounds";

export const BoardModeContext = createContext<BoardMode>("cards");
