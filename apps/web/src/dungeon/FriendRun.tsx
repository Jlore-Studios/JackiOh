// R6063305: a friend's dungeon run, opened from Play together's Runs tab (SPEC §15.14). The server sends the
// run's file as its owner's client kept it and folds nothing; this browser folds it with the run crate
// (`runFold`) on the content of the catalog version the run started on, as a run kept on the device is
// folded (R3496000), and shows what the fold says: the map with the route taken, the deck, relics,
// blessings and curses (the Your run panel's body), each fight's result and the score. A file this build
// cannot fold shows as unavailable rather than as anything guessed. Presentation only (CLAUDE.md rule 7).
// R6063306: "Play this seed" opens the start screen with the run's seed typed in.

import { useMemo, type ReactElement } from "react";

import type { RunAction, RunContent, RunFile, RunState } from "@jackioh/run";

import Username from "../auth/Username.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { navigate } from "../net/navigate.ts";
import type { FriendRunFile } from "../net/runs.ts";
import { runsTestid } from "../together/testids.ts";
import { runFold, runScore } from "../wasm/index.ts";
import { DUNGEON_ROW_OFFSET } from "./config.ts";
import { MapGraph } from "./map/MapGraph.tsx";
import { RunPanelBody } from "./map/RunPanel.tsx";
import { playSeedPath } from "./seed.ts";
import { contentForVersion, runFinished } from "./store.ts";

import "./dungeon.css";
import "./map/run.css";

/** A friend's run as this build folds it, or null when it cannot. */
export type FoldedFriendRun = { state: RunState; content: RunContent };

/** R6063305: the file folded on its catalog version's content; null when the version is gone or the log refused. */
export function foldFriendRun(file: RunFile, catalog: string | null): FoldedFriendRun | null {
  try {
    const content = contentForVersion(catalog, file.setup.sovereigns === true);
    if (content === null) return null;
    const folded = runFold(file, content);
    return "error" in folded ? null : { state: folded.state, content };
  } catch {
    return null;
  }
}

type FightResult = Extract<RunAction, { type: "fightOver" }>;

/** R6063305: each fight's report as the run's log holds it, in the order fought. */
export function fightsOf(file: RunFile): FightResult[] {
  return file.log.filter((action): action is FightResult => action.type === "fightOver");
}

/** #3587: the columns stepped onto, one per `go`, as the store marks the player's own path. */
function trailOf(file: RunFile): number[] {
  return file.log.filter((action) => action.type === "go").map((action) => action.col);
}

type FriendRunProps = {
  run: FriendRunFile;
  onBack: () => void;
};

export function FriendRun({ run, onBack }: FriendRunProps): ReactElement {
  useLocale();
  const folded = useMemo(() => foldFriendRun(run.file, run.catalog), [run.file, run.catalog]);
  const fights = useMemo(() => fightsOf(run.file), [run.file]);
  const trail = useMemo(() => trailOf(run.file), [run.file]);
  const over = folded === null ? run.finished : runFinished(folded.state);
  return (
    <section className="lobby-card together-panel friend-run" data-testid={runsTestid.view} data-run-id={run.runId}>
      <div className="row">
        <button type="button" className="button-secondary" data-testid={runsTestid.back} onClick={onBack}>
          {t("Back to runs")}
        </button>
        <button
          type="button"
          data-testid={runsTestid.playSeed}
          onClick={() => {
            navigate(playSeedPath(run.seed));
          }}
        >
          {t("Play this seed")}
        </button>
      </div>
      <h2>
        <Username name={run.owner.username} />
      </h2>
      <p>
        {t("Seed: {seed}", { seed: run.seed })}
        {run.daily ? ` · ${t("Daily run")}` : null}
        {` · ${over ? (folded?.state.phase.phase === "won" ? t("Won") : t("Lost")) : t("In progress")}`}
      </p>
      {folded === null ? (
        <p className="notice" role="status" data-testid={runsTestid.unavailable}>
          {t("This run can't be shown on this version of the game.")}
        </p>
      ) : (
        <>
          <p data-testid={runsTestid.score}>
            {t("Score: {score}", { score: String(runScore(folded.state, folded.content)) })}
            {` · ${t("Row reached")}: ${String(folded.state.row === null ? 0 : folded.state.row + DUNGEON_ROW_OFFSET)}`}
          </p>
          <section className="dungeon-run-map" aria-label={t("Map")}>
            <div className="dungeon-run-map__scroll">
              <MapGraph run={folded.state} content={folded.content} trail={trail} />
            </div>
          </section>
          <section className="dungeon-run-panel__section">
            <h3 className="dungeon-run-panel__heading">{t("Fights")}</h3>
            {fights.length === 0 ? (
              <p className="dungeon-run-note">{t("No fights yet.")}</p>
            ) : (
              <ol data-testid={runsTestid.fights}>
                {fights.map((fight, index) => (
                  <li key={index} data-testid={runsTestid.fight} data-won={fight.won ? "true" : "false"}>
                    {fight.won
                      ? t("Fight {n}: won", { n: String(index + 1) })
                      : t("Fight {n}: lost", { n: String(index + 1) })}
                  </li>
                ))}
              </ol>
            )}
          </section>
          <RunPanelBody run={folded.state} content={folded.content} />
        </>
      )}
    </section>
  );
}
