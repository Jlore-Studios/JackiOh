// The Dev tools panel (SPEC §14.10, R1300000): each tool is a request to its dev route, sent as
// typed, and its section's line says what the server answered (R7327000). The quest tools (§14.9,
// #1304) pick from `GET /api/quests`; the bar tools (§14.5, R1310003) fill a token bar.

import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { keptPaths, type QuestView } from "../net/api.ts";
import { cachedRead, keepRead } from "../net/readCache.ts";
import DevTools, { DEV_CLEAR_PARTS, DEV_SECTIONS, devSectionTestid, devStatusTestid, devToolsTestid, type DevSection } from "./DevTools.tsx";

const TOKEN = "token-1";

const QUESTS: QuestView[] = [
  { questId: "win-3", title: "Win 3 games", progress: 1, target: 3, jlore: 80, xp: 4000, arrivedAt: 1 },
  { questId: "traps-3", title: "Play 3 Traps", progress: 0, target: 3, jlore: 60, xp: 3000, arrivedAt: 2 },
];

function response(status: number, body?: unknown): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    text: () => Promise.resolve(body === undefined ? "" : JSON.stringify(body)),
  } as unknown as Response;
}

function listsQuests(url: string, init?: RequestInit): boolean {
  return new URL(url, "http://localhost").pathname === "/api/quests" && (init?.method ?? "GET") === "GET";
}

/** `fetch` answering `GET /api/quests` with `quests` and every other request with `status` and `body`. */
function answer(status: number, body?: unknown, quests: QuestView[] = []) {
  return vi.fn((url: string, init?: RequestInit) =>
    Promise.resolve(listsQuests(url, init) ? response(200, { quests, nextDueAt: null }) : response(status, body)),
  );
}

/** The requests `fetchMock` saw to a dev route, in order. */
function devCalls(fetchMock: ReturnType<typeof answer>): [url: string, init?: RequestInit][] {
  return fetchMock.mock.calls.filter(([url, init]) => !listsQuests(url, init));
}

function sent(fetchMock: ReturnType<typeof answer>, n: number): { path: string; method: string | undefined; body: unknown } {
  const [url, init] = devCalls(fetchMock)[n] ?? [];
  return {
    path: new URL(String(url), "http://localhost").pathname,
    method: init?.method,
    body: typeof init?.body === "string" ? JSON.parse(init.body) : undefined,
  };
}

/** A section's answer line. */
function statusOf(section: DevSection): HTMLElement {
  return screen.getByTestId(devStatusTestid(section));
}

