// `/account`: the three things it has to get right: which account is signed in, its record, and
// signing out, which clears the token `net/session.ts` wrote.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { RANK_STREAK_FLAME_LENGTH as N } from "@jackioh/server-config";
import { usernameTestid } from "../auth/testids.ts";
import { formatDateTime } from "../i18n/i18n.ts";
import { streakWords } from "../rank/StreakFlame.tsx";
import {
  getCosmeticPacks,
  getOwnRank,
  getPacks,
  getProfile,
  getQuests,
  getReplays,
  getTokens,
  getWallet,
  previewUsername,
  saveUsername,
  type MeResponse,
  type OwnRankResponse,
  type OwnUsername,
} from "../net/api.ts";
import { announceAccountChange } from "../net/gate.ts";
import { navigate } from "../net/navigate.ts";
import { SESSION_STORAGE_KEY, readSession } from "../net/session.ts";
import { bodyless, expectLoadFailed } from "../test/failed.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { COPIED_MS } from "../net/useCopied.ts";
import { settle } from "../test/settle.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import AccountRoute, { accountTestid, formatWinRate, statusWords } from "./account.tsx";
import { resetSigningOutForTests } from "../auth/signOut.ts";
import { packTestid } from "../packs/packs.ts";
import { shopTestid } from "../shop/shop.ts";
import { devToolsTestid } from "./DevTools.tsx";
import { accountSectionPath, type AccountSection } from "./accountSections.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return {
    ...actual,
    getProfile: vi.fn(),
    getOwnRank: vi.fn(),
    getReplays: vi.fn(),
    getPacks: vi.fn(),
    getQuests: vi.fn(),
    getWallet: vi.fn(),
    getTokens: vi.fn(),
    getCollection: vi.fn(),
    getOwnedCosmetics: vi.fn(),
    getCosmeticPacks: vi.fn(),
    buyPack: vi.fn(),
    openCosmeticPack: vi.fn(),
    previewUsername: vi.fn(),
    saveUsername: vi.fn(),
  };
});

vi.mock("../net/gate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/gate.ts")>();
  return { ...actual, announceAccountChange: vi.fn() };
});

const TOKEN = "token-1";

function profileBody(over: Partial<Parameters<typeof Object.assign>[0]> = {}) {
  return {
    id: "p1",
    email: "player1@example.com",
    status: "active" as const,
    record: { wins: 7, losses: 2, draws: 1 },
    winRate: 0.7,
    ...over,
  };
}

