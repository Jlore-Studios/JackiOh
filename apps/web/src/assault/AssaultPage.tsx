// The Tower's screens (#8350): `/tower` its version picker, `/tower/infinite-assault` the Infinite Assault version,
// the screen the Assault state selects, and `/assault`, the kept old address that goes there (R8350001). Its fight's Menu comes back to the day screen, the
// attempt still on its fight (IA7, R4582001), until Resume.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
import { navigate, paths, usePathname } from "../net/navigate.ts";
import { getDecks, type DecksResponse } from "../net/api.ts";
import type { StatusLine } from "../statusLine.ts";
import { readFailureOf, useAccount, type Account } from "../net/gate.ts";
import type { SavedDecks } from "../practice/PracticeSetup.tsx";
import { savedDecksFor } from "../practice/savedDecks.ts";
import { Briefing } from "./day/Briefing.tsx";
import { DayScreen } from "./day/DayScreen.tsx";
import {
  AbandonedScreen,
  AfterLevelScreen,
  LostScreen,
  RepelledScreen,
} from "./day/ResultScreens.tsx";
import { AssaultFightScreen } from "./fight/FightScreen.tsx";
import { useAssault } from "./store.ts";
import { TowerPicker } from "./TowerPicker.tsx";
import { assaultTestid } from "./testids.ts";
import "./assault.css";

function useSavedDecks(account: Account, loadDecks: (token: string) => Promise<DecksResponse> = getDecks): SavedDecks {
  const [loaded, setLoaded] = useState<{ token: string; saved: SavedDecks } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const load = useRef(loadDecks);
  useLayoutEffect(() => {
    load.current = loadDecks;
  });
  const token = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;

  useEffect(() => {
    if (token === null) return;
    let canceled = false;
    load.current(token).then(
      (answer) => {
        if (canceled) return;
        setLoaded({
          token,
          saved: answer.decks.length === 0
            ? { kind: "none" }
            : {
                kind: "ready",
                decks: answer.decks.map((deck) => ({
                  id: deck.id,
                  name: deck.name,
                  cards: [...deck.cards],
                  portrait: deck.portrait ?? null,
                })),
              },
        });
      },
      (cause: unknown) => {
        if (canceled) return;
        const { retryAfterMs } = readFailureOf(cause);
        setLoaded({
          token,
          saved: retryAfterMs === undefined ? { kind: "unavailable" } : { kind: "unavailable", retryAfterMs },
        });
      },
    );
    return () => { canceled = true; };
  }, [token, attempt]);

  const retry = useCallback((): void => {
    setLoaded(null);
    setAttempt((before) => before + 1);
  }, []);

  return savedDecksFor(account, token, loaded, retry);
}

/** Which of the version's screens is up. */
type ScreenKind = "day" | "briefing" | "fight" | "afterLevel" | "lost" | "repelled" | "abandoned";

/** The Infinite Assault version of The Tower (R8350000): the day screen, the briefing, the fight and the results. */
function InfiniteAssault(): ReactElement {
  // R711000: the refusal follows a live language change.
  useLocale();
  const assault = useAssault();
  const saved = useSavedDecks(useAccount());
  const [afterLevel, setAfterLevel] = useState<number | null>(null);
  const [refusal, setRefusal] = useState<StatusLine | null>(null);
  /** R4582001: the fight its Menu left (`attempt-level`). */
  const [away, setAway] = useState<string | null>(null);
  const { state } = assault;
  const tower = { day: assault.day, content: assault.content, constants: assault.constants, record: assault.record };
  const fight = state === null ? null : `${String(state.setup.attempt)}-${String(state.level)}`;
  // R1581000: a menu screen is the window's height, so it draws the refusal itself, above its scrolling region;
  // the fight's board keeps it after the screen.
  const refusalLine =
    refusal === null ? null : <p className="notice" role="alert" data-testid={assaultTestid.refusal}>{refusal.say()}</p>;

  let kind: ScreenKind;
  let screen: ReactElement;
  if (state === null) {
    kind = "day";
    screen = <DayScreen assault={assault} saved={saved} refusalLine={refusalLine} />;
  } else if (state.phase === "fight" && away === fight) {
    kind = "day";
    screen = (
      <DayScreen assault={assault} saved={saved} refusalLine={refusalLine} onResume={() => { setAway(null); }} />
    );
  } else if (state.phase === "fight") {
    kind = "fight";
    screen = (
      <AssaultFightScreen
        key={fight}
        state={state}
        day={assault.day}
        onAction={(action) => {
          const result = assault.act(action);
          setRefusal(result);
          if (result === null && action.kind === "fightOver" && action.won && state.level < assault.constants.levels) {
            setAfterLevel(state.level);
          }
        }}
        // R4733000
        onHold={(action) => { assault.hold(action); }}
        onLeave={() => { setAway(fight); }}
      />
    );
  } else if (state.phase === "lost") {
    kind = "lost";
    screen = (
      <LostScreen
        record={assault.record}
        tower={tower}
        onTryAgain={() => { setRefusal(assault.tryAgain()); }}
        onBack={assault.dismiss}
        refusalLine={refusalLine}
      />
    );
  } else if (state.phase === "repelled") {
    kind = "repelled";
    screen = (
      <RepelledScreen
        record={assault.record}
        tower={tower}
        turns={state.turns}
        onBack={assault.dismiss}
        refusalLine={refusalLine}
      />
    );
  } else if (state.phase === "abandoned") {
    kind = "abandoned";
    screen = <AbandonedScreen record={assault.record} onBack={assault.dismiss} refusalLine={refusalLine} />;
  } else if (afterLevel !== null) {
    kind = "afterLevel";
    screen = (
      <AfterLevelScreen
        beaten={afterLevel}
        next={state.level}
        tower={tower}
        onContinue={() => { setAfterLevel(null); }}
        refusalLine={refusalLine}
      />
    );
  } else {
    kind = "briefing";
    const level = assault.day.levels.find((candidate) => candidate.level === state.level);
    screen = level === undefined ? (
      <>
        <p role="alert">{t("This Assault level didn't load. Reload to try again.")}</p>
        {refusalLine}
      </>
    ) : (
      <Briefing
        content={assault.content}
        level={level}
        onFight={() => { setRefusal(assault.act({ kind: "fight" })); }}
        onAbandon={() => { setRefusal(assault.act({ kind: "abandon" })); }}
        refusalLine={refusalLine}
      />
    );
  }

  // #8948: each screen opens at its top, as the dungeon's do (#1756). The same screen drawn again, and the one the
  // page mounts on (the navigation there placed it), keep the player's place.
  const shown = useRef(kind);
  useEffect(() => {
    if (shown.current === kind) return;
    shown.current = kind;
    window.scrollTo(0, 0);
  }, [kind]);

  return (
    <div className="assault" data-testid={assaultTestid.page}>
      {screen}
      {kind === "fight" ? refusalLine : null}
    </div>
  );
}

/** R8350001: `/assault` is kept and goes to the version; the effect, not the render, navigates. */
function KeptAssaultAddress(): null {
  useEffect(() => {
    navigate(paths.towerInfiniteAssault, { replace: true });
  }, []);
  return null;
}

/** `/tower` (R8350000) is the version picker, `/tower/infinite-assault` the version, `/assault` the old address. */
export default function AssaultPage(): ReactElement | null {
  const path = usePathname();
  if (path === paths.assault) return <KeptAssaultAddress />;
  if (path === paths.tower) return <TowerPicker />;
  return <InfiniteAssault />;
}
