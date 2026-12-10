// The plain-SVG chart: bars and a line over the same rows, the value under the
// pointer, and a table of the same rows.

import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Chart } from "./Chart.tsx";
import { testids } from "./testids.ts";

const ROWS = [
  { label: "Mon", bar: 4, line: 10 },
  { label: "Tue", bar: 7, line: 3 },
  { label: "Wed", bar: 2, line: 8 },
];

describe("Chart", () => {
  it("renders a bar set and a line set over the same rows", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    expect(within(figure).getByRole("img")).toBeInTheDocument();
    // One bar per row, one point per row, one shared line.
    expect(figure.querySelectorAll("rect")).toHaveLength(ROWS.length);
    expect(figure.querySelectorAll("circle")).toHaveLength(ROWS.length);
    expect(figure.querySelectorAll("polyline")).toHaveLength(1);
  });

  it("shows the value under the pointer", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Hover a row");
    fireEvent.pointerMove(figure.querySelectorAll("rect")[1] as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Tue: bar 7, line 3");
  });

  it("follows the pointer along the line itself", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    fireEvent.pointerMove(figure.querySelectorAll("rect")[0] as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Mon: bar 4, line 10");
    // The line's own events bubble to the figure: moving along it must not freeze the readout.
    fireEvent.pointerMove(figure.querySelector("polyline") as SVGPolylineElement, { clientX: 250 });
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Wed: bar 2, line 8");
  });

  it("shows the same rows as a table", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    const rows = within(figure).getAllByRole("row");
    // Header plus one row per input row.
    expect(rows).toHaveLength(ROWS.length + 1);
    for (const row of ROWS) {
      expect(figure).toHaveTextContent(row.label);
      expect(figure).toHaveTextContent(String(row.bar));
      expect(figure).toHaveTextContent(String(row.line));
    }
  });
});
