// #6022 Server: whether the game server is awake, read from the site Worker's `Server` object, which answers
// without waking it (apps/admin/README.md, Three locks). Awake since its last start, or asleep since its last
// stop, then the last starts and stops, newest first. #6021's Overview tab is where this tile belongs.

import { useCallback, useId, type ReactElement } from "react";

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
            <dd data-testid={testids.awakeInFlight}>{report.inFlight === null ? "None" : String(report.inFlight)}</dd>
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
