// `/leaderboard`: Jlorious first, then the tiers, then the Raisins — and never a rating, nor a
// profile id (R1436).

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { getLeaderboard, keptPaths, type LeaderboardResponse } from "../net/api.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { rememberRead } from "../net/readCache.ts";
import { emptyStateTestid } from "../empty/EmptyState.tsx";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { expectEmptyState } from "../test/empty.ts";
import { bodyless, expectLoadFailed } from "../test/failed.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { faceTestid } from "../profile/ProfileFace.tsx";
import LeaderboardRoute, { leaderboardTestid } from "./leaderboard.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getLeaderboard: vi.fn() };
});

const TOKEN = "token-1";

/** Profile ids as the server sends them: keys, never shown (R1436). */
const ID_MAX = "3f6b1c2e-9a4d-4e8f-b1a2-5c6d7e8f9a0b";
const ID_ME = "a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d";
const ID_LENA = "9e8d7c6b-5a4f-4e3d-2c1b-0a9f8e7d6c5b";

function board(over: Partial<LeaderboardResponse> = {}): LeaderboardResponse {
  return {
    season: "v0.2",
    ladder: "constructed",
    jlorious: [
      { position: 1, profileId: ID_MAX, username: "Max", you: false },
      { position: 2, profileId: ID_ME, username: "محمد#2", you: true },
    ],
    tiers: [
      { tier: "mythic", count: 0, players: [] },
      { tier: "golden", count: 1, players: [{ profileId: ID_LENA, username: "Lena#7", division: 1, pips: 2, you: false }] },
      { tier: "large", count: 0, players: [] },
      { tier: "normal", count: 0, players: [] },
      { tier: "rotten", count: 0, players: [] },
    ],
    raisins: 3,
    you: { tier: "jlorious", position: 2 },
    ...over,
  };
}

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

/** What each row of a list says, cell by cell (#8997). A figure part after the first starts with its "·". */
function cellsOf(list: HTMLElement): { place: string; name: string; you: string; figure: string[] }[] {
  return within(list)
    .getAllByRole("listitem")
    .map((row) => ({
      place: row.querySelector(".ladder-row__place")?.textContent ?? "",
      name: row.querySelector(".ladder-row__name")?.textContent ?? "",
      you: row.querySelector(".ladder-row__you")?.textContent ?? "",
      figure: [...row.querySelectorAll(".ladder-row__part")].map((part) => part.textContent),
    }));
}

