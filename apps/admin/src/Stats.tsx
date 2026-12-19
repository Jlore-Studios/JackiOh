// Statistics (R6026000): the server's stored figures by UTC day over the range picked, a chart and a table
// per group, the open day's peaks so far (R6081000), and a rebuild of one day. Every number is one the
// server sent; a figure a row lacks is "—". Rebuild stays disabled, and sends nothing, while the day is empty
// or only spaces; any other day goes out trimmed and the server judges it.

import { useCallback, useId, useState, type ReactElement } from "react";

import { messageOf } from "./api.ts";
import { useAuthLoss } from "./authLoss.ts";
import { Chart } from "./Chart.tsx";
import { count, NONE, plural } from "./count.ts";
import { LoadError } from "./LoadError.tsx";
import { useRead, when, type SectionProps } from "./section.ts";
import { testids } from "./testids.ts";
import type { DailyFigures, DailyRow, Peak, Spread } from "./types.ts";
import { ADMIN_DAILY_RANGES_DAYS, MS_PER_SECOND } from "./wire.ts";

type Figure = number | null | undefined;

type Column = { label: string; value: (figures: DailyFigures) => Figure; text?: (figures: DailyFigures) => string };

/** Each group's columns; the chart draws `bar` and `line`, two of them. */
type Group = { id: string; title: string; columns: Column[]; bar: number; line: number };

const shownFigure = (value: Figure): string => (value === null || value === undefined ? NONE : count(value));

/** The keys of a map figure across the rows, so every row has the same columns. */
function keysOf(rows: DailyRow[], map: (figures: DailyFigures) => Record<string, number> | undefined): string[] {
  const keys = new Set<string>();
  for (const row of rows) for (const key of Object.keys(map(row.figures) ?? {})) keys.add(key);
  return [...keys].sort();
}

function spreadColumns(label: string, unit: string, pick: (figures: DailyFigures) => Spread | undefined, rows: DailyRow[]): Column[] {
  const percents = rows.find((row) => row.figures.times !== undefined)?.figures.times?.percents;
  const at = (part: string, percent: number | undefined): string =>
    percent === undefined ? `${label} ${part}` : `${label} p${count(percent)}`;
  return [
    { label: `${label} count`, value: (figures) => pick(figures)?.count },
    { label: `${at("median", percents?.median)} (${unit})`, value: (figures) => pick(figures)?.median },
    { label: `${at("high", percents?.high)} (${unit})`, value: (figures) => pick(figures)?.high },
  ];
}

/** The UTC time of day a peak was reached, as the days are UTC. */
/** The UTC hour and minute, "14:05". */
const clock = (at: number): string => new Date(at).toISOString().slice(11, 16);

const peakText = (peak: Peak | undefined, shown: (value: number) => number = (value) => value): string =>
  peak === undefined ? NONE : `${count(shown(peak.value))} at ${clock(peak.at)}`;

const seconds = (ms: number): number => Math.round(ms / MS_PER_SECOND);

function peakColumn(label: string, pick: (figures: DailyFigures) => Peak | undefined, shown?: (value: number) => number): Column {
  return {
    label,
    value: (figures) => {
      const value = pick(figures)?.value;
      return value === undefined || shown === undefined ? value : shown(value);
    },
    text: (figures) => peakText(pick(figures), shown),
  };
}