/** A clear, asked and confirmed. */
async function clearAndConfirm(part: string): Promise<void> {
  await userEvent.click(screen.getByTestId(`dev-tools-clear-${part}`));
  await userEvent.click(screen.getByTestId(devToolsTestid.clearConfirm));
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("R1300000 the Dev tools panel", () => {
  it("R1300000 sends each tool to its dev route and shows the answer", async () => {
    const fetchMock = answer(200, { jlore: 50 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const status = statusOf("economy");

    await userEvent.type(screen.getByTestId(devToolsTestid.jlore), "50");
    await userEvent.click(screen.getByTestId(devToolsTestid.giveJlore));
    await waitFor(() => {
      expect(status).toHaveTextContent("Done.");
    });
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/jlore", method: "POST", body: { jlore: 50 } });
    const [, init] = devCalls(fetchMock)[0] ?? [];
    expect((init?.headers as Record<string, string>).authorization).toBe(`Bearer ${TOKEN}`);

    await userEvent.selectOptions(screen.getByTestId(devToolsTestid.set), "Classic");
    await userEvent.type(screen.getByTestId(devToolsTestid.xp), "4500");
    await userEvent.click(screen.getByTestId(devToolsTestid.giveXp));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(2);
    });
    expect(sent(fetchMock, 1)).toEqual({ path: "/api/dev/xp", method: "POST", body: { setId: "Classic", xp: 4500 } });

    await userEvent.click(screen.getByTestId(devToolsTestid.fill));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(3);
    });
    expect(sent(fetchMock, 2).path).toBe("/api/dev/fill");

    await clearAndConfirm("everything");
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(4);
    });
    expect(sent(fetchMock, 3)).toEqual({ path: "/api/dev/clear/everything", method: "POST", body: {} });
    for (const part of ["cards", "cosmetics", "jlore", "counters", "tracks"]) {
      expect(screen.getByTestId(`dev-tools-clear-${part}`)).toBeInTheDocument();
    }
  });

  it("R1300000 an empty XP box disables Give XP and sends nothing", async () => {
    const fetchMock = answer(200, { xp: 4500 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const status = statusOf("economy");
    const giveXp = screen.getByTestId(devToolsTestid.giveXp);
    expect(giveXp).toBeDisabled();
    await userEvent.click(giveXp);
    expect(devCalls(fetchMock)).toHaveLength(0);
    expect(status).not.toHaveTextContent("Working…");
  });

  it("R1300000 an empty Jlore box disables Give Jlore and sends nothing", async () => {
    const fetchMock = answer(200, { jlore: 50 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const status = statusOf("economy");
    const giveJlore = screen.getByTestId(devToolsTestid.giveJlore);
    expect(giveJlore).toBeDisabled();
    await userEvent.click(giveJlore);
    expect(devCalls(fetchMock)).toHaveLength(0);
    expect(status).not.toHaveTextContent("Working…");
  });

  it("R1300000 a typed amount stays enabled and sends Number(text)", async () => {
    const fetchMock = answer(200, { jlore: 50 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    expect(screen.getByTestId(devToolsTestid.giveXp)).toBeDisabled();
    expect(screen.getByTestId(devToolsTestid.giveJlore)).toBeDisabled();

    await userEvent.type(screen.getByTestId(devToolsTestid.jlore), "50");
    await userEvent.click(screen.getByTestId(devToolsTestid.giveJlore));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(1);
    });
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/jlore", method: "POST", body: { jlore: 50 } });

    await userEvent.selectOptions(screen.getByTestId(devToolsTestid.set), "Classic");
    await userEvent.type(screen.getByTestId(devToolsTestid.xp), "4500");
    expect(screen.getByTestId(devToolsTestid.giveXp)).toBeEnabled();
    await userEvent.click(screen.getByTestId(devToolsTestid.giveXp));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(2);
    });
    expect(sent(fetchMock, 1)).toEqual({ path: "/api/dev/xp", method: "POST", body: { setId: "Classic", xp: 4500 } });
  });

  it("R1310003 the bar buttons fill the card and cosmetic token bars through the server", async () => {
    const fetchMock = answer(200, { written: 2 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const status = statusOf("bars");
    expect(screen.getByTestId(devToolsTestid.fillCardBar)).toHaveTextContent("Fill the card token bar");
    expect(screen.getByTestId(devToolsTestid.fillCosmeticBar)).toHaveTextContent("Fill the cosmetic token bar");

    await userEvent.click(screen.getByTestId(devToolsTestid.fillCardBar));
    await waitFor(() => {
      expect(status).toHaveTextContent("Done.");
    });
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/bar/card", method: "POST", body: {} });
    const [, init] = devCalls(fetchMock)[0] ?? [];
    expect((init?.headers as Record<string, string>).authorization).toBe(`Bearer ${TOKEN}`);

    await userEvent.click(screen.getByTestId(devToolsTestid.fillCosmeticBar));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(2);
    });
    expect(sent(fetchMock, 1)).toEqual({ path: "/api/dev/bar/cosmetic", method: "POST", body: {} });
    await waitFor(() => {
      expect(status).toHaveTextContent("Done.");
    });
    cleanup();

    // A refusal reads in the server's own words.
    vi.stubGlobal("fetch", answer(403, { error: { code: "forbidden", message: "Only a dev account may use the dev tools." } }));
    render(<DevTools token={TOKEN} />);
    await userEvent.click(screen.getByTestId(devToolsTestid.fillCosmeticBar));
    expect(await screen.findByText("Only a dev account may use the dev tools.")).toBe(statusOf("bars"));
  });

  it("R1300000 gives a quest and completes the one picked from those held", async () => {
    const fetchMock = answer(200, { completed: "traps-3", jlore: 60, xp: 3000 }, QUESTS);
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const status = statusOf("quests");

    await userEvent.click(screen.getByTestId(devToolsTestid.giveQuest));
    await waitFor(() => {
      expect(status).toHaveTextContent("Done.");
    });
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/quests", method: "POST", body: {} });

    const pick = screen.getByTestId(devToolsTestid.quest);
    await waitFor(() => {
      expect(pick).toBeEnabled();
    });
    expect([...pick.querySelectorAll("option")].map((option) => option.textContent)).toEqual(["Win 3 games", "Play 3 Traps"]);
    await userEvent.selectOptions(pick, "traps-3");
    await userEvent.click(screen.getByTestId(devToolsTestid.completeQuest));
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(2);
    });
    expect(sent(fetchMock, 1)).toEqual({ path: "/api/dev/quests/traps-3/complete", method: "POST", body: {} });
    await waitFor(() => {
      expect(status).toHaveTextContent("Done.");
    });
  });

  it("R1300000 has no quest to complete while none is held", async () => {
    const fetchMock = answer(200, {});
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    await waitFor(() => {
      expect(fetchMock).toHaveBeenCalled();
    });
    expect(screen.getByTestId(devToolsTestid.completeQuest)).toBeDisabled();
    expect(screen.getByTestId(devToolsTestid.giveQuest)).toBeEnabled();
  });

  it("R1300000 says the server's refusal in its own words", async () => {
    vi.stubGlobal(
      "fetch",
      answer(403, { error: { code: "forbidden", message: "Only a dev account may use the dev tools." } }),
    );
    render(<DevTools token={TOKEN} />);
    await userEvent.click(screen.getByTestId(devToolsTestid.fill));
    expect(await screen.findByText("Only a dev account may use the dev tools.")).toBe(statusOf("economy"));
  });

  it("R3156001 Unlock all cosmetics asks the server for every cosmetic and nothing else", async () => {
    const fetchMock = answer(200, { cosmetics: 120 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);

    await userEvent.click(screen.getByTestId(devToolsTestid.unlockCosmetics));
    await waitFor(() => {
      expect(statusOf("economy")).toHaveTextContent("Done.");
    });
    expect(devCalls(fetchMock)).toHaveLength(1);
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/cosmetics", method: "POST", body: {} });
    const [, init] = devCalls(fetchMock)[0] ?? [];
    expect((init?.headers as Record<string, string>).authorization).toBe(`Bearer ${TOKEN}`);
  });

  it("R3206000 a dev tool's success empties what is kept, and the held quests are read again", async () => {
    const fetchMock = answer(200, { cards: 1, cosmetics: 1 }, QUESTS);
    vi.stubGlobal("fetch", fetchMock);
    const questReads = (): number => fetchMock.mock.calls.filter(([url, init]) => listsQuests(url, init)).length;
    keepRead(TOKEN, keptPaths.wallet, { jlore: 5 });
    render(<DevTools token={TOKEN} />);
    await waitFor(() => {
      expect(cachedRead(TOKEN, keptPaths.quests), "the mount's read landed and was kept").toBeDefined();
    });
    expect(questReads()).toBe(1);

    await userEvent.click(screen.getByTestId(devToolsTestid.fill));
    await waitFor(() => {
      expect(statusOf("economy")).toHaveTextContent("Done.");
    });

    // The quests it just read were fresh, yet the tool changed them: the effect that follows asks the server.
    await waitFor(() => {
      expect(questReads()).toBe(2);
    });
    expect(cachedRead(TOKEN, keptPaths.wallet), "the wallet kept before the tool is gone").toBeUndefined();
  });

  it("R1300000 holds every button while a request is out", async () => {
    let finish: (response: Response) => void = () => undefined;
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string, init?: RequestInit) =>
        listsQuests(url, init)
          ? Promise.resolve(response(200, { quests: [], nextDueAt: null }))
          : new Promise<Response>((resolve) => {
              finish = resolve;
            }),
      ),
    );
    render(<DevTools token={TOKEN} />);
    await userEvent.click(screen.getByTestId(devToolsTestid.fill));

    expect(statusOf("economy")).toHaveTextContent("Working…");
    expect(screen.getByTestId(devToolsTestid.giveJlore)).toBeDisabled();
    expect(screen.getByTestId("dev-tools-clear-cards")).toBeDisabled();
    expect(screen.getByTestId(devToolsTestid.giveQuest)).toBeDisabled();
    expect(screen.getByTestId(devToolsTestid.unlockCosmetics)).toBeDisabled();
    finish(response(200, { cards: 0, cosmetics: 0 }));
    await waitFor(() => {
      expect(statusOf("economy")).toHaveTextContent("Done.");
    });
    expect(screen.getByTestId(devToolsTestid.fill)).toBeEnabled();
  });
});

