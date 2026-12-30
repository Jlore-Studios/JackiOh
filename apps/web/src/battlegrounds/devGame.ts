// The game of `/dev/battlegrounds`, from the page's query: `seed` makes one that is the same each time, its salts too;
// `skip` starts at that round's shop, `cosmetics=1` dresses every seat (`devLoadouts.ts`), and `fits` (e2eGame.ts) has
// each phase wait for the person.

import { bgConstants } from "./content.ts";
import { devLoadouts } from "./devLoadouts.ts";
import { createLocalGame } from "./local.ts";
import type { BgStore } from "./store.ts";

export function newDevGame(search: string, count: number): BgStore {
  const query = new URLSearchParams(search);
  const seed = query.get("seed");
  const skip = Number(query.get("skip") ?? 0);
  let salts = 0;
  return createLocalGame({
    seed: seed === null ? crypto.randomUUID() : `${seed}-${String(count)}`,
    salt: () => {
      salts += 1;
      return seed === null ? crypto.randomUUID() : `${seed}-${String(salts)}`;
    },
    names: Array.from({ length: bgConstants().seatsMax }, (_, seat) => `Player ${String(seat + 1)}`),
    skip: Number.isSafeInteger(skip) ? skip : 0,
    loadouts: query.get("cosmetics") === "1" ? devLoadouts(bgConstants().seatsMax) : null,
    waits: query.has("fits"),
  });
}