function groupsOf(rows: DailyRow[]): Group[] {
  const cohorts = rows.reduce((most, row) => Math.max(most, row.figures.players?.cohorts.length ?? 0), 0);
  const cohortDayCount = (at: number): number | undefined =>
    rows.map((row) => row.figures.players?.cohorts[at]?.days).find((value) => value !== undefined);
  const cohortHeading = (at: number): string => {
    const days = cohortDayCount(at);
    return days === undefined ? `Joined ${NONE} days before: played` : `Joined ${count(days)} ${plural(days, "day", "days")} before: played`;
  };
  const modes = keysOf(rows, (figures) => figures.games?.byMode);
  const outcomes = keysOf(rows, (figures) => figures.practice?.byOutcome);
  const reasons = keysOf(rows, (figures) => figures.economy?.jloreGrantedByReason);
  const runModes = [...new Set(rows.flatMap((row) => Object.keys(row.figures.runs ?? {})))].sort();
  const queues = [...new Set(rows.flatMap((row) => Object.keys(row.figures.peaks?.queues ?? {})))].sort();
  return [
    {
      id: "games",
      title: "Games",
      bar: 0,
      line: 1,
      columns: [
        { label: "Games", value: (f) => f.games?.total },
        { label: "Ranked", value: (f) => f.games?.ranked },
        ...modes.map((mode) => ({ label: mode, value: (f: DailyFigures) => f.games?.byMode[mode] })),
        { label: "Person v person", value: (f) => f.games?.bySeats.personVsPerson },
        { label: "Person v AI", value: (f) => f.games?.bySeats.personVsAi },
        { label: "Bot v bot", value: (f) => f.games?.bySeats.botVsBot },
        { label: "Abandoned", value: (f) => f.games?.abandoned },
        { label: "Lost on time", value: (f) => f.games?.lostOnTime },
      ],
    },
    {
      id: "peaks",
      title: "Peaks",
      bar: 1,
      line: 2,
      columns: [
        {
          label: "Sampled minutes",
          value: (f) => f.peaks?.sampledMinutes,
          text: (f) => (f.peaks === undefined ? NONE : f.peaks.sampledMinutes === 0 ? "Asleep" : count(f.peaks.sampledMinutes)),
        },
        peakColumn("Online", (f) => f.peaks?.online),
        peakColumn("Live games", (f) => f.peaks?.liveMatches),
        peakColumn("Sockets", (f) => f.peaks?.sockets),
        ...queues.flatMap((mode) => [
          peakColumn(`${mode} queue`, (f: DailyFigures) => f.peaks?.queues?.[mode]?.depth),
          peakColumn(`${mode} longest wait (s)`, (f: DailyFigures) => f.peaks?.queues?.[mode]?.longestWaitMs, seconds),
        ]),
      ],
    },
    {
      id: "players",
      title: "Players",
      bar: 0,
      line: 1,
      columns: [
        { label: "Active", value: (f) => f.players?.active },
        { label: "New", value: (f) => f.players?.new },
        ...Array.from({ length: cohorts }, (_, at) => ({
          label: cohortHeading(at),
          value: (f: DailyFigures) => f.players?.cohorts[at]?.played,
          text: (f: DailyFigures) => {
            const cohort = f.players?.cohorts[at];
            return cohort === undefined ? NONE : `${count(cohort.played)} of ${count(cohort.created)}`;
          },
        })),
      ],
    },
    {
      id: "times",
      title: "Times",
      bar: 0,
      line: 1,
      columns: [
        ...spreadColumns("Game", "s", (f) => f.times?.gameSeconds, rows),
        ...spreadColumns("Game turns", "turns", (f) => f.times?.gameTurns, rows),
        ...spreadColumns("Queue wait", "s", (f) => f.times?.queueWaitSeconds, rows),
        ...spreadColumns("Turn", "s", (f) => f.times?.turnSeconds, rows),
      ],
    },
    {
      id: "practice",
      title: "Practice",
      bar: 0,
      line: 1,
      columns: [
        { label: "Claims", value: (f) => f.practice?.claims },
        ...outcomes.map((outcome) => ({ label: outcome, value: (f: DailyFigures) => f.practice?.byOutcome[outcome] })),
      ],
    },
    {
      id: "runs",
      title: "Runs",
      bar: 0,
      line: 1,
      columns: runModes.flatMap((mode) => [
        { label: `${mode} finished`, value: (f: DailyFigures) => f.runs?.[mode]?.finished },
        { label: `${mode} won`, value: (f: DailyFigures) => f.runs?.[mode]?.won },
      ]),
    },
    {
      id: "economy",
      title: "Economy",
      bar: 0,
      line: 1,
      columns: [
        { label: "Jlore granted", value: (f) => f.economy?.jloreGranted },
        { label: "Jlore spent", value: (f) => f.economy?.jloreSpent },
        { label: "Packs opened", value: (f) => f.economy?.packsOpened },
        { label: "Cosmetics granted", value: (f) => f.economy?.cosmeticsGranted },
        ...reasons.map((reason) => ({
          label: `Jlore granted: ${reason}`,
          value: (f: DailyFigures) => f.economy?.jloreGrantedByReason[reason],
        })),
      ],
    },
  ];
}

