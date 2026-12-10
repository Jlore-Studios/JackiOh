// One small chart in plain SVG (no package): a bar series and a line series over
// the same rows, the value under the pointer, and a table of the same rows.
// The two series keep their own scales with labeled axes, so a shared silent
// rescale never misreads one as the other (CLAUDE.md rule 7: verbatim numbers).

import { useState, type ReactElement } from "react";

import { testids } from "./testids.ts";

export type ChartRow = { label: string; bar: number; line: number };

const WIDTH = 360;
const HEIGHT = 160;
const BAR_WIDTH = 24;

function maxOf(values: number[]): number {
  return values.reduce((max, value) => (value > max ? value : max), 0);
}

export function Chart({ rows }: { rows: ChartRow[] }): ReactElement {
  const [hovered, setHovered] = useState<number | null>(null);
  const barMax = Math.max(1, maxOf(rows.map((row) => row.bar)));
  const lineMax = Math.max(1, maxOf(rows.map((row) => row.line)));
  const step = rows.length <= 1 ? WIDTH : WIDTH / rows.length;
  const barY = (value: number): number => HEIGHT - (value / barMax) * HEIGHT;
  const lineY = (value: number): number => HEIGHT - (value / lineMax) * HEIGHT;
  const centerX = (index: number): number => step * index + step / 2;
  const points = rows.map((row, index) => `${String(centerX(index))},${String(lineY(row.line))}`).join(" ");
  const hoveredRow = hovered === null ? null : (rows[hovered] ?? null);

  return (
    <figure data-testid={testids.chart}>
      <svg
        width={WIDTH}
        height={HEIGHT + 20}
        role="img"
        aria-label="Bar and line chart"
        onPointerMove={(event) => {
          // Nearest row to the pointer. Bars and points set their own row directly, so events bubbling
          // from them are left alone; this covers the gaps, the line and the labels.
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
          {`bar max ${String(barMax)}`}
        </text>
        <text x={WIDTH} y={10} textAnchor="end">
          {`line max ${String(lineMax)}`}
        </text>
        {rows.map((row, index) => (
          <rect
            key={row.label}
            x={centerX(index) - BAR_WIDTH / 2}
            y={barY(row.bar)}
            width={BAR_WIDTH}
            height={HEIGHT - barY(row.bar)}
            onPointerMove={() => {
              setHovered(index);
            }}
          />
        ))}
        {rows.length > 0 ? <polyline points={points} fill="none" strokeWidth={2} /> : null}
        {rows.map((row, index) => (
          <circle
            key={row.label}
            cx={centerX(index)}
            cy={lineY(row.line)}
            r={4}
            onPointerMove={() => {
              setHovered(index);
            }}
          />
        ))}
      </svg>
      <output data-testid={testids.chartValue}>
        {hoveredRow === null ? "Hover a row" : `${hoveredRow.label}: bar ${String(hoveredRow.bar)}, line ${String(hoveredRow.line)}`}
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
              <td>{String(row.bar)}</td>
              <td>{String(row.line)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
