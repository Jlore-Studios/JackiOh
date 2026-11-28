---
id: RNNNN000
title: "/stats' Game figures panel and Sets tab ask again, as the Cards tab does, when a read finds no answer in time while the server still loads the statistics (pull request #NNNN; amends R5186000)"
cards: "§9.11; R1966000, R1994000, R5186000"
proven_in:
  - apps/web/src/stats/GamesPanel.test.tsx
  - apps/web/src/routes/stats.test.tsx
---
**Why.** [[R5186000]] taught the Cards tab's read to ask again when it finds no answer in time (the client's `API_REQUEST_TIMEOUT_SECONDS`) while `GET /api/stats/loading` reports a load. The page's other reads of the same snapshot, the Game figures panel's `GET /api/stats/games` ([[R1994000]]) and the Sets tab's `GET /api/stats/cards` ([[R1966000]]), wait on that load too, and they still said at once that they didn't load. The server sleeps once nothing has reached it for five minutes, and every wake loads the statistics again. On 2026-11-28 production's load after a deploy took about two and a half minutes: the deploy check's first read found no answer in 75 s. So the first visitor after a quiet spell, which on staging is almost every visitor, read "Game figures unavailable" over a Cards tab that went on to load, and the owner reported the statistics broken on staging.

**The page.** The Game figures panel's read and the Sets tab's first read follow [[R5186000]]'s rule: a read that finds no answer in time while the route still reports a load asks again, behind the panel's or the tab's skeleton, rather than saying the figures didn't load. A read that fails otherwise, or when no load is under way, says so as before, with its Try again or Retry. The Sets tab's read of the patch before, which only adds each set's change, still leaves the change out when it fails ([[R1973002]]).