function GroupView({ group, rows }: { group: Group; rows: DailyRow[] }): ReactElement {
  const bar = group.columns[group.bar];
  const line = group.columns[group.line];
  const chartRows = rows.map((row) => ({
    label: row.day,
    bar: bar?.value(row.figures) ?? null,
    line: line?.value(row.figures) ?? null,
  }));
  return (
    <section data-testid={testids.statsGroup(group.id)} aria-label={group.title}>
      <h3>{group.title}</h3>
      {bar === undefined ? null : <p className="note">{`Bars: ${bar.label}. Line: ${line?.label ?? NONE}.`}</p>}
      {bar === undefined ? null : <Chart rows={chartRows} />}
      <div className="scroll">
        <table>
          <thead>
            <tr>
              <th scope="col">Day</th>
              {group.columns.map((column) => (
                <th key={column.label} scope="col">
                  {column.label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.day} data-testid={testids.statsRow} data-day={row.day} data-final={String(row.final)}>
                <td title={`Built ${when(row.builtAt)}`}>{row.final ? row.day : `${row.day} (open)`}</td>
                {group.columns.map((column) => (
                  <td key={column.label}>
                    {column.text === undefined ? shownFigure(column.value(row.figures)) : column.text(row.figures)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

/** The read of one range: its rows, or why it failed. */
type Settled = { days: number | undefined; rows: DailyRow[] | null; error: string | null };

export function Stats({ api, revision, working, run }: SectionProps): ReactElement {
  const ids = useId();
  const [days, setDays] = useState<number | undefined>(ADMIN_DAILY_RANGES_DAYS[0]);
  const [day, setDay] = useState("");
  const trimmedDay = day.trim();
  const reportAuthLoss = useAuthLoss();
  // The loader keeps the range it asked for, and a failure too: `useRead` keeps the last answer through the
  // next read and past a failure, so what it holds is another range's until this one's settles.
  const read = useRead(
    useCallback(
      async (): Promise<Settled> =>
        api.statsDaily(days).then(
          (answer) => ({ days, rows: answer.rows, error: null }),
          (cause: unknown) => ({ days, rows: null, error: reportAuthLoss(cause) ? null : messageOf(cause) }),
        ),
      [api, days, reportAuthLoss],
    ),
    revision,
  );
  const settled = read.value !== null && read.value.days === days ? read.value : null;
  const rows = settled?.rows ?? null;
  const error = settled?.error ?? null;
  const newest = rows?.at(-1);
  const today = newest === undefined || newest.final ? undefined : newest.figures.peaks;

  return (
    <section data-testid={testids.stats} aria-labelledby={`${ids}-heading`}>
      <h2 id={`${ids}-heading`}>Statistics</h2>
      <p className="note">
        One row a UTC day, built by the server; today&apos;s and yesterday&apos;s are open and rebuilt hourly while it is
        awake, older ones final. Peaks are sampled each minute the server is awake; a day it slept through reads Asleep.
      </p>
      <div className="row" role="group" aria-label="Days">
        {ADMIN_DAILY_RANGES_DAYS.map((range) => (
          <button
            key={range}
            type="button"
            data-testid={testids.statsRange(range)}
            aria-pressed={days === range}
            onClick={() => {
              setDays(range);
            }}
          >
            {`${count(range)} days`}
          </button>
        ))}
      </div>
      <LoadError error={error} retry={read.retry} />
      {rows === null ? (
        error === null ? (
          <p>…</p>
        ) : null
      ) : rows.length === 0 ? (
        <p data-testid={testids.statsEmpty}>No day in this range has been built yet.</p>
      ) : (
        <>
          {today === undefined || newest === undefined ? null : (
            <p data-testid={testids.statsToday}>
              {today.sampledMinutes === 0
                ? `${newest.day} so far: asleep, no minute sampled.`
                : `${newest.day} so far: ${peakText(today.online)} online, ${peakText(today.liveMatches)} live games, ${peakText(today.sockets)} sockets, over ${count(today.sampledMinutes)} sampled minutes.`}
            </p>
          )}
          {groupsOf(rows).map((group) => (
            <GroupView key={group.id} group={group} rows={rows} />
          ))}
        </>
      )}
      <form
        className="row"
        onSubmit={(event) => {
          event.preventDefault();
          if (trimmedDay === "") {
            return;
          }
          run(async () => {
            const answer = await api.rebuildDay(trimmedDay);
            return `Rebuilt ${answer.row.day}.`;
          });
        }}
      >
        <label htmlFor={`${ids}-day`}>Rebuild a day (YYYY-MM-DD)</label>
        <input
          id={`${ids}-day`}
          data-testid={testids.statsDay}
          value={day}
          disabled={working}
          onChange={(event) => {
            setDay(event.target.value);
          }}
        />
        <button type="submit" data-testid={testids.statsRebuild} disabled={working || trimmedDay === ""}>
          Rebuild
        </button>
      </form>
    </section>
  );
}
