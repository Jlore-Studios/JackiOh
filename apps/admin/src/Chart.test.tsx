// The chart: a row set as bars and a line, the values under the pointer, and the same rows as a table.

import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";

import { Chart, type Series } from "./Chart.tsx";
import { testids } from "./testids.ts";

const LABELS = ["Mon", "Tue", "Wed"];
const SERIES: Series[] = [
  { name: "Games", kind: "bar", values: [4, 0, 10] },
  { name: "Players", kind: "line", values: [2, 1.234, 5] },
];

function draw() {
  const user = userEvent.setup();
  const view = render(<Chart title="Games a day" labelHeading="Day" labels={LABELS} series={SERIES} />);
  return { user, ...view };
}

describe("Chart", () => {
  it("draws a bar per row and one line through every row, scaled to the largest value", () => {
    draw();
    const bars = screen.getAllByTestId(testids.chartBar);
    expect(bars).toHaveLength(LABELS.length);
    const heights = bars.map((bar) => Number(bar.getAttribute("height")));
    expect(heights[1]).toBe(0);
    expect(heights[0]).toBeCloseTo((heights[2] ?? 0) * 0.4);
    expect(Number(bars[2]?.getAttribute("y"))).toBe(0);
    const points = screen.getByTestId(testids.chartLine).getAttribute("points")?.split(" ") ?? [];
    expect(points).toHaveLength(LABELS.length);
    expect(screen.getByRole("img", { name: "Games a day" })).toBeInTheDocument();
  });

  it("shows the values of the column under the pointer", () => {
    const { container } = draw();
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Point at the chart");
    const columns = container.querySelectorAll("rect.hit");
    expect(columns).toHaveLength(LABELS.length);
    const second = columns[1];
    if (second === undefined) throw new Error("no second column");
    fireEvent.pointerMove(second);
    expect(screen.getByTestId(testids.chartValue)).toHaveTextContent("Tue: Games 0, Players 1.23");
    expect(second).toHaveClass("at");
  });

  it("Table shows the same rows as a table, and Table again the chart", async () => {
    const { user } = draw();
    await user.click(screen.getByTestId(testids.chartTableToggle));
    const table = screen.getByTestId(testids.chartTable);
    expect(screen.queryByRole("img")).toBeNull();
    const rows = within(table)
      .getAllByRole("row")
      .map((row) => [...row.querySelectorAll("th, td")].map((cell) => cell.textContent));
    expect(rows).toEqual([
      ["Day", "Games", "Players"],
      ["Mon", "4", "2"],
      ["Tue", "0", "1.23"],
      ["Wed", "10", "5"],
    ]);
    await user.click(screen.getByTestId(testids.chartTableToggle));
    expect(screen.queryByTestId(testids.chartTable)).toBeNull();
    expect(screen.getAllByTestId(testids.chartBar)).toHaveLength(LABELS.length);
  });

  it("draws an empty row set without a fault", () => {
    render(<Chart title="Nothing yet" labelHeading="Day" labels={[]} series={[{ name: "Games", kind: "bar", values: [] }]} />);
    expect(screen.queryAllByTestId(testids.chartBar)).toHaveLength(0);
  });
});
