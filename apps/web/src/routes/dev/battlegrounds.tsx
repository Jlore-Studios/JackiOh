// `/dev/battlegrounds?seed=42&skip=9` (#9260): a whole game of Battlegrounds in this browser, one person against seven
// bots, no server. Dev and e2e builds only, like `/dev/hotseat`: the mode stays closed to players (docs/battlegrounds.md
// BG17). `seed` makes a game that is the same each time, its salts too; `skip` starts at that round's shop, and
// `fits` finds a seed for the browser test (e2eGame.ts).

import { useMemo, useState, type ReactElement } from "react";

import BattlegroundsScreen from "../../battlegrounds/BattlegroundsScreen.tsx";
import IconSheet from "../../battlegrounds/IconSheet.tsx";
import { newDevGame } from "../../battlegrounds/devGame.ts";
import { fitted } from "../../battlegrounds/e2eGame.ts";
import { BattlegroundsContext } from "../../battlegrounds/store.ts";
import { navigate, paths } from "../../net/navigate.ts";

export default function BattlegroundsDevRoute({ search = window.location.search }: { search?: string }): ReactElement {
  // `?icons`: the icon sheet (#9963), every augment and hero power icon at 24, 48 and 96 pixels.
  const icons = new URLSearchParams(search).has("icons");
  const [count, setCount] = useState(0);
  const query = useMemo(() => fitted(search), [search]);
  const store = useMemo(() => (icons ? null : newDevGame(query, count)), [query, count, icons]);
  if (icons || store === null) return <IconSheet />;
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
