// #6025 Traffic: what Cloudflare counted passing through the zone, read from its analytics by this
// dashboard's own Worker (which wakes no container). The site sends no analytics beacon on purpose (the
// privacy page promises no third-party trackers); these are Cloudflare's counts, shown verbatim
// (CLAUDE.md rule 7): requests, visits and bytes per hour or day, split by hostname, and each Worker's
// invocations and errors and each container's awake hours and cost.

import { useCallback, useId, useState, type ReactElement } from "react";

import { Chart } from "./Chart.tsx";
import { count } from "./count.ts";
import { useRead, type SectionProps } from "./section.ts";
import { testids } from "./testids.ts";
import type { TrafficDays, TrafficHost, TrafficPanel, TrafficReport } from "./types.ts";

const DAY_CHOICES: readonly TrafficDays[] = [1, 7, 30];

const DAY_NAMES: Readonly<Record<TrafficDays, string>> = { 1: "Day", 7: "7 days", 30: "30 days" };

/** What the caption calls each window ("in the last day"), apart from the button labels. */
const WINDOW_PHRASES: Readonly<Record<TrafficDays, string>> = {
  1: "the last day",
  7: "7 days",
  30: "30 days",
};

/** What the tab says when the plan's dimensions did not give a panel (the issue's "says so" notes). */
const PANEL_NOTES: Readonly<Record<TrafficPanel, string>> = {
  status: "Cloudflare's plan did not give status codes, so the tab shows no status table.",
  paths: "Cloudflare's plan did not give request paths, so the tab shows no path table.",
  countries: "Cloudflare's plan did not give countries, so the tab shows no country table.",
  workers: "Cloudflare's plan did not give the Workers' invocations, so the tab shows no Worker table.",
  api404s: "Cloudflare's plan did not give the 404s answered under /api/, so the tab shows none.",
  containers: "Cloudflare's plan did not give the containers' samples, so the tab shows no awake hours.",
};

/** The last good answer, whichever window it is for: `useRead` keeps it on screen while the next loads. */
function reportFor(
  answer: TrafficReport | { error: { code: string; message: string } } | null,
): TrafficReport | null {
  if (answer === null || "error" in answer) return null;
  return answer;
}

function HostSection({ host, missing }: { host: TrafficHost; missing: ReadonlySet<TrafficPanel> }): ReactElement {
  return (
    <section data-testid={testids.trafficHost(host.hostname)} aria-label={host.hostname}>
      <h3>{host.hostname}</h3>
      <Chart
        rows={host.buckets.map((bucket) => ({ label: bucket.start, bar: bucket.requests, line: bucket.visits }))}
      />
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">Bucket</th>
              <th scope="col">Bytes</th>
            </tr>
          </thead>
          <tbody>
            {host.buckets.map((bucket) => (
              <tr key={bucket.start}>
                <td>{bucket.start}</td>
                <td>{count(bucket.bytes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {missing.has("status") ? null : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col">Status</th>
                <th scope="col">Requests</th>
              </tr>
            </thead>
            <tbody>
              {host.statusByClass.map((row) => (
                <tr key={row.class}>
                  <td>{row.class}</td>
                  <td>{count(row.requests)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {missing.has("paths") ? null : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col">Path</th>
                <th scope="col">Requests</th>
              </tr>
            </thead>
            <tbody>
              {host.topPaths.map((row) => (
                <tr key={row.path}>
                  <td>{row.path}</td>
                  <td>{count(row.requests)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {missing.has("countries") ? null : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th scope="col">Country</th>
                <th scope="col">Visits</th>
              </tr>
            </thead>
            <tbody>
              {host.topCountries.map((row) => (
                <tr key={row.country}>
                  <td>{row.country}</td>
                  <td>{count(row.visits)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}

export function Traffic({ api, revision }: SectionProps): ReactElement {
  const ids = useId();
  const [days, setDays] = useState<TrafficDays>(7);
  const read = useRead(
    useCallback(() => api.traffic(days), [api, days]),
    revision,
  );
  const report = reportFor(read.value);
  // The caption names the window whose figures are shown, never the incoming one.
  const shownDays = report?.days ?? days;
  const loadingDays = report !== null && report.days !== days && read.error === null ? days : null;
  const message = read.value !== null && "error" in read.value ? read.value.error.message : null;
  const missing = new Set(report?.unavailable ?? []);

  return (
    <section data-testid={testids.traffic} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Traffic</h2>
      <p className="note">
        {`What Cloudflare counted in ${WINDOW_PHRASES[shownDays]}, per hostname: requests (bars), visits (line) and bytes. No beacon: the page sends nothing.`}
      </p>
      <div className="row" role="group" aria-label="Window" data-testid={testids.trafficDays}>
        {DAY_CHOICES.map((choice) => (
          <button
            key={choice}
            type="button"
            data-testid={testids.trafficDay(choice)}
            aria-pressed={days === choice}
            onClick={() => {
              setDays(choice);
            }}
          >
            {DAY_NAMES[choice]}
          </button>
        ))}
      </div>
      {read.error === null ? null : (
        <p className="error" data-testid={testids.loadError}>
          {read.error}
        </p>
      )}
      {message === null ? null : (
        <p className="note" data-testid={testids.trafficNote}>
          {message}
        </p>
      )}
      {loadingDays === null ? null : (
        <p className="note" data-testid={testids.trafficNote}>
          {`Loading the figures for ${WINDOW_PHRASES[loadingDays]}; the tables below are still for ${WINDOW_PHRASES[shownDays]}.`}
        </p>
      )}
      {report === null ? (
        <p>…</p>
      ) : (
        <>
          {report.unavailable.map((panel) => (
            <p className="note" key={panel} data-testid={testids.trafficNote}>
              {PANEL_NOTES[panel]}
            </p>
          ))}
          {report.hosts.map((host) => (
            <HostSection key={host.hostname} host={host} missing={missing} />
          ))}
          {missing.has("workers") && missing.has("api404s") ? null : (
            <section data-testid={testids.trafficWorkers} aria-label="Workers">
              <h3>Workers</h3>
              <div className="scroll">
                <table>
                  <thead>
                    <tr>
                      <th scope="col">Worker</th>
                      <th scope="col">Invocations</th>
                      <th scope="col">Errors</th>
                      <th scope="col">404s under /api/</th>
                    </tr>
                  </thead>
                  <tbody>
                    {report.workers.map((row) => (
                      <tr key={row.worker}>
                        <td>{row.worker}</td>
                        <td>{missing.has("workers") ? "Not given" : count(row.invocations)}</td>
                        <td>{missing.has("workers") ? "Not given" : count(row.errors)}</td>
                        <td>{row.api404s === null ? "Not given" : count(row.api404s)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          )}
          {missing.has("containers") ? null : (
            <section data-testid={testids.trafficContainers} aria-label="Containers">
              <h3>Containers</h3>
              <div className="scroll">
                <table>
                  <thead>
                    <tr>
                      <th scope="col">Container</th>
                      <th scope="col">Day</th>
                      <th scope="col">Awake hours</th>
                      <th scope="col">Dollars</th>
                    </tr>
                  </thead>
                  <tbody>
                    {report.containers.map((container) =>
                      container.days.map((day) => (
                        <tr key={`${container.container}-${day.day}`}>
                          <td>{container.container}</td>
                          <td>{day.day}</td>
                          <td>{count(day.hours)}</td>
                          <td>{count(day.dollars)}</td>
                        </tr>
                      )),
                    )}
                  </tbody>
                </table>
              </div>
            </section>
          )}
        </>
      )}
    </section>
  );
}
