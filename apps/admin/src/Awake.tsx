// #6022 Server: whether the game server is awake, asked without waking it, and its last wakes.

import { useCallback, useId, type ReactElement } from "react";

import { count } from "./count.ts";
import { useRead, when, type SectionProps } from "./section.ts";
import { testids } from "./testids.ts";
import type { AwakeReport } from "./types.ts";

export function awakeText(report: AwakeReport): string {
  if (report.running) return report.startedAt === null ? "Awake" : `Awake since ${when(report.startedAt)}`;
  const stop = report.wakes.find((wake) => wake.kind === "stop");
  return stop === undefined ? "Asleep" : `Asleep since ${when(stop.at)}`;
}

const timeOrNone = (ms: number | null, none: string): string => (ms === null ? none : when(ms));

export function Awake({ api, revision }: SectionProps): ReactElement {
  const ids = useId();
  const read = useRead(
    useCallback(() => api.awake(), [api]),
    revision,
  );
  const report = read.value;

  return (
    <section data-testid={testids.awake} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Server</h2>
      {read.error === null ? null : (
        <p className="error" data-testid={testids.loadError}>
          {read.error}
        </p>
      )}
      {report === null ? (
        <p>…</p>
      ) : (
        <>
          <p data-testid={testids.awakeState} data-running={String(report.running)}>
            {awakeText(report)}
          </p>
          <dl className="facts">
            <dt>Last request</dt>
            <dd data-testid={testids.awakeLastRequest}>{timeOrNone(report.lastRequestAt, "None since the Worker started")}</dd>
            <dt>Sleeps at</dt>
            <dd data-testid={testids.awakeSleepsAt}>{timeOrNone(report.sleepsAt, "Not while asleep or busy")}</dd>
            <dt>In flight</dt>
            <dd data-testid={testids.awakeInFlight}>{report.inFlight === null ? "None" : count(report.inFlight)}</dd>
            <dt>Deployed commit</dt>
            <dd data-testid={testids.awakeCommit}>
              <code>{report.deployedCommit ?? "Unknown"}</code>
            </dd>
          </dl>
          <ol>
            {report.wakes.map((wake) => (
              <li key={`${wake.kind}-${String(wake.at)}`} data-testid={testids.awakeWake} data-kind={wake.kind}>
                {`${wake.kind === "start" ? "Started" : "Stopped"} ${when(wake.at)}`}
              </li>
            ))}
          </ol>
        </>
      )}
    </section>
  );
}
