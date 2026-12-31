// R10420006: after which of a guest's Casual games the result says what an account keeps: the first, then one in every
// `CASUAL_LINE_EVERY_GAMES`. The device counts them; the server says nothing of it.

import { readStoredJson, setStored } from "./storage.ts";

export const CASUAL_GAMES_KEY = "jackioh.guest.casual";
export const CASUAL_LINE_EVERY_GAMES = 5;

type CasualGames = { games: number; last: string };

function read(): CasualGames {
  return readStoredJson<CasualGames>(
    CASUAL_GAMES_KEY,
    (stored) => ({
      games: typeof stored.games === "number" ? stored.games : 0,
      last: typeof stored.last === "string" ? stored.last : "",
    }),
    () => ({ games: 0, last: "" }),
  );
}

/** A guest's Casual search found this game. */
export function noteCasualGame(matchId: string): void {
  const { games, last } = read();
  if (last !== matchId) setStored(CASUAL_GAMES_KEY, JSON.stringify({ games: games + 1, last: matchId }));
}

export function saysWhatAnAccountKeeps(matchId: string): boolean {
  const { games, last } = read();
  return last === matchId && (games - 1) % CASUAL_LINE_EVERY_GAMES === 0;
}
