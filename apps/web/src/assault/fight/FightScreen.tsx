// An Infinite Assault level's fight (#4582, IA7), played as a practice game against the AI (§9.9,
// R4582000). The Assault writes the setup (`assaultFightSetup`); the rail names the enemy beside the
// live modifiers (R3912000, R4582002) and a tray shows its upgrades. No Play again: Continue sends the
// worker's report, `fightOver`, to the attempt, which a lost fight ends.
//
// The board is practice's (`routes/practice.tsx`: pacing waits on `data-animating`, `data-showcase` and
// `data-speaking`, #2925), with no Offer draw (R188) and the lethal hint (R2102000). The worker holds
// the game; the page holds snapshots (rule 7). An unfinished fight resumes after a reload (R3476000,
// R4582001); Try again deals it fresh from its seed (R2972000), but after a resume whose worker never
// loaded it resumes again, since that one never reached the kept fight (R9589000). A finished fight is kept
// on the device and offers Watch the replay (R5125000). A saved deck's portrait and looks are the player's
// (R9486000).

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
import type { AssaultAction, AssaultDay, AssaultState } from "@jackioh/run";

import "../../auth/tavern.css";
import { TryAgainButton } from "../../auth/AccountError.tsx";
import ConfirmLeaveMatch from "../../game/ConfirmLeaveMatch.tsx";
import Game from "../../game/Game.tsx";
import { reducedMotionNow } from "../../game/animations.ts";
import { CatalogContext, lookupFromDefs } from "../../game/catalog.ts";
import { MainMenuButton } from "../../game/MainMenuButton.tsx";
import { ModifierList } from "../../game/ModifierList.tsx";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { PRACTICE_PACING, PRACTICE_PACING_REDUCED, type PracticePacing } from "../../practice/config.ts";
import { useControllerState, usePacedTable } from "../../practice/aiTable.ts";
import { createPracticeController, type PracticeController } from "../../practice/controller.ts";
import { useFavoritePortrait } from "../../emotes/favorite.ts";
import { emoteHandField, fightEmoteHand } from "../../emotes/picked.ts";
import { practicePortraits, usePracticeEmotes } from "../../practice/emotes.ts";
import { createPracticeHost, type PracticeHost } from "../../practice/host.ts";
import type { PracticeStartConfig } from "../../practice/protocol.ts";
import { ThinkIndicator } from "../../practice/ThinkIndicator.tsx";
import { FightMenuButton, FightShell, fightNoSetup, fightShuffling, fightStopped } from "../../practice/FightStages.tsx";
import { BackLayer } from "../../net/backLayers.ts";
import { navigate, paths, useLeaveGuard } from "../../net/navigate.ts";
import { messageOf } from "../../net/errors.ts";
import type { StatusLine } from "../../statusLine.ts";
import "../../practice/practice.css";
import ReplayPlayer from "../../replay/ReplayPlayer.tsx";
import { useSetting } from "../../settings/store.ts";
import { assaultFightSetup } from "../../wasm/index.ts";
import type { AssaultLooks } from "../store.ts";
import { UpgradeTray } from "./UpgradeTray.tsx";
import { ASSAULT_FIGHT_DIFFICULTY } from "./config.ts";
import { assaultFightTestid } from "./testids.ts";
import "./fight.css";

export type AssaultFightScreenProps = {
  state: AssaultState;
  day: AssaultDay;
  /** R9486000: the looks of the saved deck the attempt carries; null or absent for any other deck. */
  looks?: AssaultLooks | null;
  /** The attempt's refusal of the report, or null once it took it. */
  onAction: (action: AssaultAction) => StatusLine | null;
  /** R4733000: held the moment the report arrives. */
  onHold: (action: AssaultAction) => void;
  /**
   * R4582001: back to the day screen, the attempt still on its fight. Used only by the mid-fight Leave and an
   * unread report; a read report goes to the Play menu (R4742000). Absent, Menu goes to the Play menu.
   */
  onLeave?: () => void;
  hostFactory?: () => PracticeHost;
  pacing?: PracticePacing;
};

type Report = { controller: PracticeController } & ({ action: AssaultAction } | { error: string });

function defaultHostFactory(): PracticeHost {
  return createPracticeHost();
}

