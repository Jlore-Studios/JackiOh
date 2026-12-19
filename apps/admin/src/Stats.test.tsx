// Statistics (R6026000): the server's rows shown as sent, the ranges asked for, a rebuild sent as typed, and
// each day's peaks (R6081000).

import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { Dashboard } from "./Dashboard.tsx";
import { DAILY, dashboardRoutes, ME } from "./test/canned.ts";
import { fakeFetch, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import { ADMIN_DAILY_RANGES_DAYS } from "./wire.ts";

const GROUPS = ["games", "peaks", "players", "times", "practice", "runs", "economy"];

function open(routes: Record<string, Route> = {}) {
  window.location.hash = "#/stats";
  const fake = fakeFetch({ ...dashboardRoutes(), ...routes });
  const user = userEvent.setup();
  render(<Dashboard api={adminApi(() => Promise.resolve("dev-token"))} me={ME} onSignOut={vi.fn()} onSessionEnded={vi.fn()} />);
  return { fake, user };
}

const cells = (group: string, day: string): string[] => {
  const row = within(screen.getByTestId(testids.statsGroup(group)))
    .getAllByTestId(testids.statsRow)
    .find((each) => each.dataset["day"] === day);
  return Array.from(row?.querySelectorAll("td") ?? [], (cell) => cell.textContent ?? "");
};

const headings = (group: string): string[] =>
  Array.from(screen.getByTestId(testids.statsGroup(group)).querySelectorAll(".scroll thead th"), (cell) => cell.textContent ?? "");

describe("Statistics", () => {
  it("R6026000 shows a chart and a table per group, each figure as the server sent it", async () => {
    open();
    await screen.findAllByTestId(testids.statsRow);
    for (const group of GROUPS) {
      const section = screen.getByTestId(testids.statsGroup(group));
      expect(within(section).getByTestId(testids.chart)).toBeInTheDocument();
      expect(within(section).getAllByTestId(testids.statsRow).map((row) => row.dataset["day"])).toEqual([
        "2026-10-31",
        "2026-11-01",
      ]);
    }
    expect(headings("games").slice(0, 3)).toEqual(["Day", "Games", "Ranked"]);
    expect(cells("games", "2026-10-31").slice(0, 3)).toEqual(["2026-10-31", "12", "5"]);
    expect(cells("games", "2026-11-01")[0]).toBe("2026-11-01 (open)");
    expect(headings("players")).toEqual(["Day", "Active", "New", "Joined 1 day before: played", "Joined 7 days before: played"]);
    expect(cells("players", "2026-10-31")).toEqual(["2026-10-31", "9", "3", "2 of 4", "1 of 5"]);
    expect(headings("times")).toContain("Queue wait p90 (s)");
    expect(cells("times", "2026-10-31")).toContain("40");
    expect(headings("practice")).toEqual(["Day", "Claims", "expired", "paid"]);
    expect(cells("practice", "2026-10-31")).toEqual(["2026-10-31", "6", "1", "5"]);
    expect(cells("runs", "2026-10-31")).toEqual(["2026-10-31", "2", "0", "4", "1"]);
    // A group the open day's row was built without shows nothing worked out.
    expect(cells("runs", "2026-11-01")).toEqual(["2026-11-01 (open)", "—", "—", "—", "—"]);
    expect(cells("economy", "2026-10-31")).toEqual(["2026-10-31", "1,200", "300", "3", "2", "1,000", "200"]);
  });

  it("R6026000 draws a gap, not a zero, for a day lacking a figure", async () => {
    open();
    await screen.findAllByTestId(testids.statsRow);
    // 2026-10-31 has a real zero in the line column (assault won); the open day lacks the whole group.
    expect(cells("runs", "2026-10-31")[2]).toBe("0");
    expect(cells("runs", "2026-11-01")).toEqual(["2026-11-01 (open)", "—", "—", "—", "—"]);
    const chart = within(screen.getByTestId(testids.statsGroup("runs"))).getByTestId(testids.chart);
    expect(chart.querySelectorAll("rect")).toHaveLength(1);
    expect(chart.querySelectorAll("circle")).toHaveLength(1);
    const rows = within(chart).getAllByRole("row");
    expect(Array.from(rows[1]?.querySelectorAll("td") ?? [], (cell) => cell.textContent)).toEqual(["2026-10-31", "2", "0"]);
    expect(Array.from(rows[2]?.querySelectorAll("td") ?? [], (cell) => cell.textContent)).toEqual(["2026-11-01", "—", "—"]);
  });

  it("R6026000 groups large figures and writes 1 day", async () => {
    const base = DAILY.rows[0];
    if (base === undefined) throw new Error("a first day");
    const big = {
      ...base,
      figures: {
        ...base.figures,
        players: {
          active: 9,
          new: 3,
          cohorts: [
            { days: 1, created: 5678, played: 1234 },
            { days: 7, created: 5, played: 1 },
          ],
        },
        economy: { ...base.figures.economy, jloreGranted: 12345 },
      },
    };
    open({ "GET /api/admin/stats/daily?days=7": { body: { rows: [big] } } });
    await screen.findAllByTestId(testids.statsRow);
    expect(headings("players")).toEqual(["Day", "Active", "New", "Joined 1 day before: played", "Joined 7 days before: played"]);
    expect(cells("players", "2026-10-31")).toEqual(["2026-10-31", "9", "3", "1,234 of 5,678", "1 of 5"]);
    expect(cells("economy", "2026-10-31")).toContain("12,345");
  });

  it("R6081000 shows each day's peaks with the UTC time each was reached, and the open day's so far", async () => {
    open();
    await screen.findAllByTestId(testids.statsRow);
    expect(headings("peaks")).toEqual([
      "Day",
      "Sampled minutes",
      "Online",
      "Live games",
      "Sockets",
      "bo1 queue",
      "bo1 longest wait (s)",
    ]);
    // A day built before peaks were kept shows nothing worked out.
    expect(cells("peaks", "2026-10-31")).toEqual(["2026-10-31", "—", "—", "—", "—", "—", "—"]);
    expect(cells("peaks", "2026-11-01")).toEqual([
      "2026-11-01 (open)",
      "540",
      "7 at 14:05",
      "3 at 13:00",
      "12 at 14:05",
      "2 at 13:30",
      "45 at 13:30",
    ]);
    expect(screen.getByTestId(testids.statsToday)).toHaveTextContent(
      "2026-11-01 so far: 7 at 14:05 online, 3 at 13:00 live games, 12 at 14:05 sockets, over 540 sampled minutes.",
    );
  });

  it("R6081000 shows a day the server slept through as asleep, not as nobody", async () => {
    const asleep = { day: "2026-11-02", builtAt: 0, final: false, figures: { peaks: { sampledMinutes: 0 } } };
    open({ "GET /api/admin/stats/daily?days=7": { body: { rows: [asleep] } } });
    await screen.findAllByTestId(testids.statsRow);
    expect(cells("peaks", "2026-11-02")).toEqual(["2026-11-02 (open)", "Asleep", "—", "—", "—"]);
    expect(screen.getByTestId(testids.statsToday)).toHaveTextContent("2026-11-02 so far: asleep, no minute sampled.");
  });

  it("R6026000 asks for each range's days", async () => {
    const empty = { body: { rows: [] } };
    const routes = Object.fromEntries(
      ADMIN_DAILY_RANGES_DAYS.map((days) => [`GET /api/admin/stats/daily?days=${String(days)}`, empty]),
    );
    const { fake, user } = open(routes);
    await screen.findByTestId(testids.statsEmpty);
    for (const days of ADMIN_DAILY_RANGES_DAYS) {
      await user.click(screen.getByTestId(testids.statsRange(days)));
      await waitFor(() => {
        expect(fake.sent("GET", `/api/admin/stats/daily?days=${String(days)}`)).toHaveLength(1);
      });
      expect(screen.getByTestId(testids.statsRange(days))).toHaveAttribute("aria-pressed", "true");
    }
  });

  it("R6026000 shows the loading mark, not the old range's rows, while the new range is out", async () => {
    const first = DAILY.rows[0];
    if (first === undefined) throw new Error("a first day");
    const days30 = { rows: [{ ...first, day: "2026-09-15" }] };
    let answer: (reply: { body: unknown }) => void = () => undefined;
    const held = new Promise<{ body: unknown }>((resolve) => {
      answer = resolve;
    });
    const { user } = open({ "GET /api/admin/stats/daily?days=30": () => held });
    await screen.findAllByTestId(testids.statsRow);
    await user.click(screen.getByTestId(testids.statsRange(30)));
    expect(screen.getByTestId(testids.statsRange(30))).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryAllByTestId(testids.statsRow)).toHaveLength(0);
    expect(screen.getByText("…")).toBeInTheDocument();
    answer({ body: days30 });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.statsRow).map((row) => row.dataset["day"])).toContain("2026-09-15");
    });
    expect(screen.getAllByTestId(testids.statsRow).map((row) => row.dataset["day"])).not.toContain("2026-10-31");
    expect(screen.queryByText("…")).toBeNull();
  });

  it("R6026000 shows only the error when the selected range's read fails, and a range again only on its answer", async () => {
    const message = "The server could not build 30 days.";
    let answer: (reply: { body: unknown }) => void = () => undefined;
    const held = new Promise<{ body: unknown }>((resolve) => {
      answer = resolve;
    });
    let reads = 0;
    const { user } = open({
      "GET /api/admin/stats/daily?days=30": { status: 500, body: { error: { code: "internal", message } } },
      // The first read of 7 days is the canned one; the second is held.
      "GET /api/admin/stats/daily?days=7": () => {
        reads += 1;
        return reads === 1 ? { body: DAILY } : held;
      },
    });
    await screen.findAllByTestId(testids.statsRow);
    await user.click(screen.getByTestId(testids.statsRange(30)));
    expect(await screen.findByTestId(testids.loadError)).toHaveTextContent(message);
    expect(screen.queryAllByTestId(testids.statsRow)).toHaveLength(0);
    expect(screen.queryByText("…")).toBeNull();
    await user.click(screen.getByTestId(testids.statsRange(7)));
    await waitFor(() => {
      expect(reads).toBe(2);
    });
    expect(screen.queryAllByTestId(testids.statsRow)).toHaveLength(0);
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
    expect(screen.getByText("…")).toBeInTheDocument();
    answer({ body: DAILY });
    expect(await screen.findAllByTestId(testids.statsRow)).not.toHaveLength(0);
  });

  it("R6026000 sends a rebuild as typed and reads again", async () => {
    const row = DAILY.rows[0];
    const { fake, user } = open({ "POST /api/admin/stats/daily/rebuild": { body: { row } } });
    await screen.findAllByTestId(testids.statsRow);
    await user.type(screen.getByTestId(testids.statsDay), "2026-10-31");
    await user.click(screen.getByTestId(testids.statsRebuild));
    await waitFor(() => {
      expect(screen.getByTestId(testids.status)).toHaveTextContent("Rebuilt 2026-10-31.");
    });
    expect(fake.sent("POST", "/api/admin/stats/daily/rebuild").map((call) => call.body)).toEqual([{ day: "2026-10-31" }]);
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/stats/daily?days=7")).toHaveLength(2);
    });
  });

  it("R6026000 Rebuild sends nothing while the day is empty or only spaces", async () => {
    const row = DAILY.rows[0];
    const { fake, user } = open({ "POST /api/admin/stats/daily/rebuild": { body: { row } } });
    await screen.findAllByTestId(testids.statsRow);
    const rebuild = screen.getByTestId(testids.statsRebuild);
    const day = screen.getByTestId(testids.statsDay);
    const sent = () => fake.sent("POST", "/api/admin/stats/daily/rebuild");
    // Empty from the start: disabled, and a forced click or submit sends nothing.
    expect(rebuild).toBeDisabled();
    fireEvent.click(rebuild);
    fireEvent.submit(rebuild.closest("form") as HTMLFormElement);
    await act(async () => {});
    expect(sent()).toHaveLength(0);
    // Only spaces: still disabled. Typed: enabled. Cleared: disabled again.
    fireEvent.change(day, { target: { value: "   " } });
    expect(rebuild).toBeDisabled();
    fireEvent.submit(rebuild.closest("form") as HTMLFormElement);
    await user.type(day, "2026-10-31");
    expect(rebuild).not.toBeDisabled();
    await user.clear(day);
    expect(rebuild).toBeDisabled();
    fireEvent.submit(rebuild.closest("form") as HTMLFormElement);
    await act(async () => {});
    expect(sent()).toHaveLength(0);
  });

  it("R6026000 sends a rebuild's day trimmed", async () => {
    const row = DAILY.rows[0];
    const { fake } = open({ "POST /api/admin/stats/daily/rebuild": { body: { row } } });
    await screen.findAllByTestId(testids.statsRow);
    fireEvent.change(screen.getByTestId(testids.statsDay), { target: { value: "  2026-10-31  " } });
    fireEvent.click(screen.getByTestId(testids.statsRebuild));
    await waitFor(() => {
      expect(screen.getByTestId(testids.status)).toHaveTextContent("Rebuilt 2026-10-31.");
    });
    expect(fake.sent("POST", "/api/admin/stats/daily/rebuild").map((call) => call.body)).toEqual([{ day: "2026-10-31" }]);
  });

  it("R6026000 shows a refusal word for word", async () => {
    const message = '"day" must be a day from 2026-08-04 to 2026-11-01, written YYYY-MM-DD';
    const { user } = open({
      "POST /api/admin/stats/daily/rebuild": { status: 400, body: { error: { code: "bad_request", message } } },
    });
    await screen.findAllByTestId(testids.statsRow);
    await user.type(screen.getByTestId(testids.statsDay), "yesterday");
    await user.click(screen.getByTestId(testids.statsRebuild));
    await waitFor(() => {
      expect(screen.getByTestId(testids.status)).toHaveTextContent(message);
    });
  });
});
