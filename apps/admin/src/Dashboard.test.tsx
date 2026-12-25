// Sections show what the server sent; buttons send as typed.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { UNREACHABLE_MESSAGE, adminApi } from "./api.ts";
import { Dashboard } from "./Dashboard.tsx";
import { NO_REWARD_NOTE } from "./News.tsx";
import { json, when } from "./section.ts";
import { tabs } from "./tabs.ts";
import { ASLEEP, AT, AUDIT, AWAKE, CONSTRUCTED, dashboardRoutes, ME, NEWS, PIPELINE, QUESTS, TRAFFIC, TRAFFIC_UNCONFIGURED, TRAFFIC_ZONE_TAG_UNCONFIRMED } from "./test/canned.ts";
import { fakeFetch, type Reply, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import { BARS, CLEAR_PARTS } from "./types.ts";
import { SHIPPED_SETS } from "./wire.ts";

function open(routes: Record<string, Route> = {}) {
  window.location.hash = "";
  const fake = fakeFetch({ ...dashboardRoutes(), ...routes });
  const onSignOut = vi.fn();
  const onSessionEnded = vi.fn();
  const user = userEvent.setup();
  render(<Dashboard api={adminApi(() => Promise.resolve("dev-token"))} me={ME} onSignOut={onSignOut} onSessionEnded={onSessionEnded} />);
  return { fake, onSignOut, onSessionEnded, user };
}

const status = (): HTMLElement => screen.getByTestId(testids.status);

const refusal = (message: string): Route => ({ status: 400, body: { error: { code: "invalid_request", message } } });

const utc = (value: string): number => Date.parse(`${value}Z`);

async function openTab(user: ReturnType<typeof userEvent.setup>, id: string): Promise<void> {
  await user.click(screen.getByTestId(testids.tab(id)));
}

async function loadedOverview(): Promise<void> {
  await screen.findByTestId(testids.awakeState);
}

async function loadedAccount(): Promise<void> {
  await screen.findByTestId(testids.ratingValue("constructed"));
  await screen.findAllByTestId(testids.questRow);
}

async function loadedLeaderboard(): Promise<void> {
  await screen.findAllByTestId(testids.leaderboardRow);
}

async function loadedNews(): Promise<void> {
  await screen.findAllByTestId(testids.newsRow);
}

async function loadedAudit(): Promise<void> {
  await screen.findAllByTestId(testids.auditRow);
}

async function loadedTraffic(): Promise<void> {
  await screen.findByTestId(testids.trafficHost("jackioh.com"));
}

describe("Tabs", () => {
  it("opens on Overview, with a tile per tab", async () => {
    open();
    await loadedOverview();
    expect(screen.getByTestId(testids.tab("overview"))).toHaveAttribute("aria-selected", "true");
    for (const tab of tabs) {
      expect(screen.getByTestId(testids.tab(tab.id))).toHaveTextContent(tab.title);
    }
    for (const id of ["account", "leaderboard", "players", "news", "audit", "traffic"]) {
      expect(screen.getByTestId(testids.overviewTile(id))).toHaveTextContent(id === "account" ? "Account" : id[0]?.toUpperCase() + id.slice(1));
    }
    expect(screen.getByTestId(testids.overviewTile("stats"))).toHaveTextContent("Statistics");
  });

  it("opening a tab issues only that tab's reads", async () => {
    const { fake, user } = open();
    await loadedOverview();
    const getCalls = (): string[] => fake.calls.filter((call) => call.method === "GET").map((call) => call.url);
    expect(getCalls()).toEqual(["/api/admin/awake"]);
    await openTab(user, "account");
    await loadedAccount();
    const accountGets = getCalls();
    expect(accountGets).toContain("/api/wallet");
    expect(accountGets).toContain("/api/quests");
    expect(accountGets).toContain("/api/admin/rating");
    expect(accountGets).not.toContain("/api/admin/leaderboard?ladder=constructed");
    expect(accountGets).not.toContain("/api/admin/news");
    expect(accountGets).not.toContain("/api/admin/audit");
    expect(accountGets).not.toContain("/api/admin/stats/daily?days=7");
    await openTab(user, "leaderboard");
    await loadedLeaderboard();
    expect(fake.sent("GET", "/api/admin/leaderboard?ladder=constructed")).toHaveLength(1);
  });

  it("keeps the tab in the URL hash across a reload", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    expect(window.location.hash).toBe("#/news");
  });

  it("opens the hash's tab on boot, and falls back to Overview for an unknown hash", async () => {
    window.location.hash = "#/leaderboard";
    const fake = fakeFetch({ ...dashboardRoutes() });
    const onSignOut = vi.fn();
    const user = userEvent.setup();
    render(<Dashboard api={adminApi(() => Promise.resolve("dev-token"))} me={ME} onSignOut={onSignOut} onSessionEnded={vi.fn()} />);
    await loadedLeaderboard();
    expect(screen.getByTestId(testids.tab("leaderboard"))).toHaveAttribute("aria-selected", "true");
    expect(fake.sent("GET", "/api/admin/leaderboard?ladder=constructed")).toHaveLength(1);
    void user;
    void fake;
  });

  it("a Live seat's name opens Players with that name in the box, and only the dev's submit sends it", async () => {
    const { fake, user } = open({
      "GET /api/admin/awake": { body: AWAKE },
      "GET /api/admin/players?name=Ada%233": { body: { players: [], more: false } },
    });
    await loadedOverview();
    await openTab(user, "live");
    const [ada] = await screen.findAllByTestId(testids.liveSeatPlayer);
    if (ada === undefined) throw new Error("Ada's seat link");
    await user.click(ada);
    await waitFor(() => {
      expect(screen.getByTestId(testids.tab("players"))).toHaveAttribute("aria-selected", "true");
    });
    expect(window.location.hash).toBe("#/players?name=Ada%233");
    expect(screen.getByTestId(testids.playersName)).toHaveValue("Ada#3");
    expect(fake.calls.filter((call) => call.url.startsWith("/api/admin/players"))).toEqual([]);
    await user.click(screen.getByTestId(testids.playersSearch));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/players?name=Ada%233")).toHaveLength(1);
    });
  });

  it("falls back to Overview for an unknown hash", async () => {
    window.location.hash = "#/nope";
    const fake = fakeFetch({ ...dashboardRoutes() });
    render(<Dashboard api={adminApi(() => Promise.resolve("dev-token"))} me={ME} onSignOut={vi.fn()} onSessionEnded={vi.fn()} />);
    await loadedOverview();
    expect(screen.getByTestId(testids.tab("overview"))).toHaveAttribute("aria-selected", "true");
    expect(fake.sent("GET", "/api/admin/awake")).toHaveLength(1);
  });
});

