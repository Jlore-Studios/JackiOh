// Every number the dashboard shows is grouped through `count()`: no shown text builds a number with
// `String()`. Shaped like no-raw-html.test.ts: the patterns are built from pieces so this file does not
// match itself.

import { describe, expect, it } from "vitest";

const SOURCES = import.meta.glob("./**/*.tsx", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

/** Test helpers and this scan's own proves: never shown. */
const isTest = (path: string): boolean => /\.test\.tsx$/u.test(path) || /shown-counts/u.test(path);

/** `String(` inside one of these JSX attributes is a machine value, never shown text. One level of `${…}` nests, as in a wake row's key. */
const ATTRIBUTE = new RegExp(
  `\\b(?:${["key", "data-[\\w-]+", "aria-[\\w-]+"].join("|")})=\\{(?:[^{}]|\\{[^{}]*\\})*\\}`,
  "gu",
);

/** What to look for: the call this file is named after, built from pieces so this file stays clean. A method whose name ends in it (`toISOString(`) is not the call. */
const SHOWN_CALL = (): RegExp => new RegExp(`\\b${"String"}\\s*\\(`, "u");

/**
 * The only shown-text `String(` calls the scan excuses, each with its reason. A new number on the
 * dashboard is written `count(x)` instead of `String(x)`; anything else joins this list with its reason.
 */
const EXCEPTIONS: ReadonlyArray<{ file: string; snippet: string; reason: string }> = [
  {
    file: "Chart.tsx",
    // SVG geometry, not shown text: the polyline's points are coordinates, never read as a number.
    snippet: "centerX(index)",
    reason: "SVG geometry, not shown text",
  },
  {
    file: "Pipeline.tsx",
    // Issue numbers read ungrouped, as GitHub writes them ("#40", never "#4,0").
    snippet: "alert.number",
    reason: "GitHub issue numbers read ungrouped, as GitHub writes them",
  },
  {
    file: "Pipeline.tsx",
    // #6078: an issue that waits on a person, likewise.
    snippet: "issue.number",
    reason: "GitHub issue numbers read ungrouped, as GitHub writes them",
  },
];

const shownLines = (path: string, source: string): string[] =>
  source.split("\n").filter((line) => {
    const withoutAttributes = line.replace(ATTRIBUTE, "");
    if (!SHOWN_CALL().test(withoutAttributes)) return false;
    return !EXCEPTIONS.some(({ file, snippet }) => path.endsWith(`/${file}`) && line.includes(snippet));
  });

const scanned = (): Array<[string, string]> => Object.entries(SOURCES).filter(([path]) => !isTest(path));

describe("dashboard numbers read grouped", () => {
  it("scans every non-test source of the page", () => {
    const paths = Object.keys(SOURCES);
    for (const expected of ["Stats.tsx", "Chart.tsx", "Pipeline.tsx", "Leaderboard.tsx", "Live.tsx", "Awake.tsx"]) {
      expect(
        paths.some((path) => path.endsWith(`/${expected}`)),
        `${expected} is scanned`,
      ).toBe(true);
    }
  });

  it("flags a shown-text String( line and passes attribute lines", () => {
    expect(shownLines("./Stats.tsx", "<td>{String(x)}</td>")).toEqual(["<td>{String(x)}</td>"]);
    expect(shownLines("./Stats.tsx", '<tr key={row.day} data-day={row.day} data-final={String(row.final)}>')).toEqual([]);
    expect(shownLines("./Awake.tsx", '<li key={`${wake.kind}-${String(wake.at)}`}>')).toEqual([]);
    expect(shownLines("./News.tsx", "data-taken-down={String(post.takenDownAt !== null)}")).toEqual([]);
    expect(shownLines("./Stats.tsx", "const clock = (at: number): string => new Date(at).toISOString().slice(11, 16);")).toEqual([]);
    expect(shownLines("./Stats.tsx", "`${String(n)} at 14:05`")).toEqual(["`${String(n)} at 14:05`"]);
  });

  it("every exception excuses its line and names its reason", () => {
    for (const { file, snippet, reason } of EXCEPTIONS) {
      expect(reason.length).toBeGreaterThan(0);
      const hit = scanned().filter(([path, source]) =>
        source.split("\n").some((line) => path.endsWith(`/${file}`) && line.includes(snippet) && SHOWN_CALL().test(line)),
      );
      expect(hit.map(([path]) => path), `${file}'s exception matches a line`).not.toEqual([]);
    }
    expect(
      shownLines("./Chart.tsx", "const points = rows.map((row, index) => `${String(centerX(index))}`).join(' ');"),
    ).toEqual([]);
    expect(shownLines("./Pipeline.tsx", "<a>{`#${String(alert.number)} ${alert.title}`}</a>")).toEqual([]);
  });

  it("no scanned source builds shown text with String(", () => {
    const offenders = scanned()
      .flatMap(([path, source]) => shownLines(path, source).map((line) => `${path}: ${line.trim()}`));
    expect(offenders).toEqual([]);
  });
});
