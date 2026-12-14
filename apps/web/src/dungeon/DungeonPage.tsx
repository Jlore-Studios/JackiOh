// The Dungeon run (DR14 part D, #2705; B13): `/dungeon` switches between the run's screens. A run kept
// on the device waits on the start screen's Continue rather than dropping the player into a fight (B19).

import { useEffect, useRef, useState, type ReactElement } from "react";

import { FightScreen } from "./fight/FightScreen.tsx";
import { RunScreen } from "./map/RunScreen.tsx";
import { StartScreen } from "./start/StartScreen.tsx";
import { runFinished, useDungeon } from "./store.ts";
import { dungeonTestid } from "./testids.ts";

export default function DungeonPage(): ReactElement {
  const dungeon = useDungeon();
  const { run } = dungeon;
  // A finished run is on its run-over screen already; one folded from the device waits for Continue.
  const [entered, setEntered] = useState(() => run !== null && runFinished(run));
  // A run given up leaves nothing to enter: the next one is entered when it starts.
  if (run === null && entered) setEntered(false);
  const kind = run === null || !entered ? "start" : run.phase.phase === "fight" ? "fight" : "run";
  // Each screen opens at its top (#1756): the start screen is long.
  const shown = useRef(kind);
  useEffect(() => {
    if (shown.current === kind) return;
    shown.current = kind;
    window.scrollTo(0, 0);
  }, [kind]);

  let screen: ReactElement;
  if (kind === "start") {
    screen = (
      <StartScreen
        dungeon={dungeon}
        onEnter={() => {
          setEntered(true);
        }}
      />
    );
  } else if (kind === "fight") {
    screen = <FightScreen dungeon={dungeon} />;
  } else {
    screen = <RunScreen dungeon={dungeon} />;
  }
  return (
    <div className="dungeon" data-testid={dungeonTestid.screen}>
      {screen}
    </div>
  );
}
