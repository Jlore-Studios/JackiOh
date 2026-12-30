// Battlegrounds, one screen for each phase of the lobby (spec §18.1), on whatever store stands above it
// (`BattlegroundsContext`). It draws a view and sends actions; every rule is the crate's (CLAUDE.md rule 7).

import type { ReactElement } from "react";

import { BoardLinesContext } from "../audio/boardLines.ts";
import { FullFacesFramed } from "../cards/fullArt.ts";
import { CardDefsProvider } from "../cards/index.ts";
import { BattlegroundsMusic } from "./BattlegroundsMusic.tsx";
import { FightScreen } from "./FightScreen.tsx";
import { FinalScreen, type FinalScreenProps } from "./FinalScreen.tsx";
import { HeroPick } from "./HeroPick.tsx";
import { ShopScreen } from "./ShopScreen.tsx";
import { Spectator } from "./Spectator.tsx";
import { BartenderContext, useBartender } from "./bartender/useBartender.ts";
import { Passage, type Whereabouts } from "./fight/Passage.tsx";
import { useBattlegroundsSound } from "./sound/useBattlegroundsSound.ts";
import { useBattlegrounds } from "./store.ts";
import { bgTestid } from "./testids.ts";
import "./battlegrounds.css";
import "./names.css";
import "./picks.css";
import "./places.css";
import "./between.css";

function Phase(end: FinalScreenProps): ReactElement {
  const { view, fight, watching } = useBattlegrounds();
  const { floor, lines } = useBattlegroundsSound(view);
  const bartender = useBartender(view, floor, Boolean(watching));
  const out = view.phase === "over" || (view.seats[view.seat]?.place ?? null) !== null;
  if (out && view.phase !== "over" && watching) {
    return (
      <BoardLinesContext.Provider value={lines}>
        <Spectator {...end} />
      </BoardLinesContext.Provider>
    );
  }
  const fights = !out && view.phase === "combat";
  const at: Whereabouts = fights ? (fight === null ? "wait" : "fight") : !out && view.phase === "shop" ? "shop" : "other";
  return (
    <BartenderContext.Provider value={bartender}>
      <Passage at={at}>
        {/* The fight is outside `.bg-screen`, whose rules would restyle the board. A host may send it after the phase. */}
        {fights ? (
          <BoardLinesContext.Provider value={lines}>
            <FightScreen key={`${String(view.round)}-${fight === null ? "none" : "fight"}`} />
          </BoardLinesContext.Provider>
        ) : (
          <div className="bg-screen" data-testid={bgTestid.screen}>
            {out ? <FinalScreen {...end} /> : view.phase === "hero" ? <HeroPick /> : <ShopScreen />}
          </div>
        )}
      </Passage>
    </BartenderContext.Provider>
  );
}

/** R9964001: a face explains the cards it names (face.ts), so none is drawn as the card game prints it. */
const NO_DEFS = {};

export default function BattlegroundsScreen(end: FinalScreenProps): ReactElement {
  return (
    <CardDefsProvider defs={NO_DEFS}>
      {/* Around the fight too: its cards come from the card game's view, and each preview there is read as the tavern's are. */}
      <FullFacesFramed>
        {/* First, so it holds the music before a fight's board asks for its own. */}
        <BattlegroundsMusic />
        <Phase {...end} />
      </FullFacesFramed>
    </CardDefsProvider>
  );
}
