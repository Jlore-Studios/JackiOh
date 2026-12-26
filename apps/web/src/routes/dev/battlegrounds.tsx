// `/dev/battlegrounds?seed=42&skip=9` (#9260): a whole game of Battlegrounds in this browser, one person against seven
// bots, no server. Dev and e2e builds only, like `/dev/hotseat`: the mode stays closed to players (docs/battlegrounds.md
// BG17). `seed` makes a game that is the same each time, its salts too; `skip` starts at that round's shop.

import { useMemo, useState, type ReactElement } from "react";

import BattlegroundsScreen from "../../battlegrounds/BattlegroundsScreen.tsx";
import { bgConstants } from "../../battlegrounds/content.ts";
import { createLocalGame } from "../../battlegrounds/local.ts";
import { BattlegroundsContext, type BgStore } from "../../battlegrounds/store.ts";
import { navigate, paths } from "../../net/navigate.ts";

function newGame(search: string, count: number): BgStore {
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
  });
}

export default function BattlegroundsDevRoute({ search = window.location.search }: { search?: string }): ReactElement {
  const [count, setCount] = useState(0);
  const store = useMemo(() => newGame(search, count), [search, count]);
  return (
    <BattlegroundsContext.Provider value={store}>
      <BattlegroundsScreen
        key={count}
        onAgain={() => {
          setCount(count + 1);
        }}
        onLeave={() => {
          navigate(paths.landing);
        }}
      />
    </BattlegroundsContext.Provider>
  );
}