describe("Account", () => {
  it("shows who the server says the account is, and Sign out signs out", async () => {
    const { onSignOut, user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    expect(screen.getByTestId(testids.accountUsername)).toHaveTextContent("devname");
    expect(screen.getByTestId(testids.accountProfileId)).toHaveTextContent("p-dev");
    expect(screen.getByTestId(testids.accountStrict)).toHaveTextContent(/^Yes/u);
    expect(screen.getByTestId(testids.accountSecondFactor)).toHaveTextContent("Yes");
    await user.click(screen.getByTestId(testids.signOut));
    expect(onSignOut).toHaveBeenCalledTimes(1);
  });

  it("every request carries the account's token", async () => {
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    expect(fake.calls.length).toBeGreaterThan(0);
    for (const call of fake.calls) expect(call.headers["authorization"]).toBe("Bearer dev-token");
  });
});

describe("#6022 Server", () => {
  it("shows asleep since its last stop, and every start and stop newest first", async () => {
    open();
    await loadedOverview();
    const state = await screen.findByTestId(testids.awakeState);
    expect(state).toHaveTextContent(`Asleep since ${when(AT + 4000)}`);
    expect(state).toHaveAttribute("data-running", "false");
    const rows = screen.getAllByTestId(testids.awakeWake);
    expect(rows.map((row) => row.dataset["kind"])).toEqual(["stop", "start", "stop", "start"]);
    expect(rows[0]).toHaveTextContent(`Stopped ${when(AT + 4000)}`);
    expect(rows[1]).toHaveTextContent(`Started ${when(AT + 3000)}`);
    expect(screen.getByTestId(testids.awakeCommit)).toHaveTextContent("abc1234");
    expect(screen.getByTestId(testids.awakeInFlight)).toHaveTextContent("None");
  });

  it("shows awake since its last start, its last request, when it sleeps and what is in flight", async () => {
    open({
      "GET /api/admin/awake": {
        body: { ...ASLEEP, running: true, startedAt: AT + 3000, lastRequestAt: AT + 5000, sleepsAt: AT + 9000, inFlight: 0 },
      },
    });
    await loadedOverview();
    const state = await screen.findByTestId(testids.awakeState);
    expect(state).toHaveTextContent(`Awake since ${when(AT + 3000)}`);
    expect(screen.getByTestId(testids.awakeLastRequest)).toHaveTextContent(when(AT + 5000));
    expect(screen.getByTestId(testids.awakeSleepsAt)).toHaveTextContent(when(AT + 9000));
    expect(screen.getByTestId(testids.awakeInFlight)).toHaveTextContent("0");
  });

  it("groups a large in-flight count", async () => {
    open({
      "GET /api/admin/awake": {
        body: { ...ASLEEP, running: true, startedAt: AT + 3000, inFlight: 12345 },
      },
    });
    await loadedOverview();
    expect(await screen.findByTestId(testids.awakeInFlight)).toHaveTextContent("12,345");
  });

  it("shows the Worker's refusal word for word", async () => {
    open({ "GET /api/admin/awake": { status: 429, body: { error: { code: "rate_limited", message: "Access said no." } } } });
    expect(await within(screen.getByTestId(testids.awake)).findByTestId(testids.loadError)).toHaveTextContent(
      "Access said no.",
    );
  });
});

describe("#6028 Pipeline", () => {
  async function openPipeline() {
    const opened = open();
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    await screen.findAllByTestId(testids.pipelineBranch);
    return opened;
  }

  it("shows the three branches with commit, age and how far behind, red only past a day", async () => {
    await openPipeline();
    const rows = screen.getAllByTestId(testids.pipelineBranch);
    expect(rows.map((row) => [row.dataset["branch"], row.dataset["stale"]])).toEqual([
      ["main", "false"],
      ["_staging", "false"],
      ["_production", "true"],
    ]);
    expect(rows[0]).toHaveTextContent("aaaaaaa");
    expect(rows[0]).toHaveTextContent("1 h");
    expect(rows[1]).toHaveTextContent("2 commits, 2 h");
    expect(rows[2]).toHaveTextContent("ccccccc");
    expect(rows[2]).toHaveTextContent("8 d");
    expect(rows[2]).toHaveTextContent("167 commits, 8 d");
    expect(rows[2]).toHaveClass("error");
    expect(rows[1]).not.toHaveClass("error");
  });

  it("#9316 says a part that failed is asked for again after a minute", async () => {
    await openPipeline();
    expect(screen.getByTestId(testids.pipeline)).toHaveTextContent(
      `Read ${when(PIPELINE.generatedAt)}; held ten minutes, and a part that failed is asked for again after a minute.`,
    );
  });

  it("#6028 reads 1 commit singular", async () => {
    const branches =
      PIPELINE.branches.available === false
        ? PIPELINE.branches
        : {
            ...PIPELINE.branches,
            value: PIPELINE.branches.value.map((head) =>
              head.branch === "_staging" ? { ...head, behind: 1, hoursBehind: 1 } : head,
            ),
          };
    const opened = open({ "GET /api/admin/pipeline": { body: { ...PIPELINE, branches } } });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    await screen.findAllByTestId(testids.pipelineBranch);
    const rows = screen.getAllByTestId(testids.pipelineBranch);
    expect(rows[1]).toHaveTextContent("1 commit, 1 h");
  });

  it("shows what each site's deploy put live, and none found as none found", async () => {
    await openPipeline();
    const [main, staging, production] = screen.getAllByTestId(testids.pipelineDeployed);
    expect(main).toHaveTextContent("—");
    expect(staging).toHaveTextContent(`ddddddd, ${when(AT - 5 * 3_600_000)}`);
    expect(production).toHaveTextContent("none found");
  });

  it("shows each super run's result with a link to its failed jobs, and the alerts that are open", async () => {
    await openPipeline();
    const runs = screen.getAllByTestId(testids.pipelineSuperRun);
    expect(runs.map((run) => run.dataset["conclusion"])).toEqual(["success", "failure"]);
    const job = within(runs[1] as HTMLElement).getByTestId(testids.pipelineFailedJob);
    expect(within(job).getByRole("link", { name: "e2e (full)" })).toHaveAttribute("href", "https://github.com/jobs/2");
    const alert = screen.getByTestId(testids.pipelineAlert);
    expect(alert).toHaveTextContent("#40 CI: daily super run failed");
    expect(within(alert).getByRole("link")).toHaveAttribute("href", "https://github.com/Jlore-Studios/JackiOh/issues/40");
  });

  it("#6012 shows whether the bot's token passed its last daily check, and red with its last pass when refused", async () => {
    await openPipeline();
    const token = screen.getByTestId(testids.pipelineToken);
    expect(token.dataset["state"]).toBe("accepted");
    expect(token).toHaveTextContent(`Accepted ${when(AT - 2 * 3_600_000)}`);
    expect(within(token).getByRole("link")).toHaveAttribute("href", "https://github.com/Jlore-Studios/JackiOh/actions/runs/50");
    expect(token).not.toHaveClass("error");
  });

  it("#6012 names a refusal and when the token last passed, or that no run checked it", async () => {
    const run = "https://github.com/Jlore-Studios/JackiOh/actions/runs";
    const refused = { accepted: false, at: AT - 3_600_000, url: `${run}/51` };
    const passed = { accepted: true, at: AT - 25 * 3_600_000, url: `${run}/49` };
    const opened = open({ "GET /api/admin/pipeline": { body: { ...PIPELINE, botToken: { available: true, value: { latest: refused, lastAccepted: passed } } } } });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    const token = await screen.findByTestId(testids.pipelineToken);
    expect(token.dataset["state"]).toBe("refused");
    expect(token).toHaveClass("error");
    expect(token).toHaveTextContent(`Refused ${when(AT - 3_600_000)}; last accepted ${when(AT - 25 * 3_600_000)}`);
    expect(within(token).getAllByRole("link").map((link) => link.getAttribute("href"))).toEqual([`${run}/51`, `${run}/49`]);
    cleanup();

    const none = open({ "GET /api/admin/pipeline": { body: { ...PIPELINE, botToken: { available: true, value: { latest: null, lastAccepted: null } } } } });
    await loadedOverview();
    await openTab(none.user, "pipeline");
    expect((await screen.findByTestId(testids.pipelineToken)).dataset["state"]).toBe("unchecked");
  });

  it("#6077 shows each super run on staging as its line, red where the gating half failed", async () => {
    await openPipeline();
    const lines = screen.getAllByTestId(testids.pipelineSuperLine);
    expect(lines.map((line) => line.dataset["gating"])).toEqual(["not run", "failed"]);
    expect(lines[0]).toHaveTextContent("report-only");
    expect(within(lines[0] as HTMLElement).getByRole("link", { name: "2026-10-31" })).toHaveAttribute("href", "https://github.com/Jlore-Studios/JackiOh/actions/runs/8");
    expect(lines[0]).toHaveTextContent("bbbbbbb");
    expect(within(lines[0] as HTMLElement).getAllByRole("cell").map((cell) => cell.textContent).slice(-2)).toEqual(["2", "4"]);
    expect(within(lines[1] as HTMLElement).getAllByRole("cell").map((cell) => cell.textContent).slice(-2)).toEqual(["—", "—"]);
    expect(lines[1]).toHaveClass("error");
    expect(lines[0]).not.toHaveClass("error");
  });

  it("#6078 lists what waits on a person, oldest first, red where nobody is assigned", async () => {
    await openPipeline();
    const waiting = screen.getAllByTestId(testids.pipelineWaiting);
    expect(waiting.map((issue) => issue.dataset["issue"])).toEqual(["31", "35"]);
    expect(waiting[0]).toHaveTextContent("6 days: #31 CI: production promotion failed, assigned to @ann, @bo");
    expect(within(waiting[0] as HTMLElement).getByRole("link")).toHaveAttribute("href", "https://github.com/Jlore-Studios/JackiOh/issues/31");
    expect(waiting[1]).toHaveTextContent("0 days: #35 Gather: a gather run failed, assigned to nobody");
    expect(waiting[1]).toHaveClass("error");
    expect(screen.getByText(`Listed ${when(AT - 3 * 3_600_000)} by the daily spec fold run, oldest first.`)).toBeInTheDocument();
  });

  it("charts database size, awake hours and games filed", async () => {
    await openPipeline();
    for (const id of ["database", "awake", "gather"] as const) {
      expect(within(screen.getByTestId(testids.pipelineChart(id))).getByTestId(testids.chart)).toBeInTheDocument();
    }
    const database = screen.getByTestId(testids.pipelineChart("database"));
    expect(within(database).getByText("2026-10-30").closest("tr")).toHaveTextContent("2,857");
    expect(within(database).getByText("2026-10-31").closest("tr")).toHaveTextContent("2,860");
    expect(within(screen.getByTestId(testids.pipelineChart("gather"))).getByText("2026-10-31 0.3.8").closest("tr")).toHaveTextContent("150");
  });

  it("#8777 a day one site was not measured reads a dash, and a real zero is plotted", async () => {
    const charts = ["database", "awake"] as const;
    const chart = (id: (typeof charts)[number]) => screen.getByTestId(testids.pipelineChart(id));
    const lineCell = (id: (typeof charts)[number]) => within(chart(id)).getByText("2026-10-31").closest("tr")?.lastElementChild?.textContent;
    const points = (id: (typeof charts)[number]) => chart(id).querySelectorAll("circle").length;
    await openPipeline();
    expect(charts.map(lineCell)).toEqual(["—", "—"]);
    const gapped = charts.map(points);
    cleanup();

    const { usage } = PIPELINE;
    if (usage.available === false) throw new Error("the canned usage");
    const zero = { day: "2026-10-31", site: "staging", databaseMb: 0, awakeHours: 0, diskIoPercent: null, egressGb: null, usageDollars: null };
    const opened = open({ "GET /api/admin/pipeline": { body: { ...PIPELINE, usage: { ...usage, value: [...usage.value, zero] } } } });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    await screen.findAllByTestId(testids.pipelineBranch);
    expect(charts.map(lineCell)).toEqual(["0", "0"]);
    expect(charts.map(points)).toEqual(gapped.map((count) => count + 1));
  });

  it("reads Not available for a part the Worker could not read, and shows the rest", async () => {
    const gap = { available: false, reason: "GITHUB_READ_TOKEN is not set on this Worker, so GitHub is not asked." };
    const opened = open({
      "GET /api/admin/pipeline": {
        body: { ...PIPELINE, branches: gap, alerts: gap, gather: { available: false, reason: "the data branch has no gather ledger yet" } },
      },
    });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    await screen.findAllByTestId(testids.pipelineSuperRun);
    const gaps = screen.getAllByTestId(testids.pipelineUnavailable);
    expect(gaps).toHaveLength(3);
    expect(gaps[0]).toHaveTextContent("Not available: GITHUB_READ_TOKEN is not set");
    expect(gaps[2]).toHaveTextContent("Not available: the data branch has no gather ledger yet");
    expect(screen.queryAllByTestId(testids.pipelineBranch)).toHaveLength(0);
    expect(screen.getByTestId(testids.pipelineChart("database"))).toBeInTheDocument();
  });

  it("shows the Worker's refusal word for word", async () => {
    const opened = open({ "GET /api/admin/pipeline": { status: 429, body: { error: { code: "rate_limited", message: "Access said no." } } } });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    expect(await within(screen.getByTestId(testids.pipeline)).findByTestId(testids.loadError)).toHaveTextContent("Access said no.");
  });

  it("shows text, never markup, from a title or a job name", async () => {
    const opened = open({
      "GET /api/admin/pipeline": {
        body: {
          ...PIPELINE,
          alerts: { available: true, value: [{ number: 1, title: "<b>bold</b>", url: "https://x.test/1", createdAt: AT }] },
        },
      },
    });
    await loadedOverview();
    await openTab(opened.user, "pipeline");
    expect(await screen.findByTestId(testids.pipelineAlert)).toHaveTextContent("<b>bold</b>");
    expect(screen.getByTestId(testids.pipelineAlert).querySelector("b")).toBeNull();
  });
});

describe("Holdings and Dev tools", () => {
  it("shows the account's Jlore and held quests", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    expect(screen.getByTestId(testids.walletJlore)).toHaveTextContent("1,234");
    const rows = screen.getAllByTestId(testids.questRow);
    expect(rows.map((row) => row.dataset["questId"])).toEqual(["q-1", "q-2"]);
    expect(rows[0]).toHaveTextContent("Win 3 games: 1 of 3, pays 50 Jlore and 100 XP");
  });

  it("offers every shipped set's track", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const options = within(screen.getByTestId(testids.set)).getAllByRole("option");
    expect(options.map((option) => option.getAttribute("value"))).toEqual([...SHIPPED_SETS]);
  });

  it("Give XP sends the chosen set and the typed amount, and the status line shows the answer", async () => {
    const { fake, user } = open({ "POST /api/dev/xp": { body: { track: { setId: "Classic", xp: 250, level: 2, rewardsClaimed: 1 } } } });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.selectOptions(screen.getByTestId(testids.set), "Classic");
    await user.type(screen.getByTestId(testids.xpInput), "250");
    await user.click(screen.getByTestId(testids.xpGive));
    await waitFor(() => {
      expect(status()).toHaveAttribute("data-state", "done");
    });
    expect(fake.sent("POST", "/api/dev/xp")[0]?.body).toEqual({ setId: "Classic", xp: 250 });
    expect(status()).toHaveTextContent('Done: {"track":{"setId":"Classic","xp":250,"level":2,"rewardsClaimed":1}}');
  });

  it("Give Jlore sends the typed amount", async () => {
    const { fake, user } = open({ "POST /api/dev/jlore": { body: { jlore: 1734 } } });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.type(screen.getByTestId(testids.jloreInput), "500");
    await user.click(screen.getByTestId(testids.jloreGive));
    await waitFor(() => {
      expect(status()).toHaveTextContent('Done: {"jlore":1734}');
    });
    expect(fake.sent("POST", "/api/dev/jlore")[0]?.body).toEqual({ jlore: 500 });
  });

  it("every other tool sends its own route", async () => {
    const tools: [string, string][] = [
      [testids.fill, "/api/dev/fill"],
      [testids.unlockCosmetics, "/api/dev/cosmetics"],
      ...BARS.map((bar): [string, string] => [testids.bar(bar), `/api/dev/bar/${bar}`]),
      [testids.questGive, "/api/dev/quests"],
      ...CLEAR_PARTS.map((part): [string, string] => [testids.clear(part), `/api/dev/clear/${part}`]),
    ];
    const { fake, user } = open(Object.fromEntries(tools.map(([, path]) => [`POST ${path}`, { body: { written: 3 } }])));
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    for (const [testid, path] of tools) {
      await user.click(screen.getByTestId(testid));
      await waitFor(() => {
        expect(fake.sent("POST", path), path).toHaveLength(1);
        expect(status()).toHaveAttribute("data-state", "done");
      });
      expect(fake.sent("POST", path)[0]?.body).toEqual({});
    }
    expect(screen.getByTestId(testids.fill)).toHaveTextContent("Add all cosmetics and cards");
  });

  it("Complete quest sends the held quest chosen", async () => {
    const { fake, user } = open({ "POST /api/dev/quests/q-2/complete": { body: { completed: "q-2", jlore: 20, xp: 40 } } });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const select = screen.getByTestId(testids.questSelect);
    expect(within(select).getAllByRole("option").map((option) => option.textContent)).toEqual(
      QUESTS.quests.map((quest) => quest.title),
    );
    await user.selectOptions(select, "q-2");
    await user.click(screen.getByTestId(testids.questComplete));
    await waitFor(() => {
      expect(fake.sent("POST", "/api/dev/quests/q-2/complete")).toHaveLength(1);
    });
  });

  it("Complete quest sends nothing with no quest held", async () => {
    const { fake, user } = open({ "GET /api/quests": { body: { quests: [] } } });
    await loadedOverview();
    await openTab(user, "account");
    await screen.findByTestId(testids.ratingValue("constructed"));
    await screen.findByText("None held.");
    const complete = screen.getByTestId(testids.questComplete);
    expect(complete).toBeDisabled();
    fireEvent.click(complete);
    await act(async () => {});
    expect(fake.calls.filter((call) => call.method === "POST" && call.url.includes("/api/dev/quests/"))).toHaveLength(0);
  });

  it("Give XP and Give Jlore send nothing while their field holds no usable number", async () => {
    const { fake, user } = open({
      "POST /api/dev/xp": { body: { track: { setId: SHIPPED_SETS[0], xp: 250, level: 2, rewardsClaimed: 1 } } },
      "POST /api/dev/jlore": { body: { jlore: 1734 } },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    // Empty from the start: both disabled, and even a forced click sends nothing.
    expect(screen.getByTestId(testids.xpGive)).toBeDisabled();
    expect(screen.getByTestId(testids.jloreGive)).toBeDisabled();
    fireEvent.click(screen.getByTestId(testids.xpGive));
    fireEvent.click(screen.getByTestId(testids.jloreGive));
    await act(async () => {});
    expect(fake.sent("POST", "/api/dev/xp")).toHaveLength(0);
    expect(fake.sent("POST", "/api/dev/jlore")).toHaveLength(0);
    // Typed then cleared (Jlore holds whitespace-only as empty): disabled again, still nothing sent.
    await user.type(screen.getByTestId(testids.xpInput), "250");
    expect(screen.getByTestId(testids.xpGive)).not.toBeDisabled();
    await user.clear(screen.getByTestId(testids.xpInput));
    fireEvent.change(screen.getByTestId(testids.jloreInput), { target: { value: "   " } });
    expect(screen.getByTestId(testids.xpGive)).toBeDisabled();
    expect(screen.getByTestId(testids.jloreGive)).toBeDisabled();
    await act(async () => {});
    expect(fake.sent("POST", "/api/dev/xp")).toHaveLength(0);
    expect(fake.sent("POST", "/api/dev/jlore")).toHaveLength(0);
    // A valid entry re-enables and sends exactly that number.
    await user.type(screen.getByTestId(testids.xpInput), "250");
    await user.click(screen.getByTestId(testids.xpGive));
    await waitFor(() => {
      expect(fake.sent("POST", "/api/dev/xp")).toHaveLength(1);
    });
    expect(fake.sent("POST", "/api/dev/xp")[0]?.body).toEqual({ setId: SHIPPED_SETS[0], xp: 250 });
    await user.type(screen.getByTestId(testids.jloreInput), "500");
    await user.click(screen.getByTestId(testids.jloreGive));
    await waitFor(() => {
      expect(fake.sent("POST", "/api/dev/jlore")).toHaveLength(1);
    });
    expect(fake.sent("POST", "/api/dev/jlore")[0]?.body).toEqual({ jlore: 500 });
  });

  it("shows a refusal word for word", async () => {
    const { user } = open({ "POST /api/dev/jlore": refusal("Jlore is a positive whole number.") });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.type(screen.getByTestId(testids.jloreInput), "0");
    await user.click(screen.getByTestId(testids.jloreGive));
    await waitFor(() => {
      expect(status()).toHaveAttribute("data-state", "failed");
    });
    expect(status()).toHaveTextContent("Jlore is a positive whole number.");
  });

  it("R6024000 a write answering 401 mid-session ends the session with the server's message", async () => {
    const { fake, onSessionEnded, user } = open({
      "POST /api/dev/jlore": { status: 401, body: { error: { code: "unauthorized", message: "Sign in again." } } },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const reads = (): number => fake.calls.filter((call) => call.method === "GET").length;
    const before = reads();
    await user.type(screen.getByTestId(testids.jloreInput), "500");
    await user.click(screen.getByTestId(testids.jloreGive));
    await waitFor(() => {
      expect(onSessionEnded).toHaveBeenCalledWith("Sign in again.");
    });
    expect(onSessionEnded).toHaveBeenCalledTimes(1);
    expect(status()).not.toHaveTextContent("Sign in again.");
    expect(reads()).toBe(before);
  });

  it("R6024000 a write answering 403 mid-session shows the forbidden screen, as the gate shows it", async () => {
    const { fake, onSessionEnded, onSignOut, user } = open({
      "POST /api/dev/jlore": { status: 403, body: { error: { code: "forbidden", message: "No longer a dev." } } },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const reads = (): number => fake.calls.filter((call) => call.method === "GET").length;
    const before = reads();
    await user.type(screen.getByTestId(testids.jloreInput), "500");
    await user.click(screen.getByTestId(testids.jloreGive));
    const screenOf = await screen.findByTestId(testids.forbidden);
    expect(screen.getByTestId(testids.forbiddenMessage)).toHaveTextContent("No longer a dev.");
    expect(within(screenOf).getAllByRole("button")).toEqual([screen.getByTestId(testids.signOut)]);
    expect(onSessionEnded).not.toHaveBeenCalled();
    expect(reads()).toBe(before);
    await user.click(screen.getByTestId(testids.signOut));
    expect(onSignOut).toHaveBeenCalledTimes(1);
  });

  it("holds every action of the open tab while a request is out", async () => {
    const { user } = open({ "POST /api/dev/fill": "never" });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.type(screen.getByTestId(testids.xpInput), "250");
    await user.type(screen.getByTestId(testids.jloreInput), "500");
    await user.type(screen.getByTestId(testids.ratingInput("random")), "1650");
    for (const testid of [testids.xpGive, testids.jloreGive, testids.ratingSet("random")]) {
      expect(screen.getByTestId(testid), testid).toBeEnabled();
    }
    await user.click(screen.getByTestId(testids.fill));
    expect(status()).toHaveTextContent("Working…");
    for (const testid of [testids.xpGive, testids.jloreGive, testids.questGive, testids.ratingSet("random")]) {
      expect(screen.getByTestId(testid), testid).toBeDisabled();
    }
  });

  it("an answered request reads the open tab again", async () => {
    const { fake, user } = open({ "POST /api/dev/fill": { body: { cards: 300, cosmetics: 80 } } });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const reads = (): number => fake.calls.filter((call) => call.method === "GET").length;
    const before = reads();
    await user.click(screen.getByTestId(testids.fill));
    await waitFor(() => {
      expect(reads()).toBe(before + 3);
    });
  });

  it("a failure with no answer reads nothing again", async () => {
    const { fake, user } = open({
      "POST /api/dev/fill": () => {
        throw new Error("boom");
      },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const reads = (): number => fake.calls.filter((call) => call.method === "GET").length;
    const before = reads();
    await user.click(screen.getByTestId(testids.fill));
    await waitFor(() => {
      expect(status()).toHaveTextContent(UNREACHABLE_MESSAGE);
    });
    expect(reads()).toBe(before);
  });
});

describe("Rating", () => {
  it("shows each ladder's rating, deviation, volatility, hand-set flag and earned rating", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    expect(screen.getByTestId(testids.ratingValue("constructed"))).toHaveTextContent("1800");
    expect(screen.getByTestId(testids.ratingDeviation("constructed"))).toHaveTextContent("50.12");
    expect(screen.getByTestId(testids.ratingVolatility("constructed"))).toHaveTextContent("0.06");
    expect(screen.getByTestId(testids.ratingHandSet("constructed"))).toHaveTextContent("Yes");
    expect(screen.getByTestId(testids.ratingEarned("constructed"))).toHaveTextContent("1523.46 (deviation 80, volatility 0.06)");
    expect(screen.getByTestId(testids.ratingValue("random"))).toHaveTextContent("1500");
    expect(screen.getByTestId(testids.ratingHandSet("random"))).toHaveTextContent("No");
    expect(screen.getByTestId(testids.ratingEarned("random"))).toHaveTextContent("None kept");
    expect(screen.getByTestId(testids.rating)).toHaveTextContent(
      "On a strict server a hand-set rating is off the public ladder until reset.",
    );
  });

  it("offers Reset to earned only on a hand-set ladder", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    expect(screen.getByTestId(testids.ratingReset("constructed"))).toBeInTheDocument();
    expect(screen.queryByTestId(testids.ratingReset("random"))).toBeNull();
  });

  it("Set sends the ladder and the typed rating; Reset sends the ladder", async () => {
    const { fake, user } = open({
      "PUT /api/admin/rating": { body: { ladders: [] } },
      "POST /api/admin/rating/reset": { body: { ladders: [] } },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.type(screen.getByTestId(testids.ratingInput("random")), "1650.5");
    await user.click(screen.getByTestId(testids.ratingSet("random")));
    await waitFor(() => {
      expect(fake.sent("PUT", "/api/admin/rating")[0]?.body).toEqual({ ladder: "random", rating: 1650.5 });
    });
    await waitFor(() => {
      expect(status()).toHaveAttribute("data-state", "done");
    });
    await user.click(screen.getByTestId(testids.ratingReset("constructed")));
    await waitFor(() => {
      expect(fake.sent("POST", "/api/admin/rating/reset")[0]?.body).toEqual({ ladder: "constructed" });
    });
  });

  it("Set sends nothing while its ladder's field holds no usable number", async () => {
    const { fake, user } = open({
      "PUT /api/admin/rating": { body: { ladders: [] } },
    });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    const set = screen.getByTestId(testids.ratingSet("random"));
    // Empty from the start: disabled, and even a forced click sends nothing.
    expect(set).toBeDisabled();
    fireEvent.click(set);
    await act(async () => {});
    expect(fake.sent("PUT", "/api/admin/rating")).toHaveLength(0);
    // Typed then cleared: disabled again, still nothing sent.
    await user.type(screen.getByTestId(testids.ratingInput("random")), "1650.5");
    expect(set).not.toBeDisabled();
    await user.clear(screen.getByTestId(testids.ratingInput("random")));
    expect(set).toBeDisabled();
    await act(async () => {});
    expect(fake.sent("PUT", "/api/admin/rating")).toHaveLength(0);
    // A valid entry re-enables and sends exactly that number.
    await user.type(screen.getByTestId(testids.ratingInput("random")), "1650.5");
    await user.click(set);
    await waitFor(() => {
      expect(fake.sent("PUT", "/api/admin/rating")[0]?.body).toEqual({ ladder: "random", rating: 1650.5 });
    });
  });

  it("shows the server's range when it refuses a rating", async () => {
    const { user } = open({ "PUT /api/admin/rating": refusal("A rating is a number from 100 to 3000.") });
    await loadedOverview();
    await openTab(user, "account");
    await loadedAccount();
    await user.type(screen.getByTestId(testids.ratingInput("constructed")), "99999");
    await user.click(screen.getByTestId(testids.ratingSet("constructed")));
    await waitFor(() => {
      expect(status()).toHaveTextContent("A rating is a number from 100 to 3000.");
    });
  });
});

describe("Leaderboard", () => {
  it("shows every row, people and bots marked, a bot's strength and persona beside it, a hand-set rating marked", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "leaderboard");
    await loadedLeaderboard();
    const rows = screen.getAllByTestId(testids.leaderboardRow);
    expect(rows.map((row) => [row.dataset["profileId"], row.dataset["kind"]])).toEqual(
      CONSTRUCTED.rows.map((row) => [row.profileId, row.kind]),
    );
    const [you, bot, retired, placing] = rows;
    expect(you).toHaveTextContent("devname (you)");
    expect(you).toHaveAttribute("data-you", "true");
    expect(you).toHaveAttribute("data-hand-set", "true");
    expect(you).toHaveTextContent("Hand-set");
    expect(you).toHaveTextContent("Golden · division 2 · 3/5 pips");
    expect(bot).toHaveTextContent("Bot");
    expect(bot).toHaveTextContent("strength 0.75, aggro");
    expect(bot).toHaveTextContent("25 / 14 / 1");
    expect(bot).toHaveTextContent("1650.5");
    expect(bot).toHaveAttribute("data-hand-set", "false");
    expect(retired).toHaveTextContent("strength 0.2, control, retired");
    expect(retired).toHaveTextContent("Jlorious · #4");
    expect(placing).toHaveTextContent("Person");
    expect(placing).toHaveTextContent("Normal · placements 3/10");
    expect(screen.getByTestId(testids.leaderboardSeason)).toHaveTextContent("Season 2026-11");
    for (const row of rows) {
      expect(within(row).queryAllByRole("button")).toEqual([]);
      expect(row.querySelector("input, select, textarea")).toBeNull();
    }
  });

  it("switches ladder", async () => {
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "leaderboard");
    await loadedLeaderboard();
    expect(screen.getByTestId(testids.ladder("constructed"))).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByTestId(testids.ladder("random")));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.leaderboardRow).map((row) => row.dataset["profileId"])).toEqual(["p-rand"]);
    });
    expect(fake.sent("GET", "/api/admin/leaderboard?ladder=random")).toHaveLength(1);
    expect(screen.getByTestId(testids.ladder("random"))).toHaveAttribute("aria-pressed", "true");
    // Anchored: "1 rows" contains "1 row" as a substring, so a plain string match would pass on the bug.
    expect(screen.getByTestId(testids.leaderboardSeason)).toHaveTextContent(/^Season 2026-11, Random: 1 row$/);
  });
});

