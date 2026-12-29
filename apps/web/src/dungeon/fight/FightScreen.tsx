// A dungeon run's fight (DR5, DR14 part E, #2706), played as a practice game against the AI (§9.9,
// R2706000) from `runFightSetup`. The rail shows the enemy's name, the run's timer and the live
// modifiers (B22, B24, R3912000); each side's relics sit beside its hero (B23). No Play again: Continue
// sends the worker's report, the run's `FightOver` (B25), to the run, which a lost fight ends (B26). A
// fight a Glitch voided never happened (R679, R4852000): no report, and Deal it again deals it fresh.
//
// The board, pacing (`practice/aiTable.ts`, #2925) and emotes are practice's, with no Offer draw (R188).
// The worker holds the game; the page holds snapshots (rule 7). A fight left unfinished resumes after a
// reload (R3476000); Try again deals it fresh from its seed (R2972000), but after a resume whose worker
// never loaded it resumes again, since that one never reached the kept fight (R9589000).

import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactElement,
} from "react";

import type { ActionBody } from "@jackioh/shared";
import type { RunAction } from "@jackioh/run";

import "../../auth/tavern.css";
import { TryAgainButton } from "../../auth/AccountError.tsx";
import Game from "../../game/Game.tsx";
import { reducedMotionNow } from "../../game/animations.ts";
import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { MainMenuButton } from "../../game/MainMenuButton.tsx";
import { ModifierList } from "../../game/ModifierList.tsx";
import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import { PRACTICE_PACING, PRACTICE_PACING_REDUCED, type PracticePacing } from "../../practice/config.ts";
import type { StatusLine } from "../../statusLine.ts";
import { useControllerState, usePacedTable } from "../../practice/aiTable.ts";
import { createPracticeController, type PracticeController } from "../../practice/controller.ts";
import { emoteHandField, fightEmoteHand } from "../../emotes/picked.ts";
import { usePracticeEmotes } from "../../practice/emotes.ts";
import { createPracticeHost, type PracticeHost } from "../../practice/host.ts";
import type { PracticeStartConfig } from "../../practice/protocol.ts";
import { ThinkIndicator } from "../../practice/ThinkIndicator.tsx";
import { FightMenuButton, FightShell, fightNoSetup, fightShuffling, fightStopped } from "../../practice/FightStages.tsx";
import { navigate, paths, useLeaveGuard } from "../../net/navigate.ts";
import { messageOf } from "../../net/errors.ts";
import "../../practice/practice.css";
import { useSetting } from "../../settings/store.ts";
import { runFightSetup } from "../../wasm/index.ts";
import type { Dungeon } from "../store.ts";
import { ArtifactTray, type TrayItem } from "./ArtifactTray.tsx";
import ConfirmLeaveFight from "./ConfirmLeaveFight.tsx";
import { FIGHT_DIFFICULTY } from "./config.ts";
import { RunTimer } from "./RunTimer.tsx";
import { fightTestid } from "./testids.ts";
import "./fight.css";

export type FightScreenProps = {
  dungeon: Dungeon;
  /** Tests: default `createPracticeHost`. */
  hostFactory?: () => PracticeHost;
  /** Tests: default practice's, or its reduced one under reduced motion. */
  pacing?: PracticePacing;
};

/** The fight's report as the worker answered it: the run's action, or why there is none. */
type Report = { controller: PracticeController } & ({ action: RunAction } | { error: string });

function defaultHostFactory(): PracticeHost {
  return createPracticeHost();
}