export function AssaultFightScreen({ state, day, looks = null, onAction, onHold, onLeave, hostFactory, pacing }: AssaultFightScreenProps): ReactElement {
  // R4582000: null outside a fight. Effects key on its seed, never on the object a render may rebuild.
  const setup = useMemo(() => assaultFightSetup(state, day), [state, day]);
  const seed = setup?.seed ?? null;
  const setupRef = useRef(setup);
  // Read when a fight starts: another tab's write rebuilds the object, which must not tear the game down.
  const looksRef = useRef(looks);
  const favorite = useFavoritePortrait();
  const favoriteRef = useRef(favorite);

  // Read when a fight starts, so a prop change mid-game does not tear it down.
  const factory = useRef(hostFactory ?? defaultHostFactory);
  const pace = useRef(pacing ?? (reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING));
  const onActionRef = useRef(onAction);
  const onHoldRef = useRef(onHold);
  // Synced in a layout effect, before the passive effects below read them.
  useLayoutEffect(() => {
    setupRef.current = setup;
    looksRef.current = looks;
    favoriteRef.current = favorite;
    factory.current = hostFactory ?? defaultHostFactory;
    pace.current = pacing ?? (reducedMotionNow() ? PRACTICE_PACING_REDUCED : PRACTICE_PACING);
    onActionRef.current = onAction;
    onHoldRef.current = onHold;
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
    // R4582000: the AI plays the enemy at p2.
    const dealt: PracticeStartConfig = {
      seed: fight.seed,
      difficulty: ASSAULT_FIGHT_DIFFICULTY,
      humanSeat: "p1",
      deck: { kind: "random" },
      assault: fight,
    };
    // R9486000: dealt with the config, so the board, the kept game and its replay show the same two.
    const saved = looksRef.current;
    const config: PracticeStartConfig = {
      ...dealt,
      portraits: practicePortraits(dealt, saved === null ? undefined : saved.portrait, favoriteRef.current),
      ...emoteHandField(fightEmoteHand("tower", fight.seed)),
    };
    if (attempt.resume) {
      // R4582001: a kept fight resumes; one that does not fold is dealt fresh.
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

  const controllerState = useControllerState(controller);
  const [boardRoot, setBoardRoot] = useState<HTMLDivElement | null>(null);
  usePacedTable(boardRoot, controller);
  const emotes = usePracticeEmotes(controllerState.config, controllerState.snapshot, controllerState.aiSeat, controller);
  const lethalOn = useSetting("lethalHint");
  const defs = controllerState.defs;
  const lookup = useMemo(() => (defs === null ? null : lookupFromDefs(defs)), [defs]);

  const [report, setReport] = useState<Report | null>(null);
  const [reportAttempt, setReportAttempt] = useState(0);
  const over = controllerState.phase === "over";
  // R5474000: a voided fight never happened (R4999000), so no report is asked for (R4852000).
  const voided = over && controllerState.snapshot?.view.result?.reason === "voided";
  useEffect(() => {
    if (controller === null || !over || voided) return;
    let canceled = false;
    controller.assaultReport().then(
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

  /** The attempt's refusal of the sent report, or null once it took it. */
  const [sent, setSent] = useState<{ controller: PracticeController; refusal: StatusLine | null } | null>(null);
  const answer = sent !== null && sent.controller === controller ? sent : null;
  // R4733000: sent once per fight however the player leaves: Continue, Menu or unmount. A refusal leaves
  // it unsent, so Continue may retry.
  const sentRef = useRef<PracticeController | null>(null);
  const sendOnce = useCallback(() => {
    if (action === null || controller === null || sentRef.current === controller) return;
    sentRef.current = controller;
    const refusal = onActionRef.current(action);
    if (refusal !== null) sentRef.current = null;
    setSent({ controller, refusal });
  }, [action, controller]);
  // R4733000: held the moment it arrives, so leaving before Continue keeps the result.
  const heldFor = useRef<PracticeController | null>(null);
  useEffect(() => {
    if (action !== null && controller !== null && heldFor.current !== controller) {
      heldFor.current = controller;
      onHoldRef.current(action);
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
  const onRetryReport = useCallback(() => {
    setReport(null);
    setReportAttempt((attempt) => attempt + 1);
  }, []);
  // R2972000: dealt fresh. R9589000: but a resume whose worker never loaded is made again.
  const { unloaded } = controllerState;
  const onRetryFight = useCallback(() => {
    setAttempt((before) => ({ count: before.count + 1, resume: before.resume && unloaded }));
  }, [unloaded]);
  const onAct = useCallback(
    (body: ActionBody) => {
      controller?.act(body);
    },
    [controller],
  );

  const snapshot = controllerState.snapshot;

  // R2972000: every in-app move off a live fight asks first (R1754000, R2479000). These hooks sit
  // before the screens below, so a live-to-failed re-render keeps the hook count. The stopped screen
  // holds nothing to pick up (R4582001); `!over` releases the guard once the fight has its result.
  const atStake =
    setup !== null && controller !== null && snapshot !== null && !over && controllerState.phase !== "failed";
  const [leaving, setLeaving] = useLeaveGuard(atStake);

  const onMenu = useCallback(() => {
    if (atStake && onLeave !== undefined) {
      setLeaving({ leave: onLeave });
      return;
    }
    // R4582001, R4742000: a read report is sent and the fight goes to Play, as the dungeon's does.
    if (!atStake && action !== null) {
      sendOnce();
      navigate(paths.play);
      return;
    }
    // Report unread or failed: back to the day screen (Resume reopens it).
    if (onLeave === undefined) navigate(paths.play);
    else onLeave();
  }, [action, atStake, onLeave, sendOnce, setLeaving]);

  // R5125000: the kept fight's replay (R768), keyed by the controller so a fight dealt again never opens
  // the last one's. Watching sends nothing to the attempt.
  const [watching, setWatching] = useState<PracticeController | null>(null);
  const keptGame = snapshot?.replay?.game;
  const keptSteps = snapshot?.replay?.steps;
  // R3976000, R9486000: the board's two portraits; the config's own object, so stable.
  const keptPortraits = controllerState.config?.portraits;
  const replaySource = useMemo(
    () =>
      controller === null || keptGame === undefined || keptSteps === undefined
        ? null
        : controller.replaySource({ game: keptGame, steps: keptSteps, portraits: keptPortraits ?? null }),
    [controller, keptGame, keptSteps, keptPortraits],
  );
  const onWatchReplay = useCallback(() => {
    setWatching(controller);
  }, [controller]);
  const onLeaveReplay = useCallback(() => {
    setWatching(null);
  }, []);

  if (setup === null) return fightNoSetup(assaultFightTestid);

  if (controllerState.phase === "failed") return fightStopped(assaultFightTestid, controllerState.failure, onRetryFight);

  if (controller === null || snapshot === null) return fightShuffling(assaultFightTestid);

  const enemy = t(setup.level.enemy);

  if (watching !== null && watching === controller && replaySource !== null) {
    const player = <ReplayPlayer source={replaySource} onLeave={onLeaveReplay} opponentLabel={enemy} />;
    return (
      <FightShell variant="game" testids={assaultFightTestid}>
        {/* R4619000: first, so what the replay opens is a layer above it. */}
        <BackLayer onClose={onLeaveReplay} />
        {lookup === null ? player : <CatalogContext.Provider value={lookup}>{player}</CatalogContext.Provider>}
      </FightShell>
    );
  }

  // R5474000: a voided fight shows why there is no result and deals it fresh (R4852000): no Continue,
  // no Retry, no replay.
  const resultActions = voided ? (
    <>
      <p className="result-overlay__note" data-testid={assaultFightTestid.voided} role="status">
        {t("A Glitch voided this fight, so it never happened. Your attempt stands where it was.")}
      </p>
      <button type="button" className="button-primary" data-testid={assaultFightTestid.redeal} onClick={onRetryFight}>
        {t("Deal it again")}
      </button>
      <MainMenuButton testid={assaultFightTestid.resultMenu} onClick={onMenu} />
    </>
  ) : (
    <>
      {shownReport !== null && "error" in shownReport ? (
        <>
          <p className="result-overlay__note" data-testid={assaultFightTestid.reportError} role="alert">
            {t("The fight's result couldn't be read: {reason}", { reason: t(shownReport.error) })}
          </p>
          <TryAgainButton onRetry={onRetryReport} testId={assaultFightTestid.reportRetry} />
        </>
      ) : (
        <button
          type="button"
          className="button-primary"
          data-testid={assaultFightTestid.continue}
          // Once the attempt took the report this screen is gone; a refusal may be sent again.
          disabled={action === null || (answer !== null && answer.refusal === null)}
          onClick={sendOnce}
        >
          {t("Continue")}
        </button>
      )}
      {/* #4742, R4742000: after Continue, which keeps the focus and the primary look. */}
      <MainMenuButton testid={assaultFightTestid.resultMenu} onClick={onMenu} />
      {/* R5125000, R768000 */}
      {replaySource === null ? null : (
        <button type="button" data-testid={assaultFightTestid.watchReplay} onClick={onWatchReplay}>
          {t("Watch the replay")}
        </button>
      )}
      {answer === null || answer.refusal === null ? null : (
        <p className="result-overlay__note" data-testid={assaultFightTestid.actRefusal} role="alert">
          {answer.refusal.say()}
        </p>
      )}
    </>
  );

  // R4582001: mid-fight, out to the day screen after asking; once over and read, to the Play menu.
  const menuButton = <FightMenuButton testids={assaultFightTestid} over={over} onClick={onMenu} />;

  const board = (
    <Game
      view={snapshot.view}
      legal={snapshot.legal}
      onAction={onAct}
      error={snapshot.error}
      // R3477000
      forecast={snapshot.forecast}
      emotes={emotes}
      // The attempt keeps its own record, not the device's (R639, R4582000).
      trackStats={false}
      wearCosmetics
      // R1297000, R9486000: a saved deck brings its own playmat, backdrop and card back.
      deckCosmetics={looks?.cosmetics ?? null}
      // §9.9, R188: the AI declines every draw offer.
      showOfferDraw={false}
      // R2102000
      lethalHint={lethalOn && snapshot.lethal === true}
      controlExtras={menuButton}
      matchStatusStays
      matchStatus={
        <>
          {/* R3912000, R4582002: the full list (R169), beside the 32px chip, not inside it: wrapped
              text there would grow a phone's one-row control bar a line taller. */}
          <ModifierList view={snapshot.view} opponentLabel={enemy} />
          <span className="assault-fight__status">
            <strong className="assault-fight__enemy" data-testid={assaultFightTestid.enemy}>
              {enemy}
            </strong>
            <span className="assault-fight__level" data-testid={assaultFightTestid.level}>
              {t("Level {level}", { level: formatNumber(setup.level.level) })}
            </span>
            <ThinkIndicator thinking={controllerState.thinking} />
          </span>
        </>
      }
      // R4582002: a Commander's name on its hero.
      enemyLabel={setup.level.commander === null ? undefined : enemy}
      heroAside={{
        enemy: <UpgradeTray upgrades={setup.level.upgrades} />,
      }}
      resultActions={resultActions}
      // R4582001: a lost fight ends the attempt.
      concedeBody={t("Your opponent wins, and this attempt ends here.")}
    />
  );

  return (
    <FightShell variant="game" testids={assaultFightTestid}>
      {/* Names the screen for a screen reader, and draws nothing. */}
      <h1 className="tutorial-sr-only">{t("Fight against {enemy}", { enemy })}</h1>
      {/* The wrapper hands the board the screen's height (practice.css) and is the root `useBoardBusy` watches. */}
      <div className="practice-board practice-table" ref={setBoardRoot} data-thinking={controllerState.thinking ? "true" : "false"}>
        {lookup === null ? board : <CatalogContext.Provider value={lookup}>{board}</CatalogContext.Provider>}
      </div>
      {leaving === null ? null : (
        <ConfirmLeaveMatch
          title={t("Leave this fight?")}
          body={t("It waits here and picks up where you left it.")}
          testids={{
            dialog: assaultFightTestid.leaveDialog,
            stay: assaultFightTestid.leaveStay,
            leave: assaultFightTestid.leaveConfirm,
          }}
          onStay={() => {
            setLeaving(null);
          }}
          onLeave={() => {
            const go = leaving.leave;
            setLeaving(null);
            go();
          }}
        />
      )}
    </FightShell>
  );
}