describe("News posts", () => {
  it("lists every post as plain text, newest first, a taken-down one without Take down", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    const rows = screen.getAllByTestId(testids.newsRow);
    expect(rows.map((row) => row.dataset["postId"])).toEqual(NEWS.posts.map((post) => post.id));
    const [live, gone] = rows;
    expect(live).toHaveAttribute("data-taken-down", "false");
    expect(within(live as HTMLElement).getByTestId(testids.newsTakeDown)).toBeInTheDocument();
    expect(live).toHaveTextContent(`Posted ${when(AT)} by devname`);
    expect(gone).toHaveAttribute("data-taken-down", "true");
    expect(within(gone as HTMLElement).queryByTestId(testids.newsTakeDown)).toBeNull();
    expect(gone).toHaveTextContent("<b>Old news</b>");
    expect(gone).toHaveTextContent("an account that is gone");
    expect((gone as HTMLElement).querySelector("b, img")).toBeNull();
  });

  it("says a post pays no reward", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    expect(screen.getByTestId(testids.news)).toHaveTextContent(NO_REWARD_NOTE);
  });

  it("Post sends the title and summary as typed, and clears the form once posted", async () => {
    const { fake, user } = open({ "POST /api/admin/news": { status: 201, body: { post: NEWS.posts[0] } } });
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    await user.type(screen.getByTestId(testids.newsTitle), "Server move");
    await user.type(screen.getByTestId(testids.newsSummary), "We move tonight. Expect a short break!");
    await user.click(screen.getByTestId(testids.newsPost));
    await waitFor(() => {
      expect(status()).toHaveTextContent("Posted.");
    });
    expect(fake.sent("POST", "/api/admin/news")[0]?.body).toEqual({
      title: "Server move",
      summary: "We move tonight. Expect a short break!",
    });
    expect(screen.getByTestId(testids.newsTitle)).toHaveValue("");
    expect(screen.getByTestId(testids.newsSummary)).toHaveValue("");
  });

  it("Post sends nothing while the title or the summary is empty or only spaces", async () => {
    const { fake, user } = open({ "POST /api/admin/news": { status: 201, body: { post: NEWS.posts[0] } } });
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    const post = screen.getByTestId(testids.newsPost);
    const title = screen.getByTestId(testids.newsTitle);
    const summary = screen.getByTestId(testids.newsSummary);
    const sent = () => fake.sent("POST", "/api/admin/news");
    // Empty from the start: disabled, and a forced click or submit sends nothing.
    expect(post).toBeDisabled();
    fireEvent.click(post);
    fireEvent.submit(post.closest("form") as HTMLFormElement);
    await act(async () => {});
    expect(sent()).toHaveLength(0);
    // A title alone, then a title with a whitespace-only summary: still disabled.
    await user.type(title, "Server move");
    expect(post).toBeDisabled();
    fireEvent.change(summary, { target: { value: "   " } });
    expect(post).toBeDisabled();
    fireEvent.submit(post.closest("form") as HTMLFormElement);
    await act(async () => {});
    expect(sent()).toHaveLength(0);
    // Both typed: enabled. Clearing the title disables it again.
    fireEvent.change(summary, { target: { value: "We move tonight." } });
    expect(post).not.toBeDisabled();
    await user.clear(title);
    expect(post).toBeDisabled();
    fireEvent.change(title, { target: { value: "   " } });
    expect(post).toBeDisabled();
    fireEvent.submit(post.closest("form") as HTMLFormElement);
    await act(async () => {});
    expect(sent()).toHaveLength(0);
    // Then a valid post sends once, as typed.
    await user.type(title, "Server move");
    await user.click(post);
    await waitFor(() => {
      expect(status()).toHaveTextContent("Posted.");
    });
    expect(sent().map((call) => call.body)).toEqual([{ title: "Server move", summary: "We move tonight." }]);
  });

  it("keeps the form and shows the server's words when it refuses a post", async () => {
    const { user } = open({ "POST /api/admin/news": refusal("A summary is one or two sentences.") });
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    await user.type(screen.getByTestId(testids.newsTitle), "T");
    await user.type(screen.getByTestId(testids.newsSummary), "no stop");
    await user.click(screen.getByTestId(testids.newsPost));
    await waitFor(() => {
      expect(status()).toHaveTextContent("A summary is one or two sentences.");
    });
    expect(screen.getByTestId(testids.newsSummary)).toHaveValue("no stop");
  });

  it("Take down sends the post's id", async () => {
    const { fake, user } = open({ "DELETE /api/admin/news/n-2": { body: { post: { ...NEWS.posts[0], takenDownAt: AT } } } });
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    await user.click(screen.getByTestId(testids.newsTakeDown));
    await waitFor(() => {
      expect(fake.sent("DELETE", "/api/admin/news/n-2")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(status()).toHaveTextContent("Taken down.");
    });
  });

  it("a refused Take down reads the News panel again", async () => {
    let newsReads = 0;
    const { fake, user } = open({
      "DELETE /api/admin/news/n-2": { status: 409, body: { error: { code: "conflict", message: "That post is taken down already." } } },
      "GET /api/admin/news": () => {
        newsReads += 1;
        return newsReads === 1
          ? { body: NEWS }
          : {
              body: {
                posts: NEWS.posts.map((post) =>
                  post.id === "n-2" ? { ...post, takenDownAt: AT } : post,
                ),
              },
            };
      },
    });
    await loadedOverview();
    await openTab(user, "news");
    await loadedNews();
    await user.click(screen.getByTestId(testids.newsTakeDown));
    await waitFor(() => {
      expect(status()).toHaveTextContent("That post is taken down already.");
    });
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/news")).toHaveLength(2);
    });
    await waitFor(() => {
      const rows = screen.getAllByTestId(testids.newsRow);
      expect(rows.map((row) => row.dataset["postId"])).toEqual(["n-2", "n-1"]);
      for (const row of rows) expect(row).toHaveAttribute("data-taken-down", "true");
    });
    expect(screen.queryByTestId(testids.newsTakeDown)).toBeNull();
  });
});