export function FightScreen({ dungeon, hostFactory, pacing }: FightScreenProps): ReactElement {
  // Re-render on a live language change (R711000).
  useLocale();
  const run = dungeon.run;
  const content = dungeon.content;
  // R2706000: null outside a fight. Effects key on its seed, never the object, which a render may rebuild.
  const setup = useMemo(() => (run === null ? null : runFightSetup(run, content)), [run, content]);
  const seed = setup?.seed ?? null;
  const setupRef = useRef(setup);
  const dungeonRef = useRef(dungeon);

  // Read when a fight starts, so a prop change mid-game does not tear it down.
  const factory = useRef(hostFactory ?? defaultHostFactory);
  const pace = useRef(pacing ?? (reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING));
  // Synced in a layout effect, before the passive effects below read them.
  useLayoutEffect(() => {
    setupRef.current = setup;
    dungeonRef.current = dungeon;
    factory.current = hostFactory ?? defaultHostFactory;
    pace.current = pacing ?? (reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING);
  });

  /**
   * Try again bumps `count`: the same fight on a new worker. `resume`: it picks the kept fight up, as the first
   * attempt does, rather than dealing it again from its seed.
   */
  const [attempt, setAttempt] = useState({ count: 0, resume: true });
  const [controller, setController] = useState<PracticeController | null>(null);
  useEffect(() => {
    const fight = setupRef.current;
    if (fight === null) return;
    const next = createPracticeController({ host: factory.current(), pacing: pace.current });
    setController(next);
    // B22: the AI plays the enemy at p2; `run` replaces the deck, the difficulty's handicap and the seed.
    const config: PracticeStartConfig = {
      seed: fight.seed,
      difficulty: FIGHT_DIFFICULTY,
      humanSeat: "p1",
      deck: { kind: "random" },
      run: fight,
      ...emoteHandField(fightEmoteHand("dungeon", fight.seed)),
    };
    if (attempt.resume) {
      // R3476000: a kept fight that does not fold is dealt fresh.
      void next.resume(config).then(() => {
        if (next.getState().phase === "failed" && next.getState().snapshot === null) void next.start(config);
      });
    } else {
      // R2972000
      void next.start(config);
    }
    return () => {
      next.dispose();
      setController((current) => (current === next ? null : current));
    };
  }, [seed, attempt]);

  const state = useControllerState(controller);
  const [boardRoot, setBoardRoot] = useState<HTMLDivElement | null>(null);
  usePacedTable(boardRoot, controller);
  const emotes = usePracticeEmotes(state.config, state.snapshot, state.aiSeat, controller);
  const lethalOn = useSetting("lethalHint");
  const defs = state.defs;
  const lookup = useMemo(() => (defs === null ? null : lookupFromDefs(defs)), [defs]);

  // B25
  const [report, setReport] = useState<Report | null>(null);
  const [reportAttempt, setReportAttempt] = useState(0);
  const over = state.phase === "over";
  // R4852000: a voided fight never happened (R679): no report is asked for, and the run stays on it.
  const voided = over && state.snapshot?.view.result?.reason === "voided";
  useEffect(() => {
    if (controller === null || !over || voided) return;
    let canceled = false;
    controller.runReport().then(
      (action) => {
        if (!canceled) setReport({ controller, action });
      },
      (cause: unknown) => {
        if (!canceled) setReport({ controller, error: messageOf(cause) });
      },
    );
    return () => {
      canceled = true;
    };
  }, [controller, over, voided, reportAttempt]);
  const shownReport = report !== null && report.controller === controller ? report : null;
  const action = shownReport !== null && "action" in shownReport ? shownReport.action : null;

  /** The run's refusal of the sent report, or null once it took it. */
  const [sent, setSent] = useState<{ controller: PracticeController; refusal: StatusLine | null } | null>(null);
  const answer = sent !== null && sent.controller === controller ? sent : null;
  // R4733000: sent once per fight however the player leaves; a refusal leaves it unsent, so Continue may retry.
  const sentRef = useRef<PracticeController | null>(null);
  const sendOnce = useCallback(() => {
    if (action === null || controller === null || sentRef.current === controller) return;
    sentRef.current = controller;
    const refusal = dungeonRef.current.act(action);
    if (refusal !== null) sentRef.current = null;
    setSent({ controller, refusal });
  }, [action, controller]);
  // R4733000: held the moment it arrives, so leaving before Continue keeps the result. No screen changes.
  const heldFor = useRef<PracticeController | null>(null);
  useEffect(() => {
    if (action !== null && controller !== null && heldFor.current !== controller) {
      heldFor.current = controller;
      dungeonRef.current.holdReport(action);
    }
  }, [action, controller]);
  // R4733000: leaving with an unsent held report applies it, as Continue would.
  const sendRef = useRef(sendOnce);
  useLayoutEffect(() => {
    sendRef.current = sendOnce;
  });
  useEffect(
    () => () => {
      sendRef.current();
    },
    [controller],
  );
  const onContinue = sendOnce;
  const onRetryReport = useCallback(() => {
    setReport(null);
    setReportAttempt((attempt) => attempt + 1);
  }, []);
  // R2972000: dealt fresh. R9589000: but a resume whose worker never loaded is made again.
  const { unloaded } = state;
  const onRetryFight = useCallback(() => {
    setAttempt((before) => ({ count: before.count + 1, resume: before.resume && unloaded }));
  }, [unloaded]);
  const onAction = useCallback(
    (body: ActionBody) => {
      controller?.act(body);
    },
    [controller],
  );
  // R4733000 (amending R3932000): once the fight has its result, Menu sends the report, then navigates.
  const onMenu = useCallback(() => {
    if (action !== null) sendOnce();
    navigate(paths.play);
  }, [action, sendOnce]);

  const snapshot = state.snapshot;

  // R2972000: while live, every in-app move off it asks first (R1754000), as online matches do (R2479000).
  // These hooks sit before the returns below so a live-to-failed re-render keeps the hook count. Try again
  // deals afresh (R3476000), so the stopped screen guards nothing; the cleanup releases the guard when the
  // store moves screens on its own, and `!over` releases it once the fight has its result.
  const atStake =
    setup !== null && controller !== null && snapshot !== null && !over && state.phase !== "failed";
  const [leaving, setLeaving] = useLeaveGuard(atStake);

  if (setup === null) return fightNoSetup(fightTestid);

  if (state.phase === "failed") return fightStopped(fightTestid, state.failure, onRetryFight);

  if (controller === null || snapshot === null) return fightShuffling(fightTestid);

  const enemy = t(setup.enemy.name);
  // B23: relics, then blessings, beside each side's hero.
  const ownItems: TrayItem[] = [
    ...(run?.artifacts ?? []).map((artifact) => ({ id: artifact.id, level: artifact.level })),
    ...(run?.blessings ?? []).map((id) => ({ id, level: null })),
  ];
  const enemyItems: TrayItem[] = setup.enemy.artifacts.map((id) => ({ id, level: null }));
  // R3586001: the enemy's tier, an elite's named so (§15.6).
  const node = run === null || run.row === null ? undefined : run.map[run.row]?.[run.col];
  const tierLabel =
    node?.kind === "elite"
      ? t("Elite, tier {tier}", { tier: formatNumber(setup.enemy.tier) })
      : t("Tier {tier}", { tier: formatNumber(setup.enemy.tier) });

  const resultActions = voided ? (
    <>
      <p className="result-overlay__note" data-testid={fightTestid.voided} role="status">
        {t("A Glitch voided this fight, so it never happened. Your run stands where it was.")}
      </p>
      <button type="button" className="button-primary" data-testid={fightTestid.redeal} onClick={onRetryFight}>
        {t("Deal it again")}
      </button>
      <MainMenuButton testid={fightTestid.resultMenu} onClick={onMenu} />
    </>
  ) : (
    <>
      {shownReport !== null && "error" in shownReport ? (
        <>
          <p className="result-overlay__note" data-testid={fightTestid.reportError} role="alert">
            {t("The fight's result couldn't be read: {reason}", { reason: t(shownReport.error) })}
          </p>
          <TryAgainButton onRetry={onRetryReport} testId={fightTestid.reportRetry} />
        </>
      ) : (
        <button
          type="button"
          className="button-primary"
          data-testid={fightTestid.continue}
          // Once the run took the report it moves on (part F's screens); a refusal may be sent again.
          disabled={action === null || (answer !== null && answer.refusal === null)}
          onClick={onContinue}
        >
          {t("Continue")}
        </button>
      )}
      {/* #4742, R4742000: after Continue, which keeps the focus and the primary look: the board's Menu, once the
          fight is over. */}
      <MainMenuButton testid={fightTestid.resultMenu} onClick={onMenu} />
      {answer === null || answer.refusal === null ? null : (
        <p className="result-overlay__note" data-testid={fightTestid.actRefusal} role="alert">
          {answer.refusal.say()}
        </p>
      )}
    </>
  );

  // R3932000, R4733000: mid-fight it asks first; once over it sends the report, then leaves.
  const menuButton = <FightMenuButton testids={fightTestid} over={over} onClick={onMenu} />;

  const board = (
    <Game
      view={snapshot.view}
      legal={snapshot.legal}
      onAction={onAction}
      error={snapshot.error}
      // R3477000
      forecast={snapshot.forecast}
      emotes={emotes}
      // The run's own stats (DR9), not the device's (R639).
      trackStats={false}
      wearCosmetics
      // §9.9, R188: the AI declines every draw offer.
      showOfferDraw={false}
      // R2291000: the lethal hint, as in every game against the AI, which the setting turns off.
      lethalHint={lethalOn && snapshot.lethal === true}
      controlExtras={menuButton}
      matchStatusStays
      matchStatus={
        <>
          {/* R3912000: every live modifier in full (R169). Beside the text, not inside it: the chip is 32px
              tall and the text wraps, so a phone's one-row control bar would grow a line taller. */}
          <ModifierList view={snapshot.view} opponentLabel={enemy} />
          <span className="dungeon-fight__status">
            <strong className="dungeon-fight__enemy" data-testid={fightTestid.enemy}>
              {enemy}
            </strong>
            <RunTimer elapsedMs={dungeon.elapsedMs} resumedAt={dungeon.resumedAt} />
            <ThinkIndicator thinking={state.thinking} />
          </span>
        </>
      }
      heroAside={{
        own: <ArtifactTray side="own" items={ownItems} passives={content.passives} />,
        enemy: (
          <div className="dungeon-fight__enemy-aside">
            <span className="dungeon-fight__tier" data-testid={fightTestid.tier}>
              {tierLabel}
            </span>
            <ArtifactTray side="enemy" items={enemyItems} passives={content.passives} />
          </div>
        ),
      }}
      resultActions={resultActions}
      // R2972000: a lost fight ends the run for good (§15.6).
      concedeBody={t("Your opponent wins, and the whole run ends here for good.")}
    />
  );

  return (
    <FightShell variant="game" testids={fightTestid}>
      {/* Names the screen for a screen reader. */}
      <h1 className="tutorial-sr-only">{t("Fight against {enemy}", { enemy })}</h1>
      {/* Hands the board the screen's height (practice.css) and is the root `useBoardBusy` watches. */}
      <div className="practice-board practice-table" ref={setBoardRoot} data-thinking={state.thinking ? "true" : "false"}>
        {lookup === null ? board : <CatalogContext.Provider value={lookup}>{board}</CatalogContext.Provider>}
      </div>
      {leaving === null ? null : (
        <ConfirmLeaveFight
          onStay={() => {
            setLeaving(null);
          }}
          onLeave={leaving.leave}
        />
      )}
    </FightShell>
  );
}
