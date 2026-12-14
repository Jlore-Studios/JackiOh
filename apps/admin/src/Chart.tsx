// One small chart in plain SVG (no package): bars and a line over the same
// rows, each on its own scale (CLAUDE.md rule 7: verbatim numbers).

import { useState, type ReactElement } from "react";

import { count, NONE } from "./count.ts";
import { testids } from "./testids.ts";

/** A figure a row lacks is `null`: the chart leaves a gap there, never a zero. */
export type ChartRow = { label: string; bar: number | null; line: number | null };

const WIDTH = 360;
const HEIGHT = 160;
const BAR_WIDTH = 24;
// A bar takes at most this share of its day's slot, so crowded charts keep a gap between bars.
const BAR_SHARE = 0.8;

function maxOf(values: (number | null)[]): number {
  return values.reduce<number>((max, value) => (value !== null && value > max ? value : max), 0);
}

const shown = (value: number | null): string => (value === null ? NONE : count(value));

export function Chart({ rows }: { rows: ChartRow[] }): ReactElement {
  const [hovered, setHovered] = useState<number | null>(null);
  const barMax = Math.max(1, maxOf(rows.map((row) => row.bar)));
  const lineMax = Math.max(1, maxOf(rows.map((row) => row.line)));
  const step = rows.length <= 1 ? WIDTH : WIDTH / rows.length;
  const barWidth = Math.min(BAR_WIDTH, step * BAR_SHARE);
  const barY = (value: number): number => HEIGHT - (value / barMax) * HEIGHT;
  const lineY = (value: number): number => HEIGHT - (value / lineMax) * HEIGHT;
  const centerX = (index: number): number => step * index + step / 2;
  // One polyline per run of present points, so no segment crosses a day that lacks a figure.
  const runs: string[][] = [];
  let open = false;
  for (const [index, row] of rows.entries()) {
    if (row.line === null) {
      open = false;
      continue;
    }
    const point = `${String(centerX(index))},${String(lineY(row.line))}`;
    const current = runs[runs.length - 1];
    if (open && current !== undefined) current.push(point);
    else runs.push([point]);
    open = true;
  }
  const hoveredRow = hovered === null ? null : (rows[hovered] ?? null);

  return (
    <figure data-testid={testids.chart}>
      <svg
        width={WIDTH}
        height={HEIGHT + 20}
        role="img"
        aria-label="Bar and line chart"
        onPointerMove={(event) => {
          const tag = (event.target as Element | null)?.tagName?.toLowerCase();
          if (tag === "rect" || tag === "circle") return;
          const target = event.currentTarget as unknown as { getBoundingClientRect?: () => { left: number } };
          const left = target.getBoundingClientRect?.().left ?? 0;
          const x = event.clientX - left;
          const index = Math.floor(x / step);
          if (index >= 0 && index < rows.length) setHovered(index);
        }}
        onPointerLeave={() => {
          setHovered(null);
        }}
      >
        <text x={0} y={10}>
          {`bar max ${count(barMax)}`}
        </text>
        <text x={WIDTH} y={10} textAnchor="end">
          {`line max ${count(lineMax)}`}
        </text>
        {rows.map((row, index) =>
          row.bar === null ? null : (
            <rect
              key={row.label}
              x={centerX(index) - barWidth / 2}
              y={barY(row.bar)}
              width={barWidth}
              height={HEIGHT - barY(row.bar)}
              onPointerMove={() => {
                setHovered(index);
              }}
            />
          ),
        )}
        {runs.map((run) => (
          <polyline key={run[0]} points={run.join(" ")} fill="none" strokeWidth={2} />
        ))}
        {rows.map((row, index) =>
          row.line === null ? null : (
            <circle
              key={row.label}
              cx={centerX(index)}
              cy={lineY(row.line)}
              r={4}
              onPointerMove={() => {
                setHovered(index);
              }}
            />
          ),
        )}
      </svg>
      <output data-testid={testids.chartValue}>
        {hoveredRow === null ? "Hover a row" : `${hoveredRow.label}: bar ${shown(hoveredRow.bar)}, line ${shown(hoveredRow.line)}`}
      </output>
      <table>
        <thead>
          <tr>
            <th scope="col">Row</th>
            <th scope="col">Bar</th>
            <th scope="col">Line</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => (
            <tr key={row.label}>
              <td>{row.label}</td>
              <td>{shown(row.bar)}</td>
              <td>{shown(row.line)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