describe("Audit", () => {
  it("lists every action with its request, before and after as JSON text", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    const rows = screen.getAllByTestId(testids.auditRow);
    expect(rows.map((row) => row.dataset["actionId"])).toEqual(["7", "6"]);
    const [latest, older] = rows;
    const action = AUDIT.actions[0];
    expect(latest).toHaveTextContent("devname");
    expect(latest).toHaveTextContent("PUT /api/admin/rating");
    expect(latest).toHaveTextContent(json(action?.request));
    expect(latest).toHaveTextContent(json(action?.before));
    expect(latest).toHaveTextContent(json(action?.after));
    expect(latest).toHaveTextContent(when(AT));
    expect(older).toHaveTextContent("p-gone");
    expect(older).toHaveTextContent("null");
  });

  it("names a deleted account as gone when both profileId and username are empty", async () => {
    const { user } = open({
      "GET /api/admin/audit": {
        body: { actions: [{ ...AUDIT.actions[0], id: 8, profileId: "", username: "" }], nextBeforeId: null },
      },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    expect(screen.getByTestId(testids.auditRow)).toHaveTextContent("an account that is gone");
  });

  it("Refresh reads it again", async () => {
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.click(screen.getByTestId(testids.auditRefresh));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(2);
    });
  });

  it("Apply sends the filters and replaces the list", async () => {
    const filteredUrl = "/api/admin/audit?profile_id=p-dev&route=PUT+%2Fapi%2Fadmin%2Frating";
    const { fake, user } = open({
      [`GET ${filteredUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.type(screen.getByTestId(testids.auditProfile), "p-dev");
    await user.type(screen.getByTestId(testids.auditRoute), "PUT /api/admin/rating");
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(fake.sent("GET", filteredUrl)).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(1);
    expect(screen.queryByTestId(testids.auditOlder)).toBeNull();
  });

  it("Older appends the next page, then hides", async () => {
    const older = {
      id: 5,
      profileId: "p-dev",
      username: "devname",
      route: "POST /api/dev/jlore",
      request: { jlore: 40 },
      before: { jlore: 0 },
      after: { jlore: 40 },
      at: AT - 2,
    };
    const oldest = { ...older, id: 4, at: AT - 3 };
    const { fake, user } = open({
      "GET /api/admin/audit?before_id=6": { body: { actions: [older, oldest], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.click(screen.getByTestId(testids.auditOlder));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit?before_id=6")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(4);
    });
    expect(screen.getAllByTestId(testids.auditRow).map((row) => row.dataset["actionId"])).toEqual([
      "7",
      "6",
      "5",
      "4",
    ]);
    expect(screen.queryByTestId(testids.auditOlder)).toBeNull();
  });

  it("Clear empties the filters and reads the newest page again", async () => {
    const filteredUrl = "/api/admin/audit?profile_id=p-dev&route=PUT+%2Fapi%2Fadmin%2Frating";
    const { fake, user } = open({
      [`GET ${filteredUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.type(screen.getByTestId(testids.auditProfile), "p-dev");
    await user.type(screen.getByTestId(testids.auditRoute), "PUT /api/admin/rating");
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    await user.click(screen.getByTestId(testids.auditClear));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(2);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    });
    expect(screen.getByTestId(testids.auditProfile)).toHaveValue("");
    expect(screen.getByTestId(testids.auditRoute)).toHaveValue("");
  });

  it("Apply sends the time window and replaces the list", async () => {
    const since = "2026-11-01T02:00";
    const until = "2026-11-01T04:00";
    const filteredUrl = `/api/admin/audit?since=${utc(since)}&until=${utc(until)}`;
    const { fake, user } = open({
      [`GET ${filteredUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: until } });
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(fake.sent("GET", filteredUrl)).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(1);
    expect(screen.queryByTestId(testids.auditOlder)).toBeNull();
  });

  it("Apply with a Since that is not a date warns and keeps the previous rows", async () => {
    const since = "2026-11-01T02:00";
    // A datetime-local input never holds garbage (the browser and jsdom blank it), so make the parse fail.
    const parse = Date.parse.bind(Date);
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    const spy = vi.spyOn(Date, "parse").mockImplementation((text) => (text === `${since}Z` ? Number.NaN : parse(text)));
    try {
      await user.click(screen.getByTestId(testids.auditApply));
      expect(screen.getByTestId(testids.auditDateError)).toHaveTextContent("Since is not a date.");
    } finally {
      spy.mockRestore();
    }
    expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(1);
    expect(fake.sent("GET", `/api/admin/audit?since=${parse(`${since}Z`)}`)).toHaveLength(0);
    expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    // Emptying the field applies the unbounded filter, with no warning.
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: "" } });
    await user.click(screen.getByTestId(testids.auditApply));
    expect(screen.queryByTestId(testids.auditDateError)).toBeNull();
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    });
  });

  it("Apply names every field that is not a date", async () => {
    const since = "2026-11-01T02:00";
    const until = "2026-11-01T04:00";
    const parse = Date.parse.bind(Date);
    const { user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: until } });
    const spy = vi.spyOn(Date, "parse").mockImplementation((text) => (text === `${until}Z` ? Number.NaN : parse(text)));
    try {
      await user.click(screen.getByTestId(testids.auditApply));
      expect(screen.getByTestId(testids.auditDateError)).toHaveTextContent("Until is not a date.");
    } finally {
      spy.mockRestore();
    }
    const both = vi.spyOn(Date, "parse").mockReturnValue(Number.NaN);
    try {
      await user.click(screen.getByTestId(testids.auditApply));
      expect(screen.getByTestId(testids.auditDateError)).toHaveTextContent("Since and Until are not dates.");
    } finally {
      both.mockRestore();
    }
    await user.click(screen.getByTestId(testids.auditClear));
    expect(screen.queryByTestId(testids.auditDateError)).toBeNull();
  });

  it("Apply with Since after Until shows the date error and sends nothing", async () => {
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: "2026-11-01T04:00" } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: "2026-11-01T02:00" } });
    await user.click(screen.getByTestId(testids.auditApply));
    expect(screen.getByTestId(testids.auditDateError)).toHaveTextContent("since must not be after until");
    // Let a request a reversed Apply wrongly sent reach the fake; every audit call counts, whatever its query.
    await act(async () => {});
    expect(fake.calls.filter((call) => call.url.startsWith("/api/admin/audit"))).toHaveLength(1);
    expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(1);
    expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
  });

  it("Apply with the range put right clears the error and sends both bounds once", async () => {
    const since = "2026-11-01T02:00";
    const until = "2026-11-01T04:00";
    const filteredUrl = `/api/admin/audit?since=${utc(since)}&until=${utc(until)}`;
    const { fake, user } = open({
      [`GET ${filteredUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: until } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: since } });
    await user.click(screen.getByTestId(testids.auditApply));
    expect(screen.getByTestId(testids.auditDateError)).toBeInTheDocument();
    await act(async () => {});
    expect(fake.calls.filter((call) => call.url.startsWith("/api/admin/audit"))).toHaveLength(1);
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: until } });
    await user.click(screen.getByTestId(testids.auditApply));
    expect(screen.queryByTestId(testids.auditDateError)).toBeNull();
    await waitFor(() => {
      expect(fake.sent("GET", filteredUrl)).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(1);
  });

  it("#8777 the Audit's Since and Until say UTC", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    expect(screen.getByLabelText("Since (UTC)")).toBe(screen.getByTestId(testids.auditSince));
    expect(screen.getByLabelText("Until (UTC)")).toBe(screen.getByTestId(testids.auditUntil));
  });

  it("Apply with Since equal to Until still sends", async () => {
    const moment = "2026-11-01T02:00";
    const equalUrl = `/api/admin/audit?since=${utc(moment)}&until=${utc(moment)}`;
    const { fake, user } = open({
      [`GET ${equalUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: moment } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: moment } });
    await user.click(screen.getByTestId(testids.auditApply));
    expect(screen.queryByTestId(testids.auditDateError)).toBeNull();
    await waitFor(() => {
      expect(fake.sent("GET", equalUrl)).toHaveLength(1);
    });
  });

  it("Clear empties the time window too", async () => {
    const since = "2026-11-01T02:00";
    const until = "2026-11-01T04:00";
    const filteredUrl = `/api/admin/audit?since=${utc(since)}&until=${utc(until)}`;
    const { fake, user } = open({
      [`GET ${filteredUrl}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: until } });
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    await user.click(screen.getByTestId(testids.auditClear));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit")).toHaveLength(2);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    });
    expect(screen.getByTestId(testids.auditSince)).toHaveValue("");
    expect(screen.getByTestId(testids.auditUntil)).toHaveValue("");
  });

  it("Older keeps the time window", async () => {
    const since = "2026-11-01T02:00";
    const until = "2026-11-01T04:00";
    const window = `since=${utc(since)}&until=${utc(until)}`;
    const olderUrl = `/api/admin/audit?before_id=7&${window}`;
    const older = { ...AUDIT.actions[1], id: 5, at: AT - 2 };
    const { fake, user } = open({
      [`GET /api/admin/audit?${window}`]: { body: { actions: [AUDIT.actions[0]], nextBeforeId: 7 } },
      [`GET ${olderUrl}`]: { body: { actions: [older], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    fireEvent.change(screen.getByTestId(testids.auditSince), { target: { value: since } });
    fireEvent.change(screen.getByTestId(testids.auditUntil), { target: { value: until } });
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    await user.click(screen.getByTestId(testids.auditOlder));
    await waitFor(() => {
      expect(fake.sent("GET", olderUrl)).toHaveLength(1);
    });
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    });
    expect(screen.getAllByTestId(testids.auditRow).map((row) => row.dataset["actionId"])).toEqual([
      "7",
      "5",
    ]);
    expect(screen.queryByTestId(testids.auditOlder)).toBeNull();
  });

  it("Older after a failed filtered read uses the shown list's filter", async () => {
    const { fake, user } = open({
      "GET /api/admin/audit?profile_id=p-dev": refusal("The server is busy."),
      "GET /api/admin/audit?before_id=6": { body: { actions: [], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.type(screen.getByTestId(testids.auditProfile), "p-dev");
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit?profile_id=p-dev")).toHaveLength(1);
    });
    await waitFor(() => {
      expect(
        within(screen.getByTestId(testids.audit)).getByTestId(testids.loadError),
      ).toHaveTextContent("The server is busy.");
    });
    expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(2);
    await user.click(screen.getByTestId(testids.auditOlder));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit?before_id=6")).toHaveLength(1);
    });
    expect(
      fake.calls.filter((call) => call.url.includes("before_id") && call.url.includes("profile_id")),
    ).toHaveLength(0);
  });

  it("drops an Older answer that lands after a new first page", async () => {
    let resolveOlder!: (reply: Reply) => void;
    const gated = new Promise<Reply>((resolve) => {
      resolveOlder = resolve;
    });
    const only = {
      id: 9,
      profileId: "p-dev",
      username: "devname",
      route: "PUT /api/admin/rating",
      request: { ladder: "constructed", rating: 1800 },
      before: { rating: 1523.456, handSet: false },
      after: { rating: 1800, handSet: true },
      at: AT,
    };
    const stale = { ...only, id: 5, at: AT - 2 };
    const { fake, user } = open({
      "GET /api/admin/audit?before_id=6": () => gated,
      "GET /api/admin/audit?profile_id=p-dev": { body: { actions: [only], nextBeforeId: null } },
    });
    await loadedOverview();
    await openTab(user, "audit");
    await loadedAudit();
    await user.click(screen.getByTestId(testids.auditOlder));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/audit?before_id=6")).toHaveLength(1);
    });
    await user.type(screen.getByTestId(testids.auditProfile), "p-dev");
    await user.click(screen.getByTestId(testids.auditApply));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(1);
    });
    expect(screen.getAllByTestId(testids.auditRow)[0]?.dataset["actionId"]).toBe("9");
    await act(async () => {
      resolveOlder({ body: { actions: [stale], nextBeforeId: 5 } });
    });
    expect(screen.getAllByTestId(testids.auditRow).map((row) => row.dataset["actionId"])).toEqual(["9"]);
    expect(screen.queryByTestId(testids.auditOlder)).toBeNull();
  });
});

