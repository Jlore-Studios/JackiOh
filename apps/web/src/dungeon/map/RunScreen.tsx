// The run's screens between fights (DR14 part F, #2707), in every phase but `fight`. Players read "relic"; the code
// keeps the run's word, artifact. Presentation only (rule 7): every control sends a `RunAction` through `Dungeon.act`
// and shows its refusal, and every word goes through `t()` at render.

import { useLayoutEffect, useRef, useState, type ReactElement } from "react";

import type { RunAction, RunContent, RunState } from "@jackioh/run";

import { formatNumber, t, useLocale } from "../../i18n/i18n.ts";
import type { StatusLine } from "../../statusLine.ts";
import { paths } from "../../net/navigate.ts";
import { BackLink } from "../../routes/nav.tsx";
import { runMaxHp, runScore } from "../../wasm/index.ts";
import { RunTimer } from "../fight/RunTimer.tsx";
import { runFinished, type Dungeon } from "../store.ts";
import { MapScreen } from "./MapScreen.tsx";
import {
  ExtractArtifactScreen,
  ExtractCardScreen,
  openedPackLook,
  PackScreen,
  RewardScreen,
  type OpenedPackLook,
} from "./RewardScreens.tsx";
import { dungeonMapTestid } from "./testids.ts";
import { CampfireScreen, EventScreen, ShopScreen, ShrineScreen } from "./TileScreens.tsx";
import { RunOverScreen } from "./RunOverScreen.tsx";
import { RunPanel } from "./RunPanel.tsx";
import { passiveName, type SendRunAction } from "./RunDisplay.tsx";
import "../../auth/tavern.css";
import "./run.css";

/** On every screen, with the Your run button (#3501) and the run's time until the run is over (B24). */
function RunHud({
  run,
  content,
  elapsedMs,
  resumedAt,
}: {
  run: RunState;
  content: RunContent;
  elapsedMs: number | null;
  resumedAt: number | null;
}): ReactElement {
  const max = runMaxHp(run, content);
  const score = runScore(run, content);
  return (
    <header className="dungeon-run-hud" data-testid={dungeonMapTestid.hud}>
      {runFinished(run) ? null : <RunTimer elapsedMs={elapsedMs} resumedAt={resumedAt} />}
      <span className="dungeon-run-hud__stat" data-testid={dungeonMapTestid.hp}>
        {t("Health")}: {formatNumber(max)}
      </span>
      <span className="dungeon-run-hud__stat" data-testid={dungeonMapTestid.coins}>
        {t("Coins")}: {formatNumber(run.coins)}
      </span>
      <span className="dungeon-run-hud__stat" data-testid={dungeonMapTestid.tickets}>
        {t("Tickets")}: {formatNumber(run.tickets)}
      </span>
      <span className="dungeon-run-hud__stat" data-testid={dungeonMapTestid.deckSize}>
        {t("Deck")}: {formatNumber(run.deck.length)}
      </span>
      <span className="dungeon-run-hud__relics" data-testid={dungeonMapTestid.artifacts}>
        <span className="dungeon-run-hud__label">{t("Relics")}</span>
        {run.artifacts.length === 0 ? (
          <span className="dungeon-run-hud__empty">{t("No relics")}</span>
        ) : (
          run.artifacts.map((artifact, index) => (
            <span
              className="dungeon-run-hud__relic"
              data-testid={dungeonMapTestid.hudArtifact(index)}
              key={`${String(index)}-${artifact.id}`}
            >
              {passiveName(content, artifact.id)}{" "}
              {t("Level {level}", { level: formatNumber(artifact.level) })}
            </span>
          ))
        )}
      </span>
      <span className="dungeon-run-hud__stat" data-testid={dungeonMapTestid.score}>
        {t("Score: {score}", { score: formatNumber(score) })}
      </span>
      <RunPanel run={run} content={content} />
    </header>
  );
}

export function RunScreen({ dungeon }: { dungeon: Dungeon }): ReactElement {
  // Re-render on a live language change.
  useLocale();
  const [refusal, setRefusal] = useState<StatusLine | null>(null);
  // #3588: the pack phase carries no kind, so the chosen pack's look is remembered here. Null on a refresh.
  const [opened, setOpened] = useState<OpenedPackLook | null>(null);
  const run = dungeon.run;
  const content = dungeon.content;
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const phaseName = run?.phase.phase;
  // R1581000 (#9508): a new phase opens at its top, the body's or, under 501 px tall, the page's. A layout effect, so
  // it runs before the map's own effects place it.
  useLayoutEffect(() => {
    if (bodyRef.current !== null) bodyRef.current.scrollTop = 0;
    window.scrollTo(0, 0);
  }, [phaseName]);
  // Impossible while part D's page stands guard, but a screen that crashes on null is a screen that crashes.
  if (run === null) {
    return (
      <div className="app-shell tavern one-screen dungeon-run-screen" data-testid={dungeonMapTestid.screen}>
        <p className="notice" role="alert">
          {t("There is no run to show.")}
        </p>
      </div>
    );
  }
  const send = (action: RunAction): void => {
    // Before the run answers with its kind-less pack phase (#3588).
    if (action.type === "openPack") {
      setOpened(openedPackLook(run, action.index));
    }
    setRefusal(dungeon.act(action));
  };
  return (
    <div className="app-shell tavern one-screen dungeon-run-screen" data-testid={dungeonMapTestid.screen}>
      {/* R2972000: back to the Play menu; the run stays saved. */}
      <BackLink to={paths.play} title={t("Dungeon run")} />
      <RunHud run={run} content={content} elapsedMs={dungeon.elapsedMs} resumedAt={dungeon.resumedAt} />
      {refusal === null ? null : (
        <p className="notice" role="alert" data-testid={dungeonMapTestid.refusal}>
          {refusal.say()}
        </p>
      )}
      <div className="one-screen__body dungeon-run-body" data-testid={dungeonMapTestid.body} ref={bodyRef}>
        <PhaseBody dungeon={dungeon} run={run} content={content} send={send} opened={opened} />
      </div>
    </div>
  );
}

type PhaseBodyProps = {
  dungeon: Dungeon;
  run: RunState;
  content: RunContent;
  send: SendRunAction;
  /** #3588 */
  opened: OpenedPackLook | null;
};

function PhaseBody({ dungeon, run, content, send, opened }: PhaseBodyProps): ReactElement {
  const phase = run.phase;
  switch (phase.phase) {
    case "map":
      return <MapScreen run={run} content={content} trail={dungeon.trail} send={send} />;
    case "fight":
      // Part E's screen owns fights; the page never renders this screen for one.
      return <></>;
    case "reward":
      return <RewardScreen run={run} content={content} phase={phase} send={send} />;
    case "pack":
      return <PackScreen run={run} content={content} phase={phase} send={send} opened={opened} />;
    case "extractCard":
      return <ExtractCardScreen run={run} content={content} send={send} />;
    case "extractArtifact":
      return <ExtractArtifactScreen run={run} content={content} send={send} />;
    case "shop":
      return <ShopScreen run={run} content={content} phase={phase} send={send} />;
    case "campfire":
      return <CampfireScreen run={run} content={content} send={send} />;
    case "event":
      return <EventScreen run={run} content={content} phase={phase} send={send} />;
    case "shrine":
      return <ShrineScreen run={run} content={content} phase={phase} send={send} />;
    case "won":
      return <RunOverScreen dungeon={dungeon} run={run} content={content} won={true} />;
    case "dead":
      return <RunOverScreen dungeon={dungeon} run={run} content={content} won={false} />;
  }
}
