// #6028 Pipeline: what is live where (main, staging, production), the super runs, the alerts that are open, and the
// hosts' usage and the gather lane's games. The Worker answers it without waking the server and holds the answer ten
// minutes; a part it could not read says why and the rest still show. Also whether the bot's token passed its last
// daily check (#6012), each super run on staging as one line (#6077) and what waits on a person (#6078).

import { useCallback, useId, type ReactElement } from "react";

import { Chart, type ChartRow } from "./Chart.tsx";
import { count, plural } from "./count.ts";
import { LoadError } from "./LoadError.tsx";
import { useRead, when, type SectionProps } from "./section.ts";
import { testids } from "./testids.ts";
import type {
  BotTokenChecks,
  BranchHead,
  GatherDay,
  Part,
  PipelineResponse,
  SiteDeploy,
  SuperLine,
  SuperRun,
  UsageRow,
  WaitingList,
} from "./types.ts";

/** A branch more than this far behind the one before it is shown red. */
export const STALE_HOURS = 24;
const HOURS_PER_DAY = 24;
const MS_PER_HOUR = 3_600_000;
const SHORT_COMMIT = 7;

export const shortCommit = (commit: string): string => commit.slice(0, SHORT_COMMIT);

/** "3 h" under two days, "8 d" after. */
export function durationText(hours: number): string {
  if (hours < 1) return "under 1 h";
  if (hours < 2 * HOURS_PER_DAY) return `${count(Math.round(hours))} h`;
  return `${count(Math.floor(hours / HOURS_PER_DAY))} d`;
}

export const isStale = (head: BranchHead): boolean => head.hoursBehind !== null && head.hoursBehind > STALE_HOURS;

const BRANCH_TITLES: Record<BranchHead["branch"], string> = {
  main: "main",
  _staging: "staging",
  _production: "production",
};

function Unavailable({ reason }: { reason: string }): ReactElement {
  return (
    <p className="note" data-testid={testids.pipelineUnavailable}>
      {`Not available: ${reason}`}
    </p>
  );
}

/** The part's value through `show`, or why it is not there. */
function Shown<T>({ part, show }: { part: Part<T>; show: (value: T) => ReactElement }): ReactElement {
  return part.available ? show(part.value) : <Unavailable reason={part.reason} />;
}

function deployedText(deploy: Part<SiteDeploy | null> | undefined): string {
  if (deploy === undefined) return "—";
  if (!deploy.available) return `Not available: ${deploy.reason}`;
  return deploy.value === null ? "none found" : `${shortCommit(deploy.value.commit)}, ${when(deploy.value.at)}`;
}

function behindText(head: BranchHead): string {
  if (head.behind === null || head.hoursBehind === null) return head.branch === "main" ? "—" : "unknown";
  return `${count(head.behind)} ${plural(head.behind, "commit", "commits")}, ${durationText(head.hoursBehind)}`;
}