describe("#6025 Traffic", () => {
  it("shows each hostname's series and tables, the workers and the containers", async () => {
    const { user } = open();
    await loadedOverview();
    await openTab(user, "traffic");
    await loadedTraffic();
    const host = screen.getByTestId(testids.trafficHost("jackioh.com"));
    expect(host).toHaveTextContent("jackioh.com");
    expect(host).toHaveTextContent("50,000");
    expect(host).toHaveTextContent("/api/catalog");
    expect(host).toHaveTextContent("United States");
    expect(host).toHaveTextContent("2xx");
    expect(screen.getByTestId(testids.trafficHost("staging.jackioh.com"))).toHaveTextContent("staging.jackioh.com");
    const workers = screen.getByTestId(testids.trafficWorkers);
    expect(workers).toHaveTextContent("jackioh");
    expect(workers).toHaveTextContent("1,053");
    expect(workers).toHaveTextContent("Not given");
    const containers = screen.getByTestId(testids.trafficContainers);
    expect(containers).toHaveTextContent("production");
    expect(containers).toHaveTextContent("9.1");
    expect(containers).toHaveTextContent("0.34");
    // The fixture's 404 panel is missing, so the tab says so instead of showing numbers.
    const notes = screen.getAllByTestId(testids.trafficNote);
    expect(notes.map((note) => note.textContent)).toContain(
      "Cloudflare's plan did not give the 404s answered under /api/, so the tab shows none.",
    );
    expect(screen.getByTestId(testids.trafficDay(7))).toHaveAttribute("aria-pressed", "true");
  });

  it("switching window reads that window alone", async () => {
    const { fake, user } = open();
    await loadedOverview();
    await openTab(user, "traffic");
    await loadedTraffic();
    expect(fake.sent("GET", "/api/admin/traffic?days=7")).toHaveLength(1);
    expect(screen.getByText(/What Cloudflare counted in/)).toHaveTextContent(
      "What Cloudflare counted in 7 days,",
    );
    await user.click(screen.getByTestId(testids.trafficDay(1)));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/traffic?days=1")).toHaveLength(1);
    });
    expect(screen.getByTestId(testids.trafficDay(1))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(testids.trafficDay(1))).toHaveTextContent("Day");
    await waitFor(() => {
      expect(screen.getByText(/What Cloudflare counted in/)).toHaveTextContent(
        "What Cloudflare counted in the last day,",
      );
    });
    expect(screen.getByText(/What Cloudflare counted in/)).not.toHaveTextContent(/in day,/);
  });

  it("keeps the previous window on screen with a loading note while the next loads", async () => {
    let answerDay!: (reply: Reply) => void;
    const gated = new Promise<Reply>((resolve) => {
      answerDay = resolve;
    });
    const { fake, user } = open({ "GET /api/admin/traffic?days=1": () => gated });
    await loadedOverview();
    await openTab(user, "traffic");
    await loadedTraffic();
    await user.click(screen.getByTestId(testids.trafficDay(1)));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/traffic?days=1")).toHaveLength(1);
    });
    // The 7-day tables stay, the caption still names them, and a note says the new window is loading.
    expect(screen.getByTestId(testids.trafficHost("jackioh.com"))).toHaveTextContent("50,000");
    expect(screen.getByText(/What Cloudflare counted in/)).toHaveTextContent("What Cloudflare counted in 7 days,");
    expect(screen.queryByText("…")).toBeNull();
    const loading = screen
      .getAllByTestId(testids.trafficNote)
      .map((note) => note.textContent)
      .filter((text) => text?.startsWith("Loading"));
    expect(loading).toEqual([
      "Loading the figures for the last day; the tables below are still for 7 days.",
    ]);
    await act(async () => {
      answerDay({ body: { ...TRAFFIC, days: 1 } });
    });
    await waitFor(() => {
      expect(screen.getByText(/What Cloudflare counted in/)).toHaveTextContent(
        "What Cloudflare counted in the last day,",
      );
    });
    expect(
      screen.getAllByTestId(testids.trafficNote).filter((note) => note.textContent?.startsWith("Loading")),
    ).toHaveLength(0);
  });

  it("says the analytics token is not set, and nothing else fails", async () => {
    const { user } = open({ "GET /api/admin/traffic?days=7": { body: TRAFFIC_UNCONFIGURED } });
    await loadedOverview();
    await openTab(user, "traffic");
    const note = await screen.findByTestId(testids.trafficNote);
    expect(note).toHaveTextContent("CF_ANALYTICS_TOKEN is not set");
    expect(screen.queryByTestId(testids.trafficHost("jackioh.com"))).toBeNull();
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
  });

  it("#7534 says the zone tag is not confirmed, and nothing else fails", async () => {
    const { user } = open({ "GET /api/admin/traffic?days=7": { body: TRAFFIC_ZONE_TAG_UNCONFIRMED } });
    await loadedOverview();
    await openTab(user, "traffic");
    const note = await screen.findByTestId(testids.trafficNote);
    expect(note).toHaveTextContent("The zone tag is not confirmed yet");
    expect(screen.queryByTestId(testids.trafficHost("jackioh.com"))).toBeNull();
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
  });
});

