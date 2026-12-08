// The dashboard's one chart, plain SVG and no chart package: bar series and line series over one row of
// labels, the values of the column under the pointer below it, and Table, the same rows as a table. It
// draws what it is given and works nothing out but its own scale.

import { useId, useState, type ReactElement } from "react";

import { shown } from "./section.ts";
import { testids } from "./testids.ts";

export type Series = { name: string; kind: "bar" | "line"; values: readonly number[] };

export type ChartProps = {
  title: string;
  /** The table's first column heading, what a label is ("Day"). */
  labelHeading: string;
  labels: readonly string[];
  series: readonly Series[];
};

/** The drawing's own units (its viewBox); the stylesheet sizes it to its box. */
const WIDTH = 600;
const HEIGHT = 160;
/** How much of a column its bars fill, the rest a gap between columns. */
const BAR_SHARE = 0.7;

export function Chart({ title, labelHeading, labels, series }: ChartProps): ReactElement {
  const ids = useId();
  const [table, setTable] = useState(false);
  const [at, setAt] = useState<number | null>(null);

  const values = series.flatMap((one) => one.values);
  const top = Math.max(0, ...values);
  const bottom = Math.min(0, ...values);
  const span = top - bottom || 1;
  const y = (value: number): number => ((top - value) / span) * HEIGHT;
  const column = WIDTH / Math.max(1, labels.length);
  const bars = series.filter((one) => one.kind === "bar");
  const lines = series.filter((one) => one.kind === "line");
  const barWidth = (column * BAR_SHARE) / Math.max(1, bars.length);
  const value = (one: Series, index: number): string => {
    const number = one.values[index];
    return number === undefined ? "" : shown(number);
  };
  const pointed = at === null ? null : labels[at];

  return (
    <figure className="chart" data-testid={testids.chart} aria-labelledby={`${ids}-title`}>
      <figcaption className="row">
        <span id={`${ids}-title`}>{title}</span>
        <button
          type="button"
          data-testid={testids.chartTableToggle}
          aria-pressed={table}
          onClick={() => {
            setTable((shownAsTable) => !shownAsTable);
          }}
        >
          Table
        </button>
      </figcaption>
      {table ? (
        <div className="scroll">
          <table data-testid={testids.chartTable}>
            <thead>
              <tr>
                <th scope="col">{labelHeading}</th>
                {series.map((one) => (
                  <th scope="col" key={one.name}>
                    {one.name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {labels.map((label, index) => (
                <tr key={`${String(index)}-${label}`}>
                  <th scope="row">{label}</th>
                  {series.map((one) => (
                    <td key={one.name}>{value(one, index)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <>
          <svg
            viewBox={`0 0 ${String(WIDTH)} ${String(HEIGHT)}`}
            preserveAspectRatio="none"
            role="img"
            aria-label={title}
            onPointerLeave={() => {
              setAt(null);
            }}
          >
            {bars.map((one, nth) =>
              one.values.map((number, index) => (
                <rect
                  key={`${one.name}-${String(index)}`}
                  className={`bar s${String(nth)}`}
                  data-testid={testids.chartBar}
                  x={index * column + (column * (1 - BAR_SHARE)) / 2 + nth * barWidth}
                  y={Math.min(y(number), y(0))}
                  width={barWidth}
                  height={Math.abs(y(number) - y(0))}
                />
              )),
            )}
            {lines.map((one, nth) => (
              <polyline
                key={one.name}
                className={`line s${String(nth)}`}
                data-testid={testids.chartLine}
                vectorEffect="non-scaling-stroke"
                points={one.values.map((number, index) => `${String(index * column + column / 2)},${String(y(number))}`).join(" ")}
              />
            ))}
            {labels.map((label, index) => (
              <rect
                key={`${String(index)}-${label}`}
                className={at === index ? "hit at" : "hit"}
                x={index * column}
                y={0}
                width={column}
                height={HEIGHT}
                onPointerMove={() => {
                  setAt(index);
                }}
              />
            ))}
          </svg>
          <p className="note" data-testid={testids.chartValue} aria-live="polite">
            {at === null || pointed === undefined
              ? "Point at the chart for its values, or open Table."
              : `${pointed}: ${series.map((one) => `${one.name} ${value(one, at)}`).join(", ")}`}
          </p>
        </>
      )}
    </figure>
  );
}
