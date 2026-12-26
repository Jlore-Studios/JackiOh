// Battlegrounds, one screen for each phase of the lobby (spec §18.1), on whatever store stands above it
// (`BattlegroundsContext`). It draws a view and sends actions; every rule is the crate's (CLAUDE.md rule 7).

import type { ReactElement } from "react";

import { FightResult, FinalPlace } from "./FightResult.tsx";
import { HeroPick } from "./HeroPick.tsx";
import { ShopScreen } from "./ShopScreen.tsx";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "./battlegrounds.css";

function Phase({ onAgain }: { onAgain?: () => void }): ReactElement {
  const { view } = useBattlegrounds();
  const own = view.seats[view.seat];
  if (view.phase === "over" || (own?.place ?? null) !== null) return <FinalPlace onAgain={onAgain} />;
  if (view.phase === "hero") return <HeroPick />;
  return view.phase === "combat" ? <FightResult /> : <ShopScreen />;
}

export default function BattlegroundsScreen({ onAgain }: { onAgain?: () => void }): ReactElement {
  return (
    <div className="bg-screen" data-testid={bgTestid.screen}>
      <Phase onAgain={onAgain} />
    </div>
  );
}