describe("#7014 a refused read mid-session", () => {
  const answer = (status: number, code: string, message: string): Route => ({
    status,
    body: { error: { code, message } },
  });
  const UNAUTHORIZED = answer(401, "unauthorized", "Sign in again.");
  const FORBIDDEN = answer(403, "forbidden", "This account is not a dev account.");

  const READS: [tab: string, route: string][] = [
    ["overview", "GET /api/admin/awake"],
    ["account", "GET /api/wallet"],
    ["account", "GET /api/admin/rating"],
    ["leaderboard", "GET /api/admin/leaderboard?ladder=constructed"],
    ["news", "GET /api/admin/news"],
    ["moderation", "GET /api/admin/moderation"],
    ["audit", "GET /api/admin/audit"],
    ["stats", "GET /api/admin/stats/daily?days=7"],
    ["traffic", "GET /api/admin/traffic?days=7"],
    ["pipeline", "GET /api/admin/pipeline"],
    ["live", "GET /api/admin/awake"],
  ];

  async function startOn(tab: string, routes: Record<string, Route>) {
    window.location.hash = `#/${tab}`;
    const fake = fakeFetch({ ...dashboardRoutes(), ...routes });
    const onSignOut = vi.fn();
    const onSessionEnded = vi.fn();
    const user = userEvent.setup();
    render(
      <Dashboard
        api={adminApi(() => Promise.resolve("dev-token"))}
        me={ME}
        onSignOut={onSignOut}
        onSessionEnded={onSessionEnded}
      />,
    );
    return { fake, onSignOut, onSessionEnded, user };
  }

  it.each(READS)("a 401 from the %s tab's %s ends the session with the server's message", async (tab, route) => {
    const { onSessionEnded } = await startOn(tab, { [route]: UNAUTHORIZED });
    await waitFor(() => {
      expect(onSessionEnded).toHaveBeenCalledWith("Sign in again.");
    });
    expect(onSessionEnded).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.forbidden)).toBeNull();
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
  });

  it.each(READS)("a 403 from the %s tab's %s shows the forbidden screen with Sign out", async (tab, route) => {
    const { onSessionEnded, onSignOut, user } = await startOn(tab, { [route]: FORBIDDEN });
    const gate = await screen.findByTestId(testids.forbidden);
    expect(screen.getByTestId(testids.forbiddenMessage)).toHaveTextContent("This account is not a dev account.");
    expect(within(gate).getAllByRole("button")).toEqual([screen.getByTestId(testids.signOut)]);
    expect(screen.queryByTestId(testids.dashboard)).toBeNull();
    expect(onSessionEnded).not.toHaveBeenCalled();
    await user.click(screen.getByTestId(testids.signOut));
    expect(onSignOut).toHaveBeenCalledTimes(1);
  });

  it("both reads of one tab answering 401 end the session once", async () => {
    const { onSessionEnded } = await startOn("account", {
      "GET /api/wallet": UNAUTHORIZED,
      "GET /api/quests": UNAUTHORIZED,
      "GET /api/admin/rating": UNAUTHORIZED,
    });
    await waitFor(() => {
      expect(onSessionEnded).toHaveBeenCalledTimes(1);
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(onSessionEnded).toHaveBeenCalledTimes(1);
  });

  it("an Older page answering 401 ends the session", async () => {
    const { onSessionEnded, user } = await startOn("audit", {
      "GET /api/admin/audit": { body: { ...AUDIT, nextBeforeId: 6 } },
      "GET /api/admin/audit?before_id=6": UNAUTHORIZED,
    });
    await loadedAudit();
    await user.click(screen.getByTestId(testids.auditOlder));
    await waitFor(() => {
      expect(onSessionEnded).toHaveBeenCalledWith("Sign in again.");
    });
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
  });

  const SEARCH = "GET /api/admin/players?name=max";
  const LIST = "GET /api/admin/players/p-max/matches";
  const OLDER = `${LIST}?before=c-1`;
  const GLICKO = { rating: 1500, deviation: 80, volatility: 0.06 };
  const MAX = {
    profileId: "p-max",
    username: "Max",
    createdAt: AT,
    lastSeenAt: null,
    rating: { constructed: GLICKO, random: GLICKO },
    banned: false,
  };
  const PLAYERS: Record<string, Route> = {
    [SEARCH]: { body: { players: [MAX], more: false } },
    [LIST]: { body: { matches: [], nextBefore: "c-1" } },
  };
  const PLAYERS_READS: [read: string, route: string][] = [
    ["search", SEARCH],
    ["choice of account", LIST],
    ["Older", OLDER],
  ];

  async function searchPlayers(user: ReturnType<typeof userEvent.setup>, name: string): Promise<void> {
    const input = await screen.findByTestId(testids.playersName);
    await user.clear(input);
    await user.type(input, name);
    await user.click(screen.getByTestId(testids.playersSearch));
  }

  // Makes the reads in turn, up to the one `route` refuses.
  async function playersUpTo(route: string, reply: Route) {
    const started = await startOn("players", { ...PLAYERS, [route]: reply });
    await searchPlayers(started.user, "max");
    if (route === SEARCH) return started;
    await started.user.click(await screen.findByTestId(testids.playerChoose));
    if (route === LIST) return started;
    await started.user.click(await screen.findByTestId(testids.playerMatchesOlder));
    return started;
  }

  it.each(PLAYERS_READS)("#8777 a 401 from the Players tab's %s ends the session with the server's message", async (_read, route) => {
    const { onSessionEnded } = await playersUpTo(route, UNAUTHORIZED);
    await waitFor(() => {
      expect(onSessionEnded).toHaveBeenCalledWith("Sign in again.");
    });
    expect(onSessionEnded).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.forbidden)).toBeNull();
    expect(screen.queryByTestId(testids.playersError)).toBeNull();
  });

  it.each(PLAYERS_READS)("#8777 a 403 from the Players tab's %s shows the forbidden screen", async (_read, route) => {
    const { onSessionEnded } = await playersUpTo(route, FORBIDDEN);
    await screen.findByTestId(testids.forbidden);
    expect(screen.getByTestId(testids.forbiddenMessage)).toHaveTextContent("This account is not a dev account.");
    expect(screen.queryByTestId(testids.dashboard)).toBeNull();
    expect(onSessionEnded).not.toHaveBeenCalled();
  });

  it("#8777 a refused search a newer one has overtaken is ignored", async () => {
    let refuseFirst: (() => void) | undefined;
    const { onSessionEnded, user } = await startOn("players", {
      [SEARCH]: () =>
        new Promise<Reply>((resolve) => {
          refuseFirst = () => {
            resolve({ status: 401, body: { error: { code: "unauthorized", message: "Sign in again." } } });
          };
        }),
      "GET /api/admin/players?name=maxi": { body: { players: [MAX], more: false } },
    });
    await searchPlayers(user, "max");
    await searchPlayers(user, "maxi");
    await screen.findByTestId(testids.playerRow);
    if (refuseFirst === undefined) throw new Error("the first search was sent");
    refuseFirst();
    await act(() => new Promise((resolve) => setTimeout(resolve, 0)));
    expect(onSessionEnded).not.toHaveBeenCalled();
    expect(screen.queryByTestId(testids.forbidden)).toBeNull();
    expect(screen.queryByTestId(testids.playersError)).toBeNull();
    expect(screen.getByTestId(testids.playerRow)).toHaveTextContent("Max");
  });

  it.each([
    [429, "rate_limited", "Slow down."],
    [500, "internal", "The database is away."],
  ])("a %i keeps the error text and the old value, and the session", async (status, code, message) => {
    const { fake, onSessionEnded, user } = await startOn("audit", {});
    await loadedAudit();
    const rows = screen.getAllByTestId(testids.auditRow).length;
    fake.routes["GET /api/admin/audit"] = answer(status, code, message);
    await user.click(screen.getByTestId(testids.auditRefresh));
    expect(await screen.findByTestId(testids.loadError)).toHaveTextContent(message);
    expect(screen.getAllByTestId(testids.auditRow)).toHaveLength(rows);
    expect(onSessionEnded).not.toHaveBeenCalled();
    expect(screen.queryByTestId(testids.forbidden)).toBeNull();
  });
});