function Branches({ report }: { report: PipelineResponse }): ReactElement {
  const deploys: Partial<Record<BranchHead["branch"], Part<SiteDeploy | null>>> = {
    _staging: report.stagingDeploy,
    _production: report.productionDeploy,
  };
  return (
    <Shown
      part={report.branches}
      show={(heads) => (
        <table>
          <thead>
            <tr>
              <th scope="col">Branch</th>
              <th scope="col">Commit</th>
              <th scope="col">Age</th>
              <th scope="col">Behind</th>
              <th scope="col">Deployed</th>
            </tr>
          </thead>
          <tbody>
            {heads.map((head) => (
              <tr
                key={head.branch}
                className={isStale(head) ? "error" : undefined}
                data-testid={testids.pipelineBranch}
                data-branch={head.branch}
                data-stale={String(isStale(head))}
              >
                <th scope="row">{BRANCH_TITLES[head.branch]}</th>
                <td>
                  <code>{shortCommit(head.commit)}</code>
                </td>
                <td>{durationText((report.generatedAt - head.committedAt) / MS_PER_HOUR)}</td>
                <td>{behindText(head)}</td>
                <td data-testid={testids.pipelineDeployed}>{deployedText(deploys[head.branch])}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    />
  );
}

function SuperRuns({ title, part }: { title: string; part: Part<SuperRun[]> }): ReactElement {
  return (
    <>
      <h3>{title}</h3>
      <Shown
        part={part}
        show={(runs) =>
          runs.length === 0 ? (
            <p>No runs found.</p>
          ) : (
            <ol>
              {runs.map((run) => (
                <li key={run.id} data-testid={testids.pipelineSuperRun} data-conclusion={run.conclusion ?? run.status}>
                  <a href={run.url}>{`${run.conclusion ?? run.status}, ${when(run.createdAt)}`}</a>
                  {` at ${shortCommit(run.sha)}`}
                  {run.failedJobs.length === 0 ? null : (
                    <ul>
                      {run.failedJobs.map((job) => (
                        <li key={job.url} data-testid={testids.pipelineFailedJob}>
                          <a href={job.url}>{job.name}</a>
                        </li>
                      ))}
                    </ul>
                  )}
                </li>
              ))}
            </ol>
          )
        }
      />
    </>
  );
}

/** #6012: the token's last daily check (spec-fold.yml's step "BOT_GITHUB_TOKEN is accepted"), and its last pass. */
function BotToken({ checks }: { checks: BotTokenChecks }): ReactElement {
  const { latest, lastAccepted } = checks;
  if (latest === null) {
    return (
      <p data-testid={testids.pipelineToken} data-state="unchecked">
        No spec-fold run on main looked at has checked BOT_GITHUB_TOKEN.
      </p>
    );
  }
  return (
    <p
      data-testid={testids.pipelineToken}
      data-state={latest.accepted ? "accepted" : "refused"}
      className={latest.accepted ? undefined : "error"}
    >
      <a href={latest.url}>{`${latest.accepted ? "Accepted" : "Refused"} ${when(latest.at)}`}</a>
      {latest.accepted ? null : (
        <>
          {"; "}
          {lastAccepted === null ? (
            "not accepted in any spec-fold run on main looked at"
          ) : (
            <a href={lastAccepted.url}>{`last accepted ${when(lastAccepted.at)}`}</a>
          )}
        </>
      )}
    </p>
  );
}

const orDash = (value: number | null): string => (value === null ? "—" : count(value));

/** #6077: a line a super run on staging, newest first, from the data branch. */
function SuperLines({ lines }: { lines: SuperLine[] }): ReactElement {
  if (lines.length === 0) return <p>No runs recorded yet.</p>;
  return (
    <table>
      <thead>
        <tr>
          <th scope="col">Run</th>
          <th scope="col">Commit</th>
          <th scope="col">Halves</th>
          <th scope="col">Gating half</th>
          <th scope="col">Findings standing</th>
          <th scope="col">Oldest (days)</th>
        </tr>
      </thead>
      <tbody>
        {lines.map((line) => (
          <tr
            key={line.run}
            className={line.gating === "failed" ? "error" : undefined}
            data-testid={testids.pipelineSuperLine}
            data-gating={line.gating}
          >
            <td>
              <a href={line.url}>{line.date}</a>
            </td>
            <td>
              <code>{shortCommit(line.commit)}</code>
            </td>
            <td>{line.halves}</td>
            <td>{line.gating}</td>
            <td>{orDash(line.findings)}</td>
            <td>{orDash(line.oldestDays)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** #6078: the issues a workflow opened that wait on a person, oldest first, as spec-fold.yml's daily run listed them. */
function Waiting({ list }: { list: WaitingList }): ReactElement {
  return (
    <>
      <p className="note">{`Listed ${when(list.at)} by the daily spec fold run, oldest first.`}</p>
      {list.issues.length === 0 ? (
        <p>Nothing waits on a person.</p>
      ) : (
        <ul>
          {list.issues.map((issue) => (
            <li
              key={issue.number}
              className={issue.assignees.length === 0 ? "error" : undefined}
              data-testid={testids.pipelineWaiting}
              data-issue={issue.number}
            >
              {`${count(issue.days)} ${plural(issue.days, "day", "days")}: `}
              <a href={issue.url}>{`#${String(issue.number)} ${issue.title}`}</a>
              {issue.assignees.length === 0
                ? ", assigned to nobody"
                : `, assigned to ${issue.assignees.map((login) => `@${login}`).join(", ")}`}
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

/** One chart row a day: `bar` is one site's figure and `line` another's. */
function siteRows(rows: UsageRow[], figure: (row: UsageRow) => number | null, bar: string, line: string): ChartRow[] {
  const days = new Map<string, ChartRow>();
  for (const row of rows) {
    const value = figure(row);
    if (value === null || (row.site !== bar && row.site !== line)) continue;
    const held = days.get(row.day) ?? { label: row.day, bar: 0, line: 0 };
    if (row.site === bar) held.bar = value;
    else held.line = value;
    days.set(row.day, held);
  }
  return [...days.values()].sort((a, b) => a.label.localeCompare(b.label));
}

const gatherRows = (days: GatherDay[]): ChartRow[] =>
  days.map((day) => ({ label: `${day.day} ${day.version}`, bar: day.played, line: day.filed }));

function Charted({
  id,
  title,
  note,
  rows,
}: {
  id: "database" | "awake" | "gather";
  title: string;
  note: string;
  rows: ChartRow[];
}): ReactElement {
  return (
    <div data-testid={testids.pipelineChart(id)}>
      <h3>{title}</h3>
      <p className="note">{note}</p>
      {rows.length === 0 ? <p>Nothing recorded yet.</p> : <Chart rows={rows} />}
    </div>
  );
}

export function Pipeline({ api, revision }: SectionProps): ReactElement {
  const ids = useId();
  const read = useRead(
    useCallback(() => api.pipeline(), [api]),
    revision,
  );
  const report = read.value;

  return (
    <section data-testid={testids.pipeline} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Pipeline</h2>
      <LoadError error={read.error} retry={read.retry} />
      {report === null ? (
        <p>…</p>
      ) : (
        <>
          <p className="note">
            {`Read ${when(report.generatedAt)}; held ten minutes. A branch is red when it trails the one before it by more than ${count(STALE_HOURS)} hours.`}
          </p>
          <h3>Branches</h3>
          <Branches report={report} />

          <h3>The bot&apos;s token (BOT_GITHUB_TOKEN)</h3>
          <Shown part={report.botToken} show={(checks) => <BotToken checks={checks} />} />

          <h2>Super runs</h2>
          <SuperRuns title="main (the scheduled run)" part={report.mainSuperRuns} />
          <SuperRuns title="staging (the dispatched run)" part={report.stagingSuperRuns} />
          <h3>Each run on staging, as one line</h3>
          <Shown part={report.superLines} show={(lines) => <SuperLines lines={lines} />} />

          <h2>Alerts open</h2>
          <Shown
            part={report.alerts}
            show={(alerts) =>
              alerts.length === 0 ? (
                <p>None.</p>
              ) : (
                <ul>
                  {alerts.map((alert) => (
                    <li key={alert.number} data-testid={testids.pipelineAlert} data-issue={alert.number}>
                      <a href={alert.url}>{`#${String(alert.number)} ${alert.title}`}</a>
                      {` opened ${when(alert.createdAt)}`}
                    </li>
                  ))}
                </ul>
              )
            }
          />

          <h2>Waiting on a person</h2>
          <Shown part={report.waiting} show={(list) => <Waiting list={list} />} />

          <h2>Hosts</h2>
          <Shown
            part={report.usage}
            show={(rows) => (
              <>
                <Charted
                  id="database"
                  title="Database size (MB)"
                  note="Bars: production. Line: staging."
                  rows={siteRows(rows, (row) => row.databaseMb, "production", "staging")}
                />
                <Charted
                  id="awake"
                  title="Container awake hours a day"
                  note="Bars: production. Line: staging."
                  rows={siteRows(rows, (row) => row.awakeHours, "production", "staging")}
                />
              </>
            )}
          />

          <h2>Gather</h2>
          <Shown
            part={report.gather}
            show={(days) => (
              <Charted
                id="gather"
                title="Games a day, by version"
                note="Bars: games played. Line: games filed (folded into a database)."
                rows={gatherRows(days)}
              />
            )}
          />
        </>
      )}
    </section>
  );
}
