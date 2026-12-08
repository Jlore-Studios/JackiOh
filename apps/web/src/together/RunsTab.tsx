// R6063305: Play together's Runs tab (`/together?section=runs`, SPEC §15.14): each friend's run in progress
// and recent runs, newest upload first, as `GET /api/runs/friends` lists them. Opening one reads its file
// (`GET /api/runs/:profileId/:runId`) and folds it in this browser (`dungeon/FriendRun.tsx`). Nothing here is
// a rule (CLAUDE.md rule 7): the list is the server's answer and each run's numbers are its owner's.

import { useState, type ReactElement } from "react";

import Username from "../auth/Username.tsx";
import { FriendRun } from "../dungeon/FriendRun.tsx";
import { EmptyState } from "../empty/EmptyState.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { messageOf } from "../net/errors.ts";
import { getFriendRun, getFriendsRuns, type FriendRun as Listed, type FriendRunFile } from "../net/runs.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { usePolled } from "./session.ts";
import { runsTestid } from "./testids.ts";

/** What a row says of a run: where it stands, or how it ended. */
function standing(run: Listed): string {
  const { summary } = run;
  const row = t("Row {row}", { row: String(summary.rowReached) });
  const hp = t("{hp}/{maxHp} HP", { hp: String(summary.hp), maxHp: String(summary.maxHp) });
  const score = t("Score: {score}", { score: String(summary.score) });
  if (summary.phase === "won") return [t("Won"), row, score].join(" · ");
  if (run.finished) return [t("Lost"), row, score].join(" · ");
  const facing = summary.enemy === null ? null : t("Facing {enemy}", { enemy: t(summary.enemy) });
  return [t("In progress"), row, hp, ...(facing === null ? [] : [facing]), score].join(" · ");
}

type Opened = { kind: "loading"; key: string } | { kind: "ready"; run: FriendRunFile } | { kind: "failed"; message: string };

export function RunsTab(): ReactElement {
  useLocale();
  const [runs, reloadRuns] = usePolled(getFriendsRuns, null);
  const [opened, setOpened] = useState<Opened | null>(null);

  const open = (run: Listed): void => {
    const key = `${run.owner.profileId}/${run.runId}`;
    setOpened({ kind: "loading", key });
    getFriendRun(run.owner.profileId, run.runId).then(
      (file) => {
        setOpened((now) =>
          now?.kind === "loading" && now.key === key
            ? file === null
              ? { kind: "failed", message: t("This run is no longer shared.") }
              : { kind: "ready", run: file }
            : now,
        );
      },
      (cause: unknown) => {
        setOpened((now) => (now?.kind === "loading" && now.key === key ? { kind: "failed", message: t(messageOf(cause)) } : now));
      },
    );
  };

  const back = (): void => {
    setOpened(null);
    reloadRuns();
  };

  if (opened?.kind === "ready") return <FriendRun run={opened.run} onBack={back} />;

  return (
    <section className="lobby-card together-panel" aria-label={t("Runs")}>
      {opened?.kind === "loading" ? <Skeleton variant="rows" label={t("Loading the run…")} /> : null}
      {opened?.kind === "failed" ? (
        <p className="notice" role="alert">
          {opened.message}
        </p>
      ) : null}
      {runs.kind === "loading" ? <Skeleton variant="rows" label={t("Loading your friends' runs…")} /> : null}
      {runs.kind === "failed" ? (
        <>
          <p className="notice" role="alert">
            {t(runs.message)}
          </p>
          <div className="row">
            <button type="button" data-testid={runsTestid.retry} onClick={reloadRuns}>
              {t("Try again")}
            </button>
          </div>
        </>
      ) : null}
      {runs.kind === "ready" && runs.value.length === 0 ? (
        <EmptyState text={t("When a friend plays a dungeon run, it is listed here.")} testId={runsTestid.none} />
      ) : null}
      {runs.kind === "ready" && runs.value.length > 0 ? (
        <ul className="together-list">
          {runs.value.map((run) => (
            <li
              key={`${run.owner.profileId}-${run.runId}`}
              className="together-row"
              data-testid={runsTestid.row}
              data-run-id={run.runId}
              data-owner={run.owner.profileId}
            >
              <span className="together-row__who">
                <Username name={run.owner.username} />
                <span className="together-row__status">{standing(run)}</span>
              </span>
              <span className="together-row__actions">
                <button
                  type="button"
                  data-testid={runsTestid.open}
                  onClick={() => {
                    open(run);
                  }}
                >
                  {t("Open")}
                </button>
              </span>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}