function rankBody(over: Partial<OwnRankResponse> = {}): OwnRankResponse {
  return {
    season: "v0.2",
    ladder: "constructed",
    profileId: "p1",
    username: "Max#3",
    rank: { tier: "normal", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" },
    streak: 2,
    record: { games: 10, wins: 7, losses: 2, draws: 1 },
    badges: [{ seasonId: "v0.1", tier: "normal", division: 2 }],
    ...over,
  };
}

/** R3733000: opens a section of the account screen, as a press on its list item does. */
function openSection(section: AccountSection): void {
  act(() => {
    navigate(accountSectionPath(section));
  });
}

beforeEach(() => {
  vi.mocked(getReplays).mockResolvedValue({ replays: [], nextBefore: null });
  vi.mocked(getOwnRank).mockResolvedValue(rankBody());
  vi.mocked(getQuests).mockResolvedValue({ quests: [], nextDueAt: null });
});

afterEach(() => {
  cleanup();
  window.history.replaceState(null, "", "/");
  vi.resetAllMocks();
});

describe("formatWinRate", () => {
  it("renders a rate as a whole percent", () => {
    expect(formatWinRate(0.7)).toBe("70%");
    expect(formatWinRate(0)).toBe("0%");
    expect(formatWinRate(1)).toBe("100%");
  });

  /** Nothing played is not the same claim as losing everything. */
  it("shows a dash rather than 0% when nothing has been played", () => {
    expect(formatWinRate(null)).toBe("—");
  });
});

describe("the account screen", () => {
  it("wears the tavern frame of the way in, and names a pending account's status in a player's words", () => {
    render(
      <AccountRoute
        token={TOKEN}
        me={{
          profile: { id: "p1", status: "pending" },
          needsInviteCode: true,
          emailVerified: true,
          currentMatchId: null,
          email: "player1@example.com",
        }}
      />,
    );
    const screenRoot = screen.getByTestId("account-screen");
    expect(screenRoot).toHaveClass("tavern");
    const status = screen.getByTestId("account-status");
    expect(status.textContent).toBe("Waiting for an invite code");
    expect(status.tagName).not.toBe("CODE");
    expect(status).toHaveAttribute("data-status", "pending");
    expect(screen.getByTestId("account-redeem")).toHaveClass("button-primary");
    // Sign-out revokes the session too, and the screen says so.
    expect(screenRoot.textContent).toMatch(/revoke/);
    expect(screenRoot.textContent).not.toMatch(/clears this device.s token/);
  });

  it("says each status in a player's words", () => {
    expect(statusWords("pending")).toBe("Waiting for an invite code");
    expect(statusWords("active")).toBe("Active");
    expect(statusWords("banned")).toBe("Banned");
  });

  it("R3223000 the screen has one visible h1, the PageTitle", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-email")).toHaveTextContent("player1@example.com");
    expectOnePageTitle("Account");
    expect(screen.getAllByRole("heading", { level: 2 }).length, "section headings are h2, under the h1").toBeGreaterThan(0);
  });

  it("shows which account you are signed in as, and its record", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-email")).toHaveTextContent("player1@example.com");
    // In a player's words, with the raw status beside it for tests.
    expect(screen.getByTestId("account-status")).toHaveTextContent("Active");
    expect(screen.getByTestId("account-status")).toHaveAttribute("data-status", "active");
    expect(screen.getByTestId("account-win-rate")).toHaveTextContent("70%");
    expect(screen.getByTestId("account-record")).toHaveTextContent("7–2–1");
  });

  it("shows the visible rank and the season badges, never a rating", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} />);

    const rank = await screen.findByTestId("account-rank");
    expect(rank).toHaveTextContent("Max#3 · Normal Grape III · Season v0.2");
    // #1650: the crest carries the pips, and the long words are its name.
    const crest = within(rank).getByRole("img", { name: "Normal Grape III · 1/3 pips" });
    expect(crest).toHaveAttribute("data-size", "large");
    expect(crest.querySelectorAll(".rank-crest__pip")).toHaveLength(3);
    expect(crest.querySelectorAll('.rank-crest__pip[data-filled="true"]')).toHaveLength(1);
    const badges = screen.getByTestId("account-badges");
    expect(badges).toHaveTextContent("Season best: Normal Grape II · Season v0.1");
    expect(within(badges).getByRole("img", { name: "Normal Grape II · v0.1" })).toBeInTheDocument();
    expect(screen.getByTestId("account-leaderboard")).toHaveAttribute("href", "/leaderboard");
    expect(screen.queryByTestId("account-rating")).toBeNull();
  });

  it("R2778000 shows the Constructed ladder's rank and then the All random one's, each read on its own", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockImplementation(async (_token, ladder = "constructed") =>
      ladder === "random"
        ? rankBody({
            ladder: "random",
            rank: { tier: "golden", division: 1, pips: 2, pipsPerDivision: 3, floor: "golden" },
            record: { games: 3, wins: 3, losses: 0, draws: 0 },
            badges: [],
          })
        : rankBody(),
    );
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId(accountTestid.rank)).toHaveTextContent("Normal Grape III");
    const random = await screen.findByTestId(accountTestid.randomRank);
    expect(random).toHaveTextContent("Max#3 · Golden Grape I · Season v0.2");
    expect(screen.getByTestId(accountTestid.randomSeasonRecord)).toHaveTextContent("This season (ranked): 3–0–0");
    expect(screen.getByTestId(accountTestid.randomBadges)).toHaveTextContent(/no season best yet/i);
    expect(screen.getByTestId(accountTestid.seasonRecord)).toHaveTextContent("7–2–1");
    expect(screen.getAllByRole("heading", { name: "Constructed" }).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("heading", { name: "All random" }).length).toBeGreaterThan(0);
    expect(vi.mocked(getOwnRank)).toHaveBeenCalledWith(TOKEN, "random");
  });

  it("says so when no season best has been earned yet", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ badges: [] }));
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-badges")).toHaveTextContent(/no season best yet/i);
  });

  it("says so plainly when no match has been finished", async () => {
    vi.mocked(getProfile).mockResolvedValue(
      profileBody({ record: { wins: 0, losses: 0, draws: 0 }, winRate: null }),
    );
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-win-rate")).toHaveTextContent("—");
    expect(screen.getByText(/no finished matches yet/i)).toBeInTheDocument();
  });

  it("R1646000 links neither the Collection nor the Shop, and shows no quests", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    const { container } = render(<AccountRoute token={TOKEN} />);

    await screen.findByTestId(accountTestid.record);
    expect(await screen.findByTestId(accountTestid.leaderboard)).toHaveAttribute("href", "/leaderboard");
    for (const href of ["/collection", "/shop"]) {
      expect(container.querySelector(`a[href="${href}"]`), href).toBeNull();
    }
    expect(screen.queryByRole("link", { name: "Collection" })).toBeNull();
    expect(screen.queryByRole("link", { name: "Shop" })).toBeNull();
    expect(screen.queryByTestId("quests-panel")).toBeNull();
    expect(getQuests).not.toHaveBeenCalled();
  });

  it("relays a failed read instead of rendering an empty account", async () => {
    vi.mocked(getProfile).mockRejectedValue(new Error("the server refused"));
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-error")).toHaveTextContent("the server refused");
  });

  it("R7364000 a failed account read says the account didn't load and why, never the client's own words", async () => {
    vi.mocked(getProfile).mockRejectedValue(bodyless(404));
    render(<AccountRoute token={TOKEN} />);

    const failed = expectLoadFailed(await screen.findByTestId(accountTestid.error), "Your account didn't load.");
    expect(within(failed).getByTestId(accountTestid.retry)).toHaveTextContent("Try again");
    expect(failed).toHaveTextContent("Error 404");
  });

  it("#1568 a failed read offers Try again, which reads the account again and shows it", async () => {
    vi.mocked(getProfile).mockRejectedValueOnce(new Error("the server refused")).mockResolvedValueOnce(profileBody());
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId(accountTestid.error)).toHaveTextContent("the server refused");
    expect(screen.getByTestId(accountTestid.retry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(accountTestid.retry));
    expect(screen.getByTestId(accountTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(accountTestid.loading), "panel");
    expect(screen.queryByTestId(accountTestid.retry)).toBeNull();

    expect(await screen.findByTestId(accountTestid.email)).toHaveTextContent("player1@example.com");
    expect(screen.queryByTestId(accountTestid.loading)).toBeNull();
    expect(screen.queryByText("Loading your account…")).toBeNull();
    expect(getProfile).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("#8767 a renewed token whose read succeeds clears the failed line", async () => {
    vi.mocked(getProfile).mockRejectedValueOnce(new Error("the server refused")).mockResolvedValueOnce(profileBody());
    const view = render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId(accountTestid.error)).toHaveTextContent("the server refused");
    expect(screen.getByTestId(accountTestid.retry)).toBeInTheDocument();

    view.rerender(<AccountRoute token="token-2" />);

    expect(await screen.findByTestId(accountTestid.email)).toHaveTextContent("player1@example.com");
    expect(screen.queryByTestId(accountTestid.error)).toBeNull();
    expect(screen.queryByTestId(accountTestid.retry)).toBeNull();
    expect(getProfile).toHaveBeenLastCalledWith("token-2");
  });

  it("R3733000 mounts only the open section: Overview holds the summary, and none of the sign-in options", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId("account-email")).toBeInTheDocument();
    expect(screen.getByTestId("account-rank")).toBeInTheDocument();
    expect(screen.getByTestId("account-leaderboard")).toBeInTheDocument();
    expect(screen.getByTestId("account-record")).toBeInTheDocument();
    expect(screen.getByTestId("account-sign-out")).toBeInTheDocument();
    expect(screen.getByTestId(accountTestid.listItem("overview"))).toHaveAttribute("aria-current", "page");
    expect(screen.queryByTestId(accountTestid.username)).toBeNull();
    expect(screen.queryByTestId("settings-email-input")).toBeNull();
    expect(screen.queryByTestId("account-two-step")).toBeNull();
    expect(screen.queryByTestId(usernameTestid.input)).toBeNull();
    expect(screen.queryByTestId("account-delete")).toBeNull();
  });

  it("R3733000 Sign-in & security and Delete account hold the rare options", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    vi.stubGlobal(
      "fetch",
      vi.fn(() => Promise.reject(new Error("no provider"))),
    );
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    try {
      render(
        <AccountRoute
          token={TOKEN}
          me={{
            profile: { id: "p1", status: "active" },
            needsInviteCode: false,
            emailVerified: true,
            currentMatchId: null,
            email: "player1@example.com",
            username: { name: "Player#7", nextChangeAt: null, promptOwed: false },
          }}
        />,
      );
      await screen.findByTestId("account-email");

      await userEvent.click(screen.getByTestId(accountTestid.listItem("security")));
      expect(screen.getByTestId(accountTestid.listItem("security"))).toHaveAttribute("aria-current", "page");
      expect(screen.getByTestId(usernameTestid.input)).toBeInTheDocument();
      expect(screen.getByTestId("settings-email")).toBeInTheDocument();
      expect(screen.getByTestId("account-two-step")).toBeInTheDocument();
      expect(screen.queryByTestId("account-delete")).toBeNull();

      await userEvent.click(screen.getByTestId(accountTestid.listItem("delete")));
      expect(screen.getByTestId("account-delete")).toHaveClass("button-danger");
      expect(screen.queryByTestId(usernameTestid.input)).toBeNull();
      expect(screen.queryByTestId("settings-email")).toBeNull();
      expect(screen.queryByTestId("account-two-step")).toBeNull();
    } finally {
      vi.unstubAllEnvs();
      vi.unstubAllGlobals();
      window.localStorage.removeItem(SESSION_STORAGE_KEY);
    }
  });

  it("signing out clears the stored token", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    expect(readSession(), "premise: a session exists").not.toBeNull();

    render(<AccountRoute token={TOKEN} />);
    await screen.findByTestId("account-email");
    await userEvent.click(screen.getByTestId("account-sign-out"));

    await waitFor(() => {
      expect(readSession(), "the token is gone").toBeNull();
    });
  });

  it("R194 a sign-out that has to wait (an expired session) says so and cannot be pressed again", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    // The renewal sign-out needs before it can revoke never answers here.
    vi.stubGlobal("fetch", vi.fn(() => new Promise<Response>(() => {})));
    const assign = vi.fn();
    vi.stubGlobal("location", { ...window.location, assign });
    window.localStorage.setItem(
      SESSION_STORAGE_KEY,
      JSON.stringify({ accessToken: TOKEN, refreshToken: "live-refresh", expiresAt: Date.now() - 60_000 }),
    );
    try {
      render(<AccountRoute token={TOKEN} />);
      await screen.findByTestId("account-email");
      const button = screen.getByTestId("account-sign-out");
      await userEvent.click(button);

      expect(button).toHaveTextContent("Signing out…");
      expect(button).toBeDisabled();
      expect(assign, "still waiting on the renewal").not.toHaveBeenCalled();
    } finally {
      resetSigningOutForTests();
      vi.unstubAllEnvs();
      vi.unstubAllGlobals();
    }
  });

  it("R2101000 shows a flame with the streak beside the rank at or past RANK_STREAK_FLAME_LENGTH", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ streak: N }));
    render(<AccountRoute token={TOKEN} />);

    const rank = await screen.findByTestId("account-rank");
    const flame = within(rank).getByRole("img", { name: streakWords(N) });
    expect(flame).toHaveAttribute("data-size", "large");
    expect(flame).toHaveTextContent(String(N));
  });

  it("R2101000 shows no flame below the threshold, nor once a loss has set the streak to 0", async () => {
    for (const streak of [N - 1, 0]) {
      vi.mocked(getProfile).mockResolvedValue(profileBody());
      vi.mocked(getOwnRank).mockResolvedValue(rankBody({ streak }));
      render(<AccountRoute token={TOKEN} />);

      const rank = await screen.findByTestId("account-rank");
      expect(rank.querySelector(".streak-flame")).toBeNull();
      cleanup();
    }
  });

  it("R2255000 shows this season's ranked record under its label, beside the rank and apart from the all-time record", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ record: { games: 24, wins: 14, losses: 9, draws: 1 } }));
    render(<AccountRoute token={TOKEN} />);

    const season = await screen.findByTestId(accountTestid.seasonRecord);
    expect(season).toHaveTextContent("This season (ranked): 14–9–1");
    expect(screen.getByTestId(accountTestid.rank).nextElementSibling).toBe(season);
    expect(screen.getByTestId(accountTestid.record)).toHaveTextContent("7–2–1");
  });

  it("R2255000 leaves the season line out while the season has no games, the all-time record unchanged", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ record: { games: 0, wins: 0, losses: 0, draws: 0 } }));
    render(<AccountRoute token={TOKEN} />);

    await screen.findByTestId(accountTestid.rank);
    expect(screen.queryByTestId(accountTestid.seasonRecord)).toBeNull();
    expect(screen.queryByText(/This season \(ranked\)/)).toBeNull();
    expect(screen.getByTestId(accountTestid.record)).toHaveTextContent("7–2–1");
    expect(screen.getByTestId(accountTestid.winRate)).toHaveTextContent("70%");
  });

  it("R3957000 Overview has no 'This season' heading while neither ladder has a season game", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ record: { games: 0, wins: 0, losses: 0, draws: 0 } }));
    render(<AccountRoute token={TOKEN} />);

    await screen.findByTestId(accountTestid.randomRank);
    expect(screen.queryByRole("heading", { name: "This season" })).toBeNull();
    expect(screen.queryByTestId(accountTestid.overviewSeasonRecord)).toBeNull();
    expect(screen.queryByTestId(accountTestid.overviewRandomSeasonRecord)).toBeNull();
    expect(screen.getByRole("heading", { name: "All time" })).toBeInTheDocument();
  });

  it("R3957000 Overview's 'This season' heading sits over the record of a ladder that has season games", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockImplementation(async (_token, ladder = "constructed") =>
      ladder === "random"
        ? rankBody({ ladder: "random", record: { games: 0, wins: 0, losses: 0, draws: 0 } })
        : rankBody({ record: { games: 24, wins: 14, losses: 9, draws: 1 } }),
    );
    render(<AccountRoute token={TOKEN} />);

    await screen.findByTestId(accountTestid.randomRank);
    const heading = screen.getByRole("heading", { name: "This season" });
    const record = screen.getByTestId(accountTestid.overviewSeasonRecord);
    expect(heading.nextElementSibling).toBe(record);
    expect(record).toHaveTextContent("Constructed: 14–9–1");
    expect(screen.queryByTestId(accountTestid.overviewRandomSeasonRecord)).toBeNull();
  });

  it("R3957000 Overview's 'This season' heading is kept when only All random has season games", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockImplementation(async (_token, ladder = "constructed") =>
      ladder === "random"
        ? rankBody({ ladder: "random", record: { games: 3, wins: 3, losses: 0, draws: 0 } })
        : rankBody({ record: { games: 0, wins: 0, losses: 0, draws: 0 } }),
    );
    render(<AccountRoute token={TOKEN} />);

    await screen.findByTestId(accountTestid.randomRank);
    const heading = screen.getByRole("heading", { name: "This season" });
    const record = screen.getByTestId(accountTestid.overviewRandomSeasonRecord);
    expect(heading.nextElementSibling).toBe(record);
    expect(record).toHaveTextContent("All random: 3–0–0");
    expect(screen.queryByTestId(accountTestid.overviewSeasonRecord)).toBeNull();
  });

  it("R3733000 a failed ranked read (amending R2255000 and R2778000) leaves no rank, season record, badges or Rank heading, and Overview's All time alone", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    vi.mocked(getOwnRank).mockRejectedValue(new Error("the ladder is down"));
    render(<AccountRoute token={TOKEN} />);

    expect(await screen.findByTestId(accountTestid.record)).toHaveTextContent("7–2–1");
    // R2778000: one read per ladder, both failed.
    expect(getOwnRank).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(accountTestid.rank)).toBeNull();
    expect(screen.queryByTestId(accountTestid.randomRank)).toBeNull();
    expect(screen.queryByTestId(accountTestid.badges)).toBeNull();
    expect(screen.queryByTestId(accountTestid.seasonRecord)).toBeNull();
    expect(screen.queryByTestId(accountTestid.overviewSeasonRecord)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Rank" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "This season" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "Constructed" })).toBeNull();
    // R3733000: the Record heading is Overview's "All time", the figures the same.
    expect(screen.getByRole("heading", { name: "All time" })).toBeInTheDocument();
    expect(screen.getByTestId(accountTestid.winRate)).toHaveTextContent("70%");
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

// R1435: the username, from the gate's read of the account, with its change field or its cooldown.
describe("R1435 the username on the account page", () => {
  /** The preview's debounce plus a stubbed round trip, retried against the DOM, never slept. */
  const PREVIEW = { timeout: 3_000 } as const;

  function activeMe(username: OwnUsername): MeResponse {
    return {
      profile: { id: "p1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      email: "player1@example.com",
      username,
    };
  }

  it("R1435 the change field says 'Max is taken, so you'd be Max#3' for a tagged preview and 'You'd be Max' for an untagged one", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    let taken = true;
    vi.mocked(previewUsername).mockImplementation((_token, name) =>
      Promise.resolve(
        taken
          ? { ok: true as const, base: name, username: `${name}#3`, tagged: true }
          : { ok: true as const, base: name, username: name, tagged: false },
      ),
    );
    vi.mocked(saveUsername).mockResolvedValue({ name: "Max", nextChangeAt: Date.now() + 86_400_000, promptOwed: false });
    render(<AccountRoute token={TOKEN} me={activeMe({ name: "Player#7", nextChangeAt: null, promptOwed: false })} />);
    openSection("security");

    expect(screen.getByTestId("account-username").textContent).toBe("Player#7");
    expect(screen.queryByTestId("account-username-cooldown")).toBeNull();

    const input = screen.getByTestId(usernameTestid.input);
    await userEvent.type(input, "Max");
    await waitFor(() => {
      expect(screen.getByTestId(usernameTestid.preview).textContent).toBe("Max is taken, so you'd be Max#3");
    }, PREVIEW);

    taken = false;
    await userEvent.clear(input);
    expect(screen.queryByTestId(usernameTestid.preview), "an empty box shows no preview").toBeNull();
    await userEvent.type(input, "Max");
    await waitFor(() => {
      expect(screen.getByTestId(usernameTestid.preview).textContent).toBe("You'd be Max");
    }, PREVIEW);

    await userEvent.click(screen.getByTestId(usernameTestid.save));
    await waitFor(() => {
      expect(announceAccountChange, "the gate reads the account again").toHaveBeenCalled();
    });
    expect(saveUsername).toHaveBeenCalledWith(TOKEN, "Max");
  });

  it("R1435 during the cooldown says when the next change is allowed, and offers no field", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    const next = Date.now() + 3_600_000;
    render(<AccountRoute token={TOKEN} me={activeMe({ name: "Max#3", nextChangeAt: next, promptOwed: false })} />);
    openSection("security");

    expect(screen.getByTestId("account-username").textContent).toBe("Max#3");
    expect(screen.getByTestId("account-username-cooldown")).toHaveTextContent(
      `You can change your username again on ${formatDateTime(next, { dateStyle: "medium", timeStyle: "short" })}`,
    );
    expect(screen.queryByTestId(usernameTestid.input)).toBeNull();
  });

  it("R10222006 a player of the Jlore Studios login finds no field here, since the name is changed there", () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} me={activeMe({ name: "Max @max_g", nextChangeAt: null, promptOwed: false })} />);
    openSection("security");

    expect(screen.getByTestId("account-username").textContent).toBe("Max @max_g");
    expect(screen.queryByTestId(usernameTestid.input)).toBeNull();
  });

  it("R1435 a cooldown that has run out offers the field again", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    render(<AccountRoute token={TOKEN} me={activeMe({ name: "Max#3", nextChangeAt: Date.now() - 1_000, promptOwed: false })} />);
    openSection("security");

    expect(screen.queryByTestId("account-username-cooldown")).toBeNull();
    expect(screen.getByTestId(usernameTestid.input)).toBeInTheDocument();
  });

  it("R1435 a cooldown that runs out while the page is open offers the field again", async () => {
    vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"] });
    try {
      vi.mocked(getProfile).mockResolvedValue(profileBody());
      render(<AccountRoute token={TOKEN} me={activeMe({ name: "Max#3", nextChangeAt: Date.now() + 2_000, promptOwed: false })} />);
      openSection("security");
      expect(screen.getByTestId("account-username-cooldown")).toBeInTheDocument();

      act(() => {
        vi.advanceTimersByTime(3_000);
      });
      expect(screen.queryByTestId("account-username-cooldown")).toBeNull();
      expect(screen.getByTestId(usernameTestid.input)).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("R1435 a pending account sees its username, and no field: the preview and the save are for active accounts", async () => {
    render(
      <AccountRoute
        token={TOKEN}
        me={{
          profile: { id: "p1", status: "pending" },
          needsInviteCode: true,
          emailVerified: true,
          currentMatchId: null,
          email: "player1@example.com",
          username: { name: "Player#7", nextChangeAt: null, promptOwed: false },
        }}
      />,
    );
    openSection("security");

    expect(screen.getByTestId("account-username").textContent).toBe("Player#7");
    expect(screen.queryByTestId(usernameTestid.input)).toBeNull();
  });
});

// R1300000: every signed-in account can reveal its own account secret ID (its profile id), hidden
// until asked for, and a dev account, by the server's word alone, gets the Dev tools.
describe("R1300000 the account secret ID, and no Dev tools here", () => {
  const ID = "d0000000-0000-4000-8000-000000001300";

  function me(isDev?: boolean): MeResponse {
    return {
      profile: { id: ID, status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      email: "dev@example.com",
      username: { name: "Dev#1", nextChangeAt: null, promptOwed: false },
      ...(isDev === undefined ? {} : { isDev }),
    };
  }

  function stubClipboard(writeText: (text: string) => Promise<void>): void {
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
  }

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(navigator, "clipboard");
  });

  it("R3156000 carries no Dev tools, a dev account's or anyone's: the front screen's Dev button has them", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody({ id: ID }));
    for (const isDev of [true, false, undefined]) {
      const view = render(<AccountRoute token={TOKEN} me={me(isDev)} />);
      openSection("security");
      expect(screen.queryByTestId(devToolsTestid.panel), `isDev ${String(isDev)}`).toBeNull();
      expect(screen.queryByText("Dev tools"), `isDev ${String(isDev)}`).toBeNull();
      view.unmount();
    }
  });

  it("keeps the account secret ID hidden until asked", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody({ id: ID }));
    render(<AccountRoute token={TOKEN} me={me()} />);
    openSection("security");

    expect(screen.queryByTestId(accountTestid.secretId)).toBeNull();
    expect(screen.getByTestId(accountTestid.screen).textContent).not.toContain(ID);
    await userEvent.click(screen.getByTestId(accountTestid.secretIdShow));
    expect(screen.getByTestId(accountTestid.secretId).textContent).toBe(ID);
    expect(screen.queryByTestId(accountTestid.secretIdShow)).toBeNull();
  });

  it("copies the account secret ID", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody({ id: ID }));
    render(<AccountRoute token={TOKEN} me={me()} />);
    openSection("security");
    await userEvent.click(screen.getByTestId(accountTestid.secretIdShow));

    // Stubbed after user-event's clicks, which install a clipboard of their own.
    const writeText = vi.fn(async () => {});
    stubClipboard(writeText);
    const copy = screen.getByTestId(accountTestid.secretIdCopy);
    expect(copy).toHaveTextContent("Copy");
    await act(async () => {
      fireEvent.click(copy);
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(copy).toHaveTextContent("Copied");
    });
    expect(writeText).toHaveBeenCalledWith(ID);
  });

  it("#8814 the secret ID's Copy reads Copied, then its own label again, and Copied on a second press", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody({ id: ID }));
    render(<AccountRoute token={TOKEN} me={me()} />);
    openSection("security");
    await userEvent.click(screen.getByTestId(accountTestid.secretIdShow));
    const copy = screen.getByTestId(accountTestid.secretIdCopy);
    vi.useFakeTimers();

    // A refused copy says nothing: the ID is on screen.
    stubClipboard(() => Promise.reject(new Error("denied")));
    const before = screen.getByTestId(accountTestid.screen).textContent;
    fireEvent.click(copy);
    await settle({ advance: 0 });
    expect(copy.textContent).toBe("Copy");
    expect(screen.getByTestId(accountTestid.screen).textContent).toBe(before);

    stubClipboard(async () => {});
    for (let press = 1; press <= 2; press += 1) {
      fireEvent.click(copy);
      await settle({ advance: 0 });
      expect(copy.textContent).toBe("Copied");
      await settle({ advance: COPIED_MS });
      expect(copy.textContent).toBe("Copy");
    }
  });
});

