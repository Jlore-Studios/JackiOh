// The plain-SVG chart.

import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Chart } from "./Chart.tsx";
import { testids } from "./testids.ts";

const ROWS = [
  { label: "Mon", bar: 4, line: 10 },
  { label: "Tue", bar: 7, line: 3 },
  { label: "Wed", bar: 2, line: 8 },
];

// These mirror WIDTH and BAR_WIDTH in Chart.tsx, which keeps them private.
const WIDTH = 360;
const BAR_WIDTH = 24;

function manyRows(count: number): { label: string; bar: number | null; line: number | null }[] {
  return Array.from({ length: count }, (_, index) => ({ label: `Day ${String(index + 1)}`, bar: index + 1, line: (index + 1) * 2 }));
}

describe("Chart", () => {
  it("renders a bar set and a line set over the same rows", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    expect(within(figure).getByRole("img")).toBeInTheDocument();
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
    fireEvent.pointerMove(figure.querySelector("polyline") as SVGPolylineElement, { clientX: 250 });
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Wed: bar 2, line 8");
  });

  it("keeps a 24 px bar at 3 rows", () => {
    render(<Chart rows={ROWS} />);
    for (const rect of screen.getByTestId(testids.chart).querySelectorAll("rect")) {
      expect(Number(rect.getAttribute("width"))).toBe(BAR_WIDTH);
    }
  });

  it("fits every bar inside its own day at 90 rows", () => {
    render(<Chart rows={manyRows(90)} />);
    const rects = [...screen.getByTestId(testids.chart).querySelectorAll("rect")];
    expect(rects).toHaveLength(90);
    const boxes = rects.map((rect) => ({ x: Number(rect.getAttribute("x")), width: Number(rect.getAttribute("width")) }));
    for (const [index, box] of boxes.entries()) {
      expect(box.width).toBeGreaterThan(0);
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(WIDTH);
      const next = boxes[index + 1];
      if (next !== undefined) expect(box.x + box.width).toBeLessThan(next.x);
    }
  });

  it("reads the day under the pointer at 30 rows", () => {
    render(<Chart rows={manyRows(30)} />);
    const rects = screen.getByTestId(testids.chart).querySelectorAll("rect");
    fireEvent.pointerMove(rects[9] as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Day 10: bar 10, line 20");
    fireEvent.pointerMove(rects[10] as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Day 11: bar 11, line 22");
  });

  it("groups large maxima, readouts and table cells", () => {
    render(<Chart rows={[{ label: "Big", bar: 12345, line: 678901 }]} />);
    const figure = screen.getByTestId(testids.chart);
    expect(figure).toHaveTextContent("bar max 12,345");
    expect(figure).toHaveTextContent("line max 678,901");
    fireEvent.pointerMove(figure.querySelectorAll("rect")[0] as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Big: bar 12,345, line 678,901");
    const rows = within(figure).getAllByRole("row");
    expect(rows[1]).toHaveTextContent("12,345");
    expect(rows[1]).toHaveTextContent("678,901");
  });

  it("shows the same rows as a table", () => {
    render(<Chart rows={ROWS} />);
    const figure = screen.getByTestId(testids.chart);
    const rows = within(figure).getAllByRole("row");
    expect(rows).toHaveLength(ROWS.length + 1);
    for (const row of ROWS) {
      expect(figure).toHaveTextContent(row.label);
      expect(figure).toHaveTextContent(String(row.bar));
      expect(figure).toHaveTextContent(String(row.line));
    }
  });

  it("leaves no bar and no point for a missing figure, and breaks the line there", () => {
    const rows = [
      { label: "Mon", bar: 4, line: 10 },
      { label: "Tue", bar: null, line: null },
      { label: "Wed", bar: 2, line: 8 },
      { label: "Thu", bar: 3, line: 6 },
    ];
    render(<Chart rows={rows} />);
    const figure = screen.getByTestId(testids.chart);
    expect(figure.querySelectorAll("rect")).toHaveLength(3);
    expect(figure.querySelectorAll("circle")).toHaveLength(3);
    expect(figure.querySelectorAll("polyline")).toHaveLength(2);
    fireEvent.pointerMove(figure.querySelector("svg") as SVGSVGElement, { clientX: 135 });
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Tue: bar —, line —");
    const cells = within(figure).getAllByRole("row")[2]?.querySelectorAll("td");
    expect(Array.from(cells ?? [], (cell) => cell.textContent)).toEqual(["Tue", "—", "—"]);
  });

  it("reads a missing bar beside a present line point", () => {
    render(<Chart rows={[{ label: "Day", bar: null, line: 3 }]} />);
    const figure = screen.getByTestId(testids.chart);
    expect(figure.querySelectorAll("rect")).toHaveLength(0);
    expect(figure.querySelectorAll("circle")).toHaveLength(1);
    fireEvent.pointerMove(figure.querySelector("circle") as SVGCircleElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Day: bar —, line 3");
  });

  it("still plots a real zero", () => {
    render(<Chart rows={[{ label: "Zero", bar: 0, line: 0 }]} />);
    const figure = screen.getByTestId(testids.chart);
    expect(figure.querySelectorAll("rect")).toHaveLength(1);
    expect(figure.querySelectorAll("circle")).toHaveLength(1);
    fireEvent.pointerMove(figure.querySelector("rect") as SVGRectElement);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Zero: bar 0, line 0");
  });

  it("ignores a missing value in the scale", () => {
    render(
      <Chart
        rows={[
          { label: "A", bar: 5, line: 9 },
          { label: "B", bar: null, line: null },
        ]}
      />,
    );
    const figure = screen.getByTestId(testids.chart);
    expect(figure).toHaveTextContent("bar max 5");
    expect(figure).toHaveTextContent("line max 9");
  });
});
