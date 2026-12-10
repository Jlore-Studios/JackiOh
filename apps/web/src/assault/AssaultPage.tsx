// `/assault`: the screen selected solely by the Assault state. In the `fight` phase it is part D's
// fight screen, whose Menu comes back here to the day screen, the attempt still on its fight
// (IA7, R4582001), until Resume picks the fight up where it stood.

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactElement } from "react";

import { t, useLocale } from "../i18n/i18n.ts";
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

export default function AssaultPage(): ReactElement {
  // Re-render on a live language change (R711000), so the refusal below follows it.
  useLocale();
  const assault = useAssault();
  const saved = useSavedDecks(useAccount());
  const [afterLevel, setAfterLevel] = useState<number | null>(null);
  const [refusal, setRefusal] = useState<StatusLine | null>(null);
  /** R4582001: the fight its Menu left (`attempt-level`), which waits where it stood until Resume. */
  const [away, setAway] = useState<string | null>(null);
  const { state } = assault;
  const fight = state === null ? null : `${String(state.setup.attempt)}-${String(state.level)}`;

  let screen: ReactElement;
  if (state === null) {
    screen = <DayScreen assault={assault} saved={saved} />;
  } else if (state.phase === "fight" && away === fight) {
    screen = <DayScreen assault={assault} saved={saved} onResume={() => { setAway(null); }} />;
  } else if (state.phase === "fight") {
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
        // R4733000: the report is held beside the kept attempt the moment it arrives.
        onHold={(action) => { assault.hold(action); }}
        onLeave={() => { setAway(fight); }}
      />
    );
  } else if (state.phase === "lost") {
    screen = (
      <LostScreen
        record={assault.record}
        onTryAgain={() => { setRefusal(assault.tryAgain()); }}
        onBack={assault.dismiss}
      />
    );
  } else if (state.phase === "repelled") {
    screen = <RepelledScreen record={assault.record} turns={state.turns} onBack={assault.dismiss} />;
  } else if (state.phase === "abandoned") {
    screen = <AbandonedScreen record={assault.record} onBack={assault.dismiss} />;
  } else if (afterLevel !== null) {
    screen = <AfterLevelScreen beaten={afterLevel} next={state.level} onContinue={() => { setAfterLevel(null); }} />;
  } else {
    const level = assault.day.levels.find((candidate) => candidate.level === state.level);
    screen = level === undefined ? (
      <p role="alert">{t("This Assault level could not be found. Reload to try again.")}</p>
    ) : (
      <Briefing
        content={assault.content}
        level={level}
        onFight={() => { setRefusal(assault.act({ kind: "fight" })); }}
        onAbandon={() => { setRefusal(assault.act({ kind: "abandon" })); }}
      />
    );
  }

  return (
    <div className="assault" data-testid={assaultTestid.page}>
      {screen}
      {refusal === null ? null : <p className="notice" role="alert" data-testid={assaultTestid.refusal}>{refusal.say()}</p>}
    </div>
  );
}