// L08: "Delete my account" asks first, deletes at the server (`DELETE /api/account`, 204), and only
// then forgets the session on this device.
describe("deleting the account", () => {
  function answer(status: number, body?: unknown) {
    return vi.fn((_url: string, _init?: RequestInit) =>
      Promise.resolve({
        ok: status >= 200 && status < 300,
        status,
        text: () => Promise.resolve(body === undefined ? "" : JSON.stringify(body)),
      } as unknown as Response),
    );
  }

  it("asks for DELETE before it sends anything, then deletes at the server and signs this device out", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    // The URL first: the stubbed location below is a copy, which reads the search as it is now.
    window.history.replaceState(null, "", accountSectionPath("delete"));
    const fetchMock = answer(204);
    vi.stubGlobal("fetch", fetchMock);
    const assign = vi.fn();
    vi.stubGlobal("location", { ...window.location, assign });
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    try {
      render(<AccountRoute token={TOKEN} />);
      await screen.findByTestId("account-delete");
      await userEvent.click(screen.getByTestId("account-delete"));

      // R3221000: the question is an alertdialog, its Cancel first and holding the focus, the deletion last.
      const dialog = screen.getByRole("alertdialog", { name: "Delete your account?" });
      expect(dialog).toBe(screen.getByTestId(accountTestid.deleteDialog));
      expect(dialog).toHaveAccessibleDescription(
        "This deletes your account for good and signs this device out. You can't undo it.",
      );
      const cancel = screen.getByTestId("account-delete-cancel");
      expect(cancel).toHaveFocus();
      const confirm = screen.getByTestId("account-delete-confirm");
      expect(cancel.compareDocumentPosition(confirm) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(confirm, "#3219: deleting the account is the danger role").toHaveClass("button-danger");
      expect(confirm, "nothing typed yet").toBeDisabled();
      await userEvent.type(screen.getByTestId("account-delete-input"), "delet");
      expect(confirm).toBeDisabled();
      await userEvent.type(screen.getByTestId("account-delete-input"), "e");
      expect(confirm).toBeEnabled();
      expect(fetchMock, "asking sends nothing").not.toHaveBeenCalled();

      await userEvent.click(confirm);
      await waitFor(() => {
        expect(assign).toHaveBeenCalledWith("/");
      });
      expect(fetchMock).toHaveBeenCalledTimes(1);
      const [url, init] = fetchMock.mock.calls[0] ?? [];
      expect(String(url)).toMatch(/\/api\/account$/);
      expect(init?.method).toBe("DELETE");
      expect((init?.headers as Record<string, string>).authorization).toBe(`Bearer ${TOKEN}`);
      expect(readSession(), "this device forgot the session").toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("keeps the session and says why when the server refuses", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    window.history.replaceState(null, "", accountSectionPath("delete"));
    vi.stubGlobal("fetch", answer(503, { error: { code: "unavailable", message: "Try again in a minute." } }));
    const assign = vi.fn();
    vi.stubGlobal("location", { ...window.location, assign });
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    try {
      render(<AccountRoute token={TOKEN} />);
      await screen.findByTestId("account-delete");
      await userEvent.click(screen.getByTestId("account-delete"));
      await userEvent.type(screen.getByTestId("account-delete-input"), "DELETE");
      await userEvent.click(screen.getByTestId("account-delete-confirm"));

      expect(await screen.findByTestId("account-delete-error")).toHaveTextContent("Try again in a minute.");
      expect(assign).not.toHaveBeenCalled();
      expect(readSession()).not.toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("can be called off", async () => {
    render(
      <AccountRoute
        token={TOKEN}
        me={{
          profile: { id: "p1", status: "pending" },
          needsInviteCode: true,
          emailVerified: true,
          currentMatchId: null,
          email: "player1@example.com",
        }}
      />,
    );
    openSection("delete");
    await userEvent.click(screen.getByTestId("account-delete"));
    await userEvent.click(screen.getByTestId("account-delete-cancel"));
    expect(screen.queryByTestId("account-delete-input")).toBeNull();
    expect(screen.getByTestId("account-delete")).toBeInTheDocument();

    // R3221000: Escape answers Cancel too, and the focus goes back to the button that asked.
    await userEvent.click(screen.getByTestId("account-delete"));
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId(accountTestid.deleteDialog)).toBeNull();
    expect(screen.getByTestId("account-delete")).toHaveFocus();
  });
});

// R1580000: packs, pity, tokens and cosmetic packs live on `/shop` (shop.test.tsx), which this screen
// does not link (R1646000).
describe("R1580000 the account screen keeps account things", () => {
  function me(over: { isDev?: boolean; status?: MeResponse["profile"]["status"] } = {}): MeResponse {
    return {
      profile: { id: "p1", status: over.status ?? "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      email: "player1@example.com",
      username: { name: "Max#3", nextChangeAt: null, promptOwed: false },
      ...(over.isDev === undefined ? {} : { isDev: over.isDev }),
    };
  }

  it("R1580000 R1646000 offers no packs, pack opening or pity, and no link to the Shop", async () => {
    for (const isDev of [true, false]) {
      vi.mocked(getProfile).mockResolvedValue(profileBody());
      const { container, unmount } = render(<AccountRoute token={TOKEN} me={me({ isDev })} />);
      await screen.findByTestId(accountTestid.record);
      expect(container.querySelector('a[href="/shop"]'), `isDev ${String(isDev)}`).toBeNull();
      expect(container.querySelector('[data-testid="account-packs-toggle"]')).toBeNull();
      expect(screen.queryByRole("button", { name: "Card packs" })).toBeNull();
      for (const testid of [
        packTestid.panel,
        shopTestid.panel,
        shopTestid.tokenPanel,
        shopTestid.packsPanel,
      ]) {
        expect(screen.queryByTestId(testid), testid).toBeNull();
      }
      expect(container.querySelector('[data-testid^="packs-pity"]')).toBeNull();
      unmount();
    }
    expect(getPacks).not.toHaveBeenCalled();
    expect(getWallet).not.toHaveBeenCalled();
    expect(getTokens).not.toHaveBeenCalled();
    expect(getCosmeticPacks).not.toHaveBeenCalled();
  });

  it("R1579000 the account screen offers no cosmetic selection", async () => {
    vi.mocked(getProfile).mockResolvedValue(profileBody());
    const { container } = render(<AccountRoute token={TOKEN} me={me({ isDev: true })} />);

    await screen.findByTestId(accountTestid.record);
    expect(container.querySelector('[data-testid^="setting-cosmetic-"]')).toBeNull();
    expect(container.querySelector('[data-testid^="collection-equip-"]')).toBeNull();
    expect(screen.queryAllByRole("combobox", { name: /^(Foil|Finish|Border|Playmat|Backdrop|Card back)$/u })).toEqual([]);
  });
});