describe("the leaderboard screen", () => {
  it("R2778000 opens on Constructed, switches to All random and back, each ladder read and named in the address", async () => {
    window.history.replaceState(null, "", "/leaderboard");
    vi.mocked(getLeaderboard).mockImplementation(async (_token, ladder = "constructed") =>
      ladder === "random"
        ? board({ ladder: "random", jlorious: [], raisins: 9, you: { tier: "raisin", placementsPlayed: 1, placementGames: 5 } })
        : board(),
    );
    render(<LeaderboardRoute token={TOKEN} />);

    const group = await screen.findByTestId(leaderboardTestid.ladder);
    const constructed = within(group).getByRole("button", { name: "Constructed" });
    const random = within(group).getByRole("button", { name: "All random" });
    expect(constructed).toHaveAttribute("aria-pressed", "true");
    expect(random).toHaveAttribute("aria-pressed", "false");
    expect(await screen.findByTestId("leaderboard-jlorious")).toHaveTextContent("Max");
    expect(vi.mocked(getLeaderboard)).toHaveBeenLastCalledWith(TOKEN, "constructed");

    fireEvent.click(random);
    expect(random).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByTestId("leaderboard-raisins")).toHaveTextContent("9 players");
    expect(screen.queryByTestId("leaderboard-jlorious")).toBeNull();
    expect(vi.mocked(getLeaderboard)).toHaveBeenLastCalledWith(TOKEN, "random");
    expect(window.location.search).toBe("?ladder=random");

    fireEvent.click(constructed);
    expect(await screen.findByTestId("leaderboard-jlorious")).toHaveTextContent("Max");
    expect(window.location.search).toBe("");
  });

  it("R2778000 an address with ?ladder=random opens on All random", async () => {
    window.history.replaceState(null, "", "/leaderboard?ladder=random");
    vi.mocked(getLeaderboard).mockResolvedValue(board({ ladder: "random" }));
    render(<LeaderboardRoute token={TOKEN} />);

    const group = await screen.findByTestId(leaderboardTestid.ladder);
    expect(within(group).getByRole("button", { name: "All random" })).toHaveAttribute("aria-pressed", "true");
    await screen.findByTestId("leaderboard-season");
    expect(vi.mocked(getLeaderboard)).toHaveBeenCalledWith(TOKEN, "random");
    window.history.replaceState(null, "", "/leaderboard");
  });

  it("R3223000 the screen has one visible h1, the PageTitle", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board());
    render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId("leaderboard-jlorious")).toHaveTextContent("Max");
    expectOnePageTitle("Leaderboard");
    expect(screen.getAllByRole("heading", { level: 2 }).length).toBeGreaterThan(0);
  });

  it("lists Jlorious by position, the tiers with their counts, and the Raisins", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board());
    render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId("leaderboard-season")).toHaveTextContent("Season v0.2");
    const jlorious = screen.getByTestId("leaderboard-jlorious");
    expect(cellsOf(jlorious)).toEqual([
      { place: "#1", name: "Max", you: "", figure: [] },
      { place: "#2", name: "محمد#2", you: "(you)", figure: [] },
    ]);
    const tiers = screen.getAllByTestId("leaderboard-tier");
    expect(tiers).toHaveLength(5);
    expect(tiers[1]?.textContent).toMatch(/Golden Grape \(1\)/);
    expect(cellsOf(tiers[1] as HTMLElement)).toEqual([{ place: "", name: "Lena#7", you: "", figure: ["Division I", "·2 pips"] }]);
    expect(screen.getByTestId("leaderboard-raisins")).toHaveTextContent("3 players are still playing placements.");
    expect(screen.getByTestId("leaderboard-you")).toHaveTextContent("You're Jlorious");
  });

  it("#8997 a Jlorious row shows its place once, and a tier row its crest, name, division and pips in their cells", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board());
    render(<LeaderboardRoute token={TOKEN} />);

    const jlorious = await screen.findByTestId(leaderboardTestid.jlorious);
    for (const [at, row] of within(jlorious).getAllByRole("listitem").entries()) {
      // The place is the crest's own, and nothing else in the row writes it: the list draws no number.
      expect(row.textContent.split(`#${String(at + 1)}`)[0]).toBe("");
      expect(row.querySelector(".ladder-row__place")?.querySelector("[role='img']")).not.toBeNull();
      expect(row.querySelector(".ladder-row__figure")).toBeNull();
    }
    expect(within(jlorious).getAllByText("#1")).toHaveLength(1);
    expect(jlorious).toHaveClass("ladder", "ladder--jlorious");

    const golden = screen.getAllByTestId(leaderboardTestid.tier)[1] as HTMLElement;
    const [row] = within(golden).getAllByRole("listitem");
    expect(row?.parentElement).toHaveClass("ladder", "ladder--tier");
    expect(within(row?.querySelector(".ladder-row__place") as HTMLElement).getByRole("img", { name: "Golden Grape I" })).toBeInTheDocument();
    expect(cellsOf(golden)).toEqual([{ place: "", name: "Lena#7", you: "", figure: ["Division I", "·2 pips"] }]);
  });

  it("#6844 writes the tier count, the pips and the placements count in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      vi.mocked(getLeaderboard).mockResolvedValue(board({ raisins: 1 }));
      render(<LeaderboardRoute token={TOKEN} />);
      expect(await screen.findByTestId("leaderboard-season")).toHaveTextContent("Season v0.2");
      const tiers = screen.getAllByTestId("leaderboard-tier");
      expect(tiers[1]?.textContent).toMatch(new RegExp(`Golden Grape \\(${arabicDigits(1)}\\)`, "u"));
      expect(cellsOf(tiers[1] as HTMLElement)).toEqual([
        { place: "", name: "Lena#7", you: "", figure: ["Division I", `·${arabicDigits(2)} pips`] },
      ]);
      expect(screen.getByTestId("leaderboard-raisins")).toHaveTextContent(`${arabicDigits(1)} player is still playing placements.`);
    } finally {
      restore();
    }
  });

  it("groups the placements count of a thousand or more", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board({ raisins: 1200 }));
    render(<LeaderboardRoute token={TOKEN} />);
    expect(await screen.findByTestId("leaderboard-raisins")).toHaveTextContent(`${formatNumber(1200)} players are still playing placements.`);
  });

  it("R1436 shows every player by username, isolated, and no profile id nor any slice of one", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board());
    const { container } = render(<LeaderboardRoute token={TOKEN} />);

    const jlorious = await screen.findByTestId("leaderboard-jlorious");
    const names = [...container.querySelectorAll("bdi.username")].map((name) => name.getAttribute("title"));
    expect(names).toEqual(["Max", "محمد#2", "Lena#7"]);
    expect(jlorious.querySelector("bdi.username .username__tag")?.textContent).toBe("#2");

    const text = container.textContent;
    for (const id of [ID_MAX, ID_ME, ID_LENA]) {
      expect(text).not.toContain(id);
      expect(text).not.toContain(id.slice(0, 8));
    }
  });

  it("says so when Jlorious is empty and nobody is placing", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(
      board({ jlorious: [], raisins: 0, you: { tier: "raisin", placementsPlayed: 1, placementGames: 5 } }),
    );
    render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByText(/no jlorious players yet/i)).toBeInTheDocument();
    expect(screen.getByTestId("leaderboard-raisins")).toHaveTextContent("Nobody is playing placements right now.");
    const you = screen.getByTestId("leaderboard-you");
    expect(you).toHaveTextContent("You're Raisin — play rated games to climb");
    expect(within(you).getByRole("img", { name: "Raisin · 1/5 placements" })).toBeInTheDocument();
  });

  it("R2108000 an empty Jlorious section and each empty tier draw the shared empty state, with no next step", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board({ jlorious: [] }));
    render(<LeaderboardRoute token={TOKEN} />);

    const panels = [expectEmptyState(await screen.findByText("No Jlorious players yet this season."))];
    const tiers = screen.getAllByTestId(leaderboardTestid.tier);
    const golden = tiers.find((tier) => tier.getAttribute("data-tier") === "golden") as HTMLElement;
    for (const tier of tiers.filter((each) => each !== golden)) panels.push(expectEmptyState(within(tier).getByText("Nobody here yet.")));
    expect(panels).toHaveLength(5);
    for (const panel of panels) expect(panel.querySelector("a, button")).toBeNull();
    expect(within(golden).queryByTestId(emptyStateTestid.root)).toBeNull();
  });

  it("#1650 draws a crest wherever the ladder shows a rank", async () => {
    vi.mocked(getLeaderboard).mockResolvedValue(board());
    render(<LeaderboardRoute token={TOKEN} />);

    const you = await screen.findByTestId(leaderboardTestid.you);
    expect(within(you).getByRole("img", { name: "Jlorious #2" })).toHaveAttribute("data-size", "large");

    const jlorious = screen.getByTestId(leaderboardTestid.jlorious);
    expect(within(jlorious).getByRole("img", { name: "Jlorious #1" })).toBeInTheDocument();
    expect(within(jlorious).getByRole("img", { name: "Jlorious #2" })).toBeInTheDocument();

    const tiers = screen.getAllByTestId(leaderboardTestid.tier);
    const golden = within(tiers[1] as HTMLElement);
    expect(golden.getByRole("img", { name: "Golden Grape" })).toBeInTheDocument();
    expect(golden.getByRole("img", { name: "Golden Grape I" })).toBeInTheDocument();
    for (const tier of tiers) {
      const name = tier.getAttribute("data-tier") ?? "";
      expect(within(tier).getAllByRole("img")[0]).toHaveAttribute("data-tier", name);
    }
  });

  it("relays a failed read instead of rendering an empty ladder", async () => {
    vi.mocked(getLeaderboard).mockRejectedValue(new Error("the server refused"));
    render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId("leaderboard-error")).toHaveTextContent("the server refused");
  });

  it("R7364000 a failed read says the ladder didn't load and why, the status on its quiet line", async () => {
    vi.mocked(getLeaderboard).mockRejectedValue(bodyless(404));
    render(<LeaderboardRoute token={TOKEN} />);

    const failed = expectLoadFailed(await screen.findByTestId(leaderboardTestid.error), "The ladder didn't load.");
    expect(failed).toHaveAttribute("role", "status");
    expect(within(failed).getByTestId(loadFailedTestid.reason)).toHaveTextContent("Something went wrong on our side. Try again in a moment.");
    expect(within(failed).getByTestId(loadFailedTestid.detail)).toHaveTextContent(/^Error 404$/);
    expect(within(failed).getByTestId(leaderboardTestid.retry)).toHaveTextContent("Try again");
  });

  it("#1568 a failed read offers Try again, which reads the ladder again and shows it", async () => {
    vi.mocked(getLeaderboard).mockRejectedValueOnce(new Error("the server refused")).mockResolvedValueOnce(board());
    render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId(leaderboardTestid.error)).toHaveTextContent("the server refused");
    expect(screen.getByTestId(leaderboardTestid.retry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(leaderboardTestid.retry));
    expect(screen.getByTestId(leaderboardTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(leaderboardTestid.loading), "rows");
    expect(screen.queryByTestId(leaderboardTestid.retry)).toBeNull();

    expect(await screen.findByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.2");
    expect(screen.queryByTestId(leaderboardTestid.loading)).toBeNull();
    expect(screen.queryByText("Loading the ladder…")).toBeNull();
    expect(getLeaderboard).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("#8767 a renewed token whose read succeeds clears the failed line", async () => {
    vi.mocked(getLeaderboard).mockRejectedValueOnce(new Error("the server refused")).mockResolvedValueOnce(board());
    const view = render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId(leaderboardTestid.error)).toHaveTextContent("the server refused");
    expect(screen.getByTestId(leaderboardTestid.retry)).toBeInTheDocument();

    view.rerender(<LeaderboardRoute token="token-2" />);

    expect(await screen.findByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.2");
    expect(screen.queryByTestId(leaderboardTestid.error)).toBeNull();
    expect(screen.queryByTestId(leaderboardTestid.retry)).toBeNull();
    expect(getLeaderboard).toHaveBeenLastCalledWith("token-2", "constructed");
  });

  it("#8767 a later read that fails behind a kept ladder draws it and clears the failed line", async () => {
    vi.mocked(getLeaderboard).mockRejectedValue(new Error("the server refused"));
    const view = render(<LeaderboardRoute token={TOKEN} />);

    expect(await screen.findByTestId(leaderboardTestid.error)).toHaveTextContent("the server refused");
    expect(screen.getByTestId(leaderboardTestid.retry)).toBeInTheDocument();

    rememberRead("token-2", keptPaths.leaderboard, board({ season: "v0.1" }));
    view.rerender(<LeaderboardRoute token="token-2" />);

    expect(await screen.findByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.1");
    expect(screen.queryByTestId(leaderboardTestid.error)).toBeNull();
    expect(screen.queryByTestId(leaderboardTestid.retry)).toBeNull();
    expect(getLeaderboard).toHaveBeenLastCalledWith("token-2", "constructed");
  });
});

describe("R2125000 the ladder opens on its last answer", () => {
  /** Lets a settled read's `then` run inside React's `act`. */
  async function flush(): Promise<void> {
    await act(async () => {
      await new Promise((resolve) => {
        setTimeout(resolve, 0);
      });
    });
  }

  it("R2125000 a kept ladder shows at once, without the loading state, then the read's answer", async () => {
    rememberRead(TOKEN, keptPaths.leaderboard, board({ season: "v0.1" }));
    let answer: (value: LeaderboardResponse) => void = () => undefined;
    vi.mocked(getLeaderboard).mockReturnValue(
      new Promise<LeaderboardResponse>((resolve) => {
        answer = resolve;
      }),
    );
    render(<LeaderboardRoute token={TOKEN} />);

    expect(screen.getByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.1");
    expect(screen.queryByTestId(leaderboardTestid.loading)).toBeNull();
    expect(getLeaderboard).toHaveBeenCalledTimes(1);

    await act(async () => {
      answer(board({ season: "v0.2" }));
      await Promise.resolve();
    });

    expect(screen.getByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.2");
    expect(screen.queryByTestId(leaderboardTestid.loading)).toBeNull();
  });

  it("R2125000 a failed read behind a kept ladder keeps it and shows nothing", async () => {
    rememberRead(TOKEN, keptPaths.leaderboard, board({ season: "v0.1" }));
    vi.mocked(getLeaderboard).mockRejectedValue(new Error("the server refused"));
    render(<LeaderboardRoute token={TOKEN} />);

    await flush();

    expect(getLeaderboard).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(leaderboardTestid.season)).toHaveTextContent("Season v0.1");
    expect(screen.queryByTestId(leaderboardTestid.error)).toBeNull();
    expect(screen.queryByTestId(leaderboardTestid.retry)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("R2125000 another account's kept ladder is never shown", () => {
    rememberRead("token-other", keptPaths.leaderboard, board({ season: "v0.1" }));
    vi.mocked(getLeaderboard).mockReturnValue(new Promise<LeaderboardResponse>(() => undefined));
    render(<LeaderboardRoute token={TOKEN} />);

    expect(screen.getByTestId(leaderboardTestid.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(leaderboardTestid.season)).toBeNull();
  });
});

describe("R10039002 the players' pictures", () => {
  it("R10039002 every player's row shows their picture before the name, and a bot token's row none", async () => {
    const worn = { picture: "picture-void", frame: "frame-ink" };
    const bot = { position: 3, profileId: "t-1", username: "Botty", you: false, automated: true, ownerUsername: "Max" };
    const base = board();
    const jlorious = base.jlorious.map((row, at) => (at === 0 ? { ...row, face: worn } : row));
    vi.mocked(getLeaderboard).mockResolvedValue(board({ jlorious: [...jlorious, bot] }));
    render(<LeaderboardRoute token={TOKEN} />);
    const rows = within(await screen.findByTestId(leaderboardTestid.jlorious)).getAllByRole("listitem");
    const picture = (row: HTMLElement): string | null => within(row).queryByTestId(faceTestid)?.getAttribute("data-picture") ?? null;
    expect(rows.map(picture)).toEqual(["picture-void", "picture-standard", null]);
    const tier = screen.getAllByTestId(leaderboardTestid.tier).find((section) => section.getAttribute("data-tier") === "golden");
    expect(tier === undefined ? null : picture(tier)).toBe("picture-standard");
  });
});