describe("R7327000 the Dev tools in sections", () => {
  it("R7327000 draws six sections under headings, in order, each holding its own tools and the clears drawn as destructive", async () => {
    vi.stubGlobal("fetch", answer(200, {}, QUESTS));
    render(<DevTools token={TOKEN} />);
    const panel = screen.getByTestId(devToolsTestid.panel);

    const sections = within(panel).getAllByRole("region");
    expect(sections.map((section) => section.getAttribute("data-testid"))).toEqual(DEV_SECTIONS.map(devSectionTestid));
    expect(sections.map((section) => within(section).getByRole("heading", { level: 3 }).textContent)).toEqual([
      "Economy",
      "Token bars",
      "Quests",
      "Statistics",
      "Accounts",
      "Danger zone",
    ]);
    for (const section of sections) expect(section).toHaveAccessibleName(within(section).getByRole("heading").textContent ?? "");

    const holds: Record<DevSection, string[]> = {
      economy: [devToolsTestid.set, devToolsTestid.xp, devToolsTestid.giveXp, devToolsTestid.jlore, devToolsTestid.giveJlore, devToolsTestid.fill, devToolsTestid.unlockCosmetics],
      bars: [devToolsTestid.fillCardBar, devToolsTestid.fillCosmeticBar],
      quests: [devToolsTestid.giveQuest, devToolsTestid.quest, devToolsTestid.completeQuest],
      stats: [devToolsTestid.fetchLive],
      accounts: [devToolsTestid.username, devToolsTestid.markSynthetic, devToolsTestid.clearSynthetic],
      danger: DEV_CLEAR_PARTS.map((part) => `dev-tools-clear-${part}`),
    };
    for (const section of DEV_SECTIONS) {
      const region = screen.getByTestId(devSectionTestid(section));
      for (const testid of holds[section]) expect(within(region).getByTestId(testid), `${section}: ${testid}`).toBeInTheDocument();
      expect(within(region).getByTestId(devStatusTestid(section))).toHaveAttribute("role", "status");
    }
    // Only the clears are destructive, and every clear is.
    const destructive = [...panel.querySelectorAll(".button-danger")].map((button) => button.getAttribute("data-testid"));
    expect(destructive).toEqual(holds.danger);
    await waitFor(() => {
      expect(screen.getByTestId(devToolsTestid.quest)).toBeEnabled();
    });
  });

  it("R7327000 a clear asks once: Cancel sends nothing and gives the focus back, and the clear itself sends it", async () => {
    const fetchMock = answer(200, { written: 3 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);

    const clearCards = screen.getByTestId("dev-tools-clear-cards");
    await userEvent.click(clearCards);
    const question = screen.getByTestId(devToolsTestid.clearQuestion);
    expect(question).toHaveAttribute("role", "alertdialog");
    expect(question).toHaveAccessibleName("Clear all your cards? This can't be undone.");
    expect(question).toHaveTextContent("Clear all your cards? This can't be undone.");
    // The safe choice first, holding the focus; the act last, destructive, naming the clear.
    const answers = within(question).getAllByRole("button");
    expect(answers).toHaveLength(2);
    const [cancel = question, act = question] = answers;
    expect(cancel).toBe(screen.getByTestId(devToolsTestid.clearCancel));
    expect(cancel).toHaveFocus();
    expect(act).toBe(screen.getByTestId(devToolsTestid.clearConfirm));
    expect(act).toHaveTextContent("Clear cards");
    expect(act).toHaveClass("button-danger");
    expect(devCalls(fetchMock)).toHaveLength(0);

    await userEvent.click(cancel);
    expect(screen.queryByTestId(devToolsTestid.clearQuestion)).toBeNull();
    expect(devCalls(fetchMock)).toHaveLength(0);
    expect(screen.getByTestId("dev-tools-clear-cards")).toHaveFocus();
    expect(statusOf("danger")).toBeEmptyDOMElement();

    await clearAndConfirm("tracks");
    await waitFor(() => {
      expect(statusOf("danger")).toHaveTextContent("Done.");
    });
    expect(devCalls(fetchMock)).toHaveLength(1);
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/clear/tracks", method: "POST", body: {} });
    expect(screen.queryByTestId(devToolsTestid.clearQuestion)).toBeNull();
  });

  it("R7327000 the Danger zone carries no note, and every clear still asks before it runs", async () => {
    const fetchMock = answer(200, { written: 1 });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);

    const danger = screen.getByTestId(devSectionTestid("danger"));
    expect(danger).not.toHaveTextContent(/asks once/i);

    for (const part of DEV_CLEAR_PARTS) {
      await userEvent.click(screen.getByTestId(`dev-tools-clear-${part}`));
      const question = screen.getByTestId(devToolsTestid.clearQuestion);
      expect(question).toHaveAttribute("role", "alertdialog");
      expect(devCalls(fetchMock)).toHaveLength(0);
      await userEvent.click(screen.getByTestId(devToolsTestid.clearCancel));
      expect(screen.queryByTestId(devToolsTestid.clearQuestion)).toBeNull();
      expect(devCalls(fetchMock)).toHaveLength(0);
    }
  });

  it("R7327000 each answer shows on its own section's line, a success or the server's refusal word for word", async () => {
    vi.stubGlobal("fetch", answer(200, { cards: 1, cosmetics: 1 }));
    render(<DevTools token={TOKEN} />);

    await userEvent.click(screen.getByTestId(devToolsTestid.fill));
    await waitFor(() => {
      expect(statusOf("economy")).toHaveAttribute("data-answer", "done");
    });
    expect(statusOf("economy")).toHaveTextContent("Done.");
    for (const section of DEV_SECTIONS.filter((one) => one !== "economy")) {
      expect(statusOf(section), section).toBeEmptyDOMElement();
      expect(statusOf(section), section).toHaveAttribute("data-answer", "none");
    }
    cleanup();

    vi.stubGlobal("fetch", answer(409, { error: { code: "full", message: "You hold the most quests already." } }));
    render(<DevTools token={TOKEN} />);
    await userEvent.click(screen.getByTestId(devToolsTestid.fill));
    await waitFor(() => {
      expect(statusOf("economy")).toHaveAttribute("data-answer", "failed");
    });
    await userEvent.click(screen.getByTestId(devToolsTestid.giveQuest));
    await waitFor(() => {
      expect(statusOf("quests")).toHaveAttribute("data-answer", "failed");
    });
    expect(statusOf("quests")).toHaveTextContent("You hold the most quests already.");
    // The newest answer stands alone, beside the section that asked.
    expect(statusOf("economy")).toBeEmptyDOMElement();
  });

  it("R7327000 R5274000 the Statistics section's Fetch live sends /stats' request and answers on its line", async () => {
    const fetchMock = answer(200, { loading: false });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);

    await userEvent.click(screen.getByTestId(devToolsTestid.fetchLive));
    await waitFor(() => {
      expect(statusOf("stats")).toHaveTextContent("Done.");
    });
    expect(devCalls(fetchMock)).toHaveLength(1);
    expect(sent(fetchMock, 0)).toEqual({ path: "/api/dev/stats-refresh", method: "POST", body: {} });
  });
});

describe("R9898000 the synthetic mark", () => {
  it("R9898000 marks or clears the account of the username typed, and waits for one", async () => {
    const fetchMock = answer(200, { username: "Max#2", synthetic: true });
    vi.stubGlobal("fetch", fetchMock);
    render(<DevTools token={TOKEN} />);
    const mark = screen.getByTestId(devToolsTestid.markSynthetic);
    const clear = screen.getByTestId(devToolsTestid.clearSynthetic);
    expect(mark).toBeDisabled();
    expect(clear).toBeDisabled();

    await userEvent.type(screen.getByTestId(devToolsTestid.username), "Max#2");
    await userEvent.click(mark);
    await waitFor(() => {
      expect(statusOf("accounts")).toHaveTextContent("Done.");
    });
    await userEvent.click(clear);
    await waitFor(() => {
      expect(devCalls(fetchMock)).toHaveLength(2);
    });
    const request = { path: "/api/dev/synthetic", method: "POST" };
    expect(sent(fetchMock, 0)).toEqual({ ...request, body: { username: "Max#2", synthetic: true } });
    expect(sent(fetchMock, 1)).toEqual({ ...request, body: { username: "Max#2", synthetic: false } });
  });
});