describe("#7188 Check again", () => {
  const DOWN: Route = { status: 503, body: { error: { code: "unavailable", message: "Down for a moment." } } };
  const READS = [
    { name: "Server", tab: "overview", route: "GET /api/admin/awake", section: testids.awake },
    { name: "Pipeline", tab: "pipeline", route: "GET /api/admin/pipeline", section: testids.pipeline },
    { name: "Holdings wallet", tab: "account", route: "GET /api/wallet", section: testids.holdings },
    { name: "Holdings quests", tab: "account", route: "GET /api/quests", section: testids.holdings },
    { name: "Rating", tab: "account", route: "GET /api/admin/rating", section: testids.rating },
    { name: "Leaderboard", tab: "leaderboard", route: "GET /api/admin/leaderboard?ladder=constructed", section: testids.leaderboard },
    { name: "News", tab: "news", route: "GET /api/admin/news", section: testids.news },
    { name: "Moderation", tab: "moderation", route: "GET /api/admin/moderation", section: testids.moderation },
    { name: "Audit", tab: "audit", route: "GET /api/admin/audit", section: testids.audit },
    { name: "Statistics", tab: "stats", route: "GET /api/admin/stats/daily?days=7", section: testids.stats },
    { name: "Traffic", tab: "traffic", route: "GET /api/admin/traffic?days=7", section: testids.traffic },
  ] as const;

  for (const read of READS) {
    it(`a failed ${read.name} read offers Check again, which asks the same read and clears on a 200`, async () => {
      const { fake, user } = open({ [read.route]: DOWN });
      if (read.tab !== "overview") {
        await loadedOverview();
        await openTab(user, read.tab);
      }
      const section = await screen.findByTestId(read.section);
      expect(await within(section).findByTestId(testids.loadError)).toHaveTextContent("Down for a moment.");
      expect(within(section).getAllByTestId(testids.loadAgain)).toHaveLength(1);
      const [method = "", url = ""] = read.route.split(" ");
      const asked = fake.sent(method, url).length;
      const answer = dashboardRoutes()[read.route];
      if (answer === undefined) throw new Error(`no canned answer for ${read.route}`);
      fake.routes[read.route] = answer;
      await user.click(within(section).getByTestId(testids.loadAgain));
      await waitFor(() => {
        expect(within(section).queryByTestId(testids.loadError)).toBeNull();
      });
      expect(within(section).queryByTestId(testids.loadAgain)).toBeNull();
      expect(fake.sent(method, url)).toHaveLength(asked + 1);
    });
  }

  it("a Check again that fails again keeps the error and the button", async () => {
    const { fake, user } = open();
    await loadedOverview();
    fake.routes["GET /api/admin/news"] = DOWN;
    await openTab(user, "news");
    const section = screen.getByTestId(testids.news);
    await within(section).findByTestId(testids.loadError);
    const asked = fake.sent("GET", "/api/admin/news").length;
    await user.click(within(section).getByTestId(testids.loadAgain));
    await waitFor(() => {
      expect(fake.sent("GET", "/api/admin/news")).toHaveLength(asked + 1);
    });
    expect(within(section).getByTestId(testids.loadError)).toHaveTextContent("Down for a moment.");
    expect(within(section).getByTestId(testids.loadAgain)).toBeInTheDocument();
  });

  it("a 401 on a tab's read ends the session and offers no Check again; a 403 shows the forbidden screen", async () => {
    const ended = open({ "GET /api/admin/news": { status: 401, body: { error: { code: "unauthorized", message: "Sign in again." } } } });
    await loadedOverview();
    await openTab(ended.user, "news");
    await waitFor(() => {
      expect(ended.onSessionEnded).toHaveBeenCalledWith("Sign in again.");
    });
    expect(screen.queryByTestId(testids.loadAgain)).toBeNull();
    cleanup();

    const refused = open({ "GET /api/admin/audit": { status: 403, body: { error: { code: "forbidden", message: "No longer a dev." } } } });
    await loadedOverview();
    await openTab(refused.user, "audit");
    await screen.findByTestId(testids.forbidden);
    expect(screen.queryByTestId(testids.loadAgain)).toBeNull();
  });
});
