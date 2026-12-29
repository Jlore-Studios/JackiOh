// R3733000 (#3733): `/account` is a profile header over a settings list, six sections each at its own
// `?section=` URL. The list is the old screen's every field and action, regrouped: one test lists them.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { automatedTestid } from "../bots/testids.ts";
import { dailyTestid } from "../daily/testids.ts";
import { holdLinkResult, LINK_RESULT_STORAGE_KEY } from "../auth/redirect.ts";
import { formatDateTime } from "../i18n/i18n.ts";
import {
  getOwnRank,
  getProfile,
  getReplays,
  putProfileFace,
  type MeResponse,
  type OnlineReplayListing,
  type OwnRankResponse,
} from "../net/api.ts";
import { getDailySettings } from "../net/daily.ts";
import { facePickerPath, navigate, paths } from "../net/navigate.ts";
import { SESSION_STORAGE_KEY } from "../net/session.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { COPIED_MS } from "../net/useCopied.ts";
import { settle } from "../test/settle.ts";
import { dialogTestid } from "../game/Dialog.tsx";
import { facePickerTestid } from "../profile/FacePicker.tsx";
import { faceTestid } from "../profile/ProfileFace.tsx";
import AccountRoute, { accountTestid } from "./account.tsx";
import {
  ACCOUNT_HISTORY_ROWS,
  ACCOUNT_SECTIONS,
  PENDING_ACCOUNT_SECTIONS,
  accountSectionOf,
  accountSectionPath,
  type AccountSection,
} from "./accountSections.ts";
import { opponentName } from "./replayWords.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getProfile: vi.fn(), getOwnRank: vi.fn(), getReplays: vi.fn(), putProfileFace: vi.fn() };
});

vi.mock("../net/daily.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/daily.ts")>();
  return { ...actual, getDailySettings: vi.fn(), putDailySettings: vi.fn() };
});

const TOKEN = "token-1";
const MADE_AT = Date.UTC(2026, 9, 5, 12);

const ME: MeResponse = {
  profile: { id: "p1", status: "active" },
  needsInviteCode: false,
  emailVerified: true,
  currentMatchId: null,
  email: "player1@example.com",
  username: { name: "Max#3", nextChangeAt: null, promptOwed: false },
};

const PENDING_ME: MeResponse = { ...ME, profile: { id: "p1", status: "pending" }, needsInviteCode: true };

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

function game(matchId: string, over: Partial<OnlineReplayListing> = {}): OnlineReplayListing {
  return {
    matchId,
    mode: "bo1",
    endedAt: Date.UTC(2026, 10, 1, 18),
    seat: "p1",
    result: "win",
    turns: 7,
    steps: 40,
    portraits: { p1: "gary", p2: "timmy" },
    opponent: { profileId: "p2", username: "Grape#12" },
    ...over,
  };
}

/** Shows the screen at a URL, as a link or a reload reaches it. */
function openAt(section: AccountSection | null, me: MeResponse | undefined = ME): void {
  window.history.replaceState(null, "", section === null ? "/account" : accountSectionPath(section));
  render(<AccountRoute token={TOKEN} me={me} />);
}

beforeEach(() => {
  vi.mocked(getProfile).mockResolvedValue({
    id: "p1",
    email: "player1@example.com",
    status: "active",
    record: { wins: 7, losses: 2, draws: 1 },
    winRate: 0.7,
    createdAt: MADE_AT,
  });
  vi.mocked(getOwnRank).mockResolvedValue(rankBody());
  vi.mocked(getReplays).mockResolvedValue({ replays: [game("m1")], nextBefore: null });
  vi.mocked(getDailySettings).mockResolvedValue({ emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.history.replaceState(null, "", "/");
  window.sessionStorage.removeItem(LINK_RESULT_STORAGE_KEY);
  window.localStorage.removeItem(SESSION_STORAGE_KEY);
  Reflect.deleteProperty(navigator, "clipboard");
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});

describe("R3733000 the account screen's sections", () => {
  it("R3733000 every field and action of the old screen is in its section", async () => {
    vi.stubEnv("VITE_SUPABASE_URL", "https://project.supabase.co");
    vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", "sb_publishable_test");
    vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new Error("no provider"))));
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));

    /** The old screen's ids, each in the section the issue lists it under. */
    const where: readonly { section: AccountSection; testid: string }[] = [
      { section: "overview", testid: accountTestid.email },
      { section: "overview", testid: accountTestid.status },
      { section: "overview", testid: accountTestid.record },
      { section: "overview", testid: accountTestid.winRate },
      { section: "overview", testid: accountTestid.badges },
      { section: "overview", testid: accountTestid.randomBadges },
      { section: "overview", testid: accountTestid.leaderboard },
      { section: "history", testid: accountTestid.historyRow("m1") },
      { section: "security", testid: accountTestid.username },
      { section: "security", testid: accountTestid.secretIdShow },
      { section: "security", testid: "settings-email" },
      { section: "security", testid: "account-two-step" },
      { section: "security", testid: accountTestid.changePassword },
      { section: "notifications", testid: dailyTestid.settings },
      { section: "privacy", testid: accountTestid.privacyPolicy },
      { section: "privacy", testid: accountTestid.watchRules },
      { section: "delete", testid: accountTestid.deleteStart },
    ];
    for (const section of ACCOUNT_SECTIONS) {
      openAt(section);
      const panel = await screen.findByTestId(accountTestid.section);
      for (const row of where.filter((one) => one.section === section)) {
        expect(await within(panel).findByTestId(row.testid), `${section}: ${row.testid}`).toBeInTheDocument();
      }
      // Sign out is at the foot of the list, whichever section is open.
      expect(screen.getByTestId(accountTestid.signOut)).toBeInTheDocument();
      expect(screen.getByTestId(accountTestid.list).lastElementChild).toContainElement(screen.getByTestId(accountTestid.signOut));
      cleanup();
    }
  });

  it("R3733000 each section opens by its URL and an unknown one shows Overview", async () => {
    for (const section of ACCOUNT_SECTIONS) {
      openAt(section);
      const item = await screen.findByTestId(accountTestid.listItem(section));
      expect(item, section).toHaveAttribute("aria-current", "page");
      expect(item).toHaveAttribute("href", `/account?section=${section}`);
      // Notifications holds `/daily`'s own panel, a region of the same name inside the section's.
      expect(screen.getAllByRole("region", { name: item.textContent ?? "" }).length).toBeGreaterThan(0);
      expect(screen.getByTestId(accountTestid.screen).querySelector(".account-layout")).toHaveAttribute("data-open", "section");
      cleanup();
    }
    expect(accountSectionOf("?section=nope")).toBeNull();
    window.history.replaceState(null, "", "/account?section=nope");
    render(<AccountRoute token={TOKEN} me={ME} />);
    expect(await screen.findByTestId(accountTestid.listItem("overview"))).toHaveAttribute("aria-current", "page");
    expect(await screen.findByTestId(accountTestid.email)).toBeInTheDocument();
  });

  it("R3733000 the list shows alone at /account, and a list item pushes a history entry so Back returns to the list", async () => {
    openAt(null);
    const layout = (await screen.findByTestId(accountTestid.screen)).querySelector(".account-layout");
    expect(layout).toHaveAttribute("data-open", "list");

    await userEvent.click(screen.getByTestId(accountTestid.listItem("history")));
    expect(window.location.search).toBe("?section=history");
    expect(layout).toHaveAttribute("data-open", "section");
    expect(screen.getByTestId(accountTestid.listItem("history"))).toHaveAttribute("aria-current", "page");

    act(() => {
      window.history.back();
    });
    await waitFor(() => {
      expect(layout).toHaveAttribute("data-open", "list");
    });
    expect(window.location.search).toBe("");
  });

  it("R3733000 a section's own back link, for a deep link, goes to the list", async () => {
    openAt("security");
    await userEvent.click(await screen.findByTestId(accountTestid.sectionBack));
    expect(window.location.search).toBe("");
    expect(screen.getByTestId(accountTestid.screen).querySelector(".account-layout")).toHaveAttribute("data-open", "list");
  });

  it("R3733000 a waiting provider link opens Sign-in & security, and Back from there is not trapped", async () => {
    holdLinkResult("linked");
    window.history.replaceState(null, "", "/account");
    render(<AccountRoute token={TOKEN} me={ME} />);

    await waitFor(() => {
      expect(window.location.search).toBe("?section=security");
    });
    expect(await screen.findByTestId(accountTestid.listItem("security"))).toHaveAttribute("aria-current", "page");
    expect(screen.getByTestId(accountTestid.username)).toBeInTheDocument();

    await userEvent.click(screen.getByTestId(accountTestid.sectionBack));
    expect(screen.getByTestId(accountTestid.screen).querySelector(".account-layout")).toHaveAttribute("data-open", "list");
  });

  it("R3733000 Delete account is last in the list, in the danger style, and asks first", async () => {
    openAt("delete");
    const items = (await screen.findAllByRole("link")).filter((link) => link.closest(".account-list") !== null);
    expect(items.map((item) => item.getAttribute("data-testid"))).toEqual(
      ACCOUNT_SECTIONS.map((section) => accountTestid.listItem(section)),
    );
    expect(items.at(-1)).toHaveClass("account-list__danger");
    const start = screen.getByTestId(accountTestid.deleteStart);
    expect(start).toHaveClass("button-danger");
    expect(screen.queryByTestId(accountTestid.deleteDialog)).toBeNull();
    await userEvent.click(start);
    expect(screen.getByRole("alertdialog", { name: "Delete your account?" })).toBeInTheDocument();
  });

  it("R3733000 a pending account sees only its four sections", async () => {
    openAt(null, PENDING_ME);
    expect(PENDING_ACCOUNT_SECTIONS).toEqual(["overview", "security", "privacy", "delete"]);
    for (const section of ACCOUNT_SECTIONS) {
      const shown = screen.queryByTestId(accountTestid.listItem(section)) !== null;
      expect(shown, section).toBe(PENDING_ACCOUNT_SECTIONS.includes(section));
    }
    expect(screen.getByTestId(accountTestid.redeem)).toBeInTheDocument();
    expect(getReplays, "a pending account has no history to read").not.toHaveBeenCalled();
    expect(getProfile).not.toHaveBeenCalled();

    // A link to a section it does not have shows Overview.
    act(() => {
      navigate(accountSectionPath("history"));
    });
    expect(screen.getByTestId(accountTestid.redeem)).toBeInTheDocument();
  });
});

describe("R3733000 match history", () => {
  it("R3733000 match history lists recent games, each with Watch the replay, and All replays", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [game("m1"), game("m2", { result: "loss", mode: "random" }), game("m3", { mode: null, result: "draw" })],
      nextBefore: null,
    });
    openAt("history");

    const first = await screen.findByTestId(accountTestid.historyRow("m1"));
    expect(first).toHaveTextContent("Win");
    expect(first).toHaveTextContent("vs Grape#12");
    expect(first).toHaveTextContent("Best of 1");
    expect(first).toHaveTextContent(formatDateTime(Date.UTC(2026, 10, 1, 18), { dateStyle: "medium", timeStyle: "short" }));
    expect(within(first).getByRole("link", { name: "Watch the replay" })).toHaveAttribute("href", "/replays?match=m1");
    expect(screen.getByTestId(accountTestid.historyRow("m2"))).toHaveTextContent("Loss");
    expect(screen.getByTestId(accountTestid.historyRow("m2"))).toHaveTextContent("All random");
    expect(screen.getByTestId(accountTestid.historyRow("m3"))).toHaveTextContent("Draw");
    expect(screen.getByTestId(accountTestid.historyAll)).toHaveAttribute("href", "/replays");
  });

  it("R9056000 each row's Watch the replay names that row's match, and All replays the plain list", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [game("m1"), game("m2")], nextBefore: null });
    openAt("history");

    for (const matchId of ["m1", "m2"]) {
      const row = await screen.findByTestId(accountTestid.historyRow(matchId));
      expect(within(row).getByRole("link", { name: "Watch the replay" })).toHaveAttribute("href", `/replays?match=${matchId}`);
    }
    expect(screen.getByTestId(accountTestid.historyAll)).toHaveAttribute("href", paths.replays);

    await userEvent.click(within(screen.getByTestId(accountTestid.historyRow("m2"))).getByRole("link", { name: "Watch the replay" }));
    expect(window.location.pathname + window.location.search).toBe("/replays?match=m2");
  });

  it("R3957000 a history row's date is one element the stylesheet keeps on one line", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [game("m1")], nextBefore: null });
    openAt("history");

    const row = await screen.findByTestId(accountTestid.historyRow("m1"));
    const when = within(row).getByText(formatDateTime(Date.UTC(2026, 10, 1, 18), { dateStyle: "medium", timeStyle: "short" }));
    expect(when).toHaveClass("account-history__when");
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "account.css"), "utf8").replace(/\s+/g, " ");
    expect(css).toContain(".account-history__when { white-space: nowrap; }");
  });

  it("R3957000 All replays is a button-secondary link, so it is --hit-min tall and takes no band", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [game("m1")], nextBefore: null });
    openAt("history");

    await screen.findByTestId(accountTestid.historyRow("m1"));
    const all = screen.getByTestId(accountTestid.historyAll);
    expect(all).toHaveClass("button-secondary");
    expect(all).toHaveAttribute("href", "/replays");
  });

  it("R3733000 a queue opponent shows as /replays shows them: a name, or a deleted account", async () => {
    const named = game("m1");
    const gone = game("m2", { opponent: { profileId: "", username: "" } });
    vi.mocked(getReplays).mockResolvedValue({ replays: [named, gone], nextBefore: null });
    openAt("history");

    const one = await screen.findByTestId(accountTestid.historyRow("m1"));
    expect(one).toHaveTextContent("vs Grape#12");
    expect(one).toHaveTextContent(`vs ${opponentName(named)}`);
    const two = screen.getByTestId(accountTestid.historyRow("m2"));
    expect(two).toHaveTextContent("vs a deleted account");
    expect(two).toHaveTextContent(`vs ${opponentName(gone)}`);
  });

  it("R3733000 lists only the newest ACCOUNT_HISTORY_ROWS games", async () => {
    const replays = Array.from({ length: ACCOUNT_HISTORY_ROWS + 3 }, (_, index) => game(`g${String(index)}`));
    vi.mocked(getReplays).mockResolvedValue({ replays, nextBefore: "0_g2" });
    openAt("history");

    await screen.findByTestId(accountTestid.historyRow("g0"));
    expect(screen.getAllByTestId(/^account-history-g/)).toHaveLength(ACCOUNT_HISTORY_ROWS);
  });

  it("R3733000 a game that cannot be shown names why instead of linking, and an empty history says so", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [game("m1", { unavailable: "earlier_patch" })], nextBefore: null });
    openAt("history");
    const row = await screen.findByTestId(accountTestid.historyRow("m1"));
    expect(within(row).queryByRole("link", { name: "Watch the replay" })).toBeNull();
    cleanup();

    vi.mocked(getReplays).mockResolvedValue({ replays: [], nextBefore: null });
    openAt("history");
    expect(await screen.findByTestId(accountTestid.historyEmpty)).toHaveTextContent("No online game of yours is kept yet.");
  });

  it("R7364000 an empty history is the empty state, with Find a match as /replays has it", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [], nextBefore: null });
    openAt("history");
    const words = await screen.findByTestId(accountTestid.historyEmpty);
    const empty = words.closest<HTMLElement>('[data-testid="empty-state"]');
    if (empty === null) throw new Error("the history's empty words sit in no empty state");
    expect(within(empty).getByRole("link", { name: "Find a match" })).toHaveAttribute("href", paths.play);
  });

  it("R3733000 a failed history read says so with Try again, and the rest of the screen stays", async () => {
    vi.mocked(getReplays).mockRejectedValueOnce(new Error("down")).mockResolvedValue({ replays: [game("m1")], nextBefore: null });
    openAt("history");

    // R7364000
    const failed = expectLoadFailed(await screen.findByTestId(accountTestid.historyError), "Your match history didn't load.");
    expect(failed).toHaveAttribute("role", "status");
    expect(screen.queryByTestId(accountTestid.error)).toBeNull();
    expect(await screen.findByTestId(accountTestid.rank)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(accountTestid.historyRetry));
    expect(await screen.findByTestId(accountTestid.historyRow("m1"))).toBeInTheDocument();
  });
});

describe("R3733000 the profile header", () => {
  it("R3733000 the header shows the last game's portrait, Member since and Copy", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [game("m1", { seat: "p2", portraits: { p1: "gary", p2: "timmy" } }), game("m0")],
      nextBefore: null,
    });
    const writeText = vi.fn(async () => {});
    openAt("overview");

    const header = await screen.findByTestId(accountTestid.profile);
    await waitFor(() => {
      expect(within(header).getByTestId(accountTestid.portrait).querySelector("[data-portrait-art]")).toHaveAttribute(
        "data-portrait-art",
        "timmy",
      );
    });
    expect(within(header).getByTestId(accountTestid.memberSince)).toHaveTextContent(
      `Member since ${formatDateTime(MADE_AT, { month: "short", year: "numeric" })}`,
    );
    expect(within(header).getByTestId(accountTestid.memberSince)).toHaveTextContent("2026");
    expect(within(header).getByTestId(accountTestid.rank)).toHaveTextContent("Normal Grape III");
    expect(within(header).getByTestId(accountTestid.seasonRecord)).toHaveTextContent("7–2–1");

    // Stubbed after user-event's clicks, which install a clipboard of their own.
    const copy = within(header).getByTestId(accountTestid.nameCopy);
    expect(header.querySelector(".account-profile__name")).toHaveTextContent("Max#3");
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText } });
    await act(async () => {
      fireEvent.click(copy);
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(copy).toHaveTextContent("Copied");
    });
    expect(writeText).toHaveBeenCalledWith("Max#3");
  });

  it("#8814 the username's Copy reads Copied, then its own label again, and Copied on a second press", async () => {
    openAt("overview");
    const header = await screen.findByTestId(accountTestid.profile);
    const copy = within(header).getByTestId(accountTestid.nameCopy);
    await settle();
    vi.useFakeTimers();

    // A refused copy says nothing: the name is on screen.
    const refuse = vi.fn(() => Promise.reject(new Error("denied")));
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: refuse } });
    const before = header.textContent;
    fireEvent.click(copy);
    await settle({ advance: 0 });
    expect(refuse).toHaveBeenCalledWith("Max#3");
    expect(copy.textContent).toBe("Copy");
    expect(header.textContent).toBe(before);

    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async () => {} } });
    for (let press = 1; press <= 2; press += 1) {
      fireEvent.click(copy);
      await settle({ advance: 0 });
      expect(copy.textContent).toBe("Copied");
      await settle({ advance: COPIED_MS });
      expect(copy.textContent).toBe("Copy");
    }
  });

  it("R3733000 the header wears the default portrait before any game, and no Member since from an older server", async () => {
    vi.mocked(getReplays).mockResolvedValue({ replays: [], nextBefore: null });
    vi.mocked(getProfile).mockResolvedValue({
      id: "p1",
      email: "player1@example.com",
      status: "active",
      record: { wins: 7, losses: 2, draws: 1 },
      winRate: 0.7,
    });
    openAt("overview");

    const header = await screen.findByTestId(accountTestid.profile);
    expect(within(header).getByTestId(accountTestid.portrait).querySelector("[data-portrait-art]")).toHaveAttribute(
      "data-portrait-art",
      "vanilla",
    );
    expect(within(header).queryByTestId(accountTestid.memberSince)).toBeNull();
  });
});

describe("R10039001 the header's picture and frame", () => {
  const PROFILE = {
    id: "p1",
    email: "player1@example.com",
    status: "active",
    record: { wins: 7, losses: 2, draws: 1 },
    winRate: 0.7,
  } as const;
  const portrait = (): HTMLElement => screen.getByTestId(accountTestid.portrait);

  it("R10039001 never picked, it keeps the last game's portrait unframed; a frame picked alone goes round that portrait", async () => {
    vi.mocked(getProfile).mockResolvedValue({ ...PROFILE, face: { picture: null, frame: null } });
    openAt("overview");
    await waitFor(() => {
      expect(portrait().querySelector("[data-portrait-art]")).toHaveAttribute("data-portrait-art", "gary");
    });
    expect(within(portrait()).queryByTestId(faceTestid)).toBeNull();
    cleanup();

    vi.mocked(getProfile).mockResolvedValue({ ...PROFILE, face: { picture: null, frame: "frame-ink" } });
    openAt("overview");
    await screen.findByTestId(accountTestid.profile);
    await waitFor(() => {
      expect(within(portrait()).getByTestId(faceTestid)).toHaveAttribute("data-picture", "portrait-gary");
    });
    expect(within(portrait()).getByTestId(faceTestid)).toHaveAttribute("data-frame-worn", "frame-ink");
  });

  it("R10039001 pressing it opens the picker, and a pick shows on the header once the server keeps it", async () => {
    vi.mocked(getProfile).mockResolvedValue({ ...PROFILE, face: { picture: null, frame: null } });
    vi.mocked(putProfileFace).mockResolvedValue({ picture: "picture-lotus", frame: null });
    openAt("overview");
    await screen.findByTestId(accountTestid.profile);
    expect(screen.queryByTestId(facePickerTestid.dialog)).toBeNull();
    fireEvent.click(portrait());
    fireEvent.click(await screen.findByTestId(facePickerTestid.item("picture-lotus")));
    await waitFor(() => {
      expect(within(portrait()).getByTestId(faceTestid)).toHaveAttribute("data-picture", "picture-lotus");
    });
    expect(screen.getByTestId(facePickerTestid.item("picture-lotus"))).toHaveAttribute("aria-pressed", "true");
  });

  it("R10039001 the Collection's way in opens the picker with the screen, and closing it leaves /account", async () => {
    window.history.replaceState(null, "", facePickerPath());
    render(<AccountRoute token={TOKEN} me={ME} />);
    const dialog = await screen.findByTestId(facePickerTestid.dialog);
    fireEvent.click(within(dialog).getByTestId(dialogTestid.close));
    expect(screen.queryByTestId(facePickerTestid.dialog)).toBeNull();
    expect(window.location.pathname + window.location.search).toBe("/account");
  });

  it("R10039002 a past opponent's picture stands beside their name in the match history", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [
        game("m1", { opponent: { profileId: "p2", username: "Grape#12", face: { picture: "picture-void", frame: "frame-ink" } } }),
        game("m0"),
      ],
      nextBefore: null,
    });
    openAt("history");
    const picture = (row: HTMLElement): string | null => within(row).getByTestId(faceTestid).getAttribute("data-picture");
    expect(picture(await screen.findByTestId(accountTestid.historyRow("m1")))).toBe("picture-void");
    expect(picture(screen.getByTestId(accountTestid.historyRow("m0")))).toBe("picture-standard");
  });
});

describe("R3733000 privacy and notifications", () => {
  it("R3733000 Privacy & data holds the note, the policy link and the watch rules", async () => {
    openAt("privacy");

    expect(await screen.findByTestId(accountTestid.privacyNote)).toHaveTextContent(/for as long as the account exists/);
    expect(screen.getByTestId(accountTestid.privacyPolicy)).toHaveAttribute("href", "/privacy");
    expect(screen.getByTestId(accountTestid.watchRules)).toHaveTextContent(/remove them as a friend or block them/);
  });

  it("R3733000 Notifications is /daily's own settings", async () => {
    openAt("notifications");

    const settings = await screen.findByTestId(dailyTestid.settings);
    expect(await within(settings).findByTestId(dailyTestid.email)).toBeChecked();
    expect(getDailySettings).toHaveBeenCalled();
  });
});

describe("R8984000 a bot's games are not the player's own", () => {
  /** The bot's games are on `row.seat`; `p2` here is the opponent's. */
  const BOT_OWN = { p1: true, p2: false };
  const BOT_THEIRS = { p1: false, p2: true };
  const headerPortrait = (): string | null =>
    screen.getByTestId(accountTestid.portrait).querySelector("[data-portrait-art]")?.getAttribute("data-portrait-art") ?? null;

  it("R8984000 the header wears the newest game the person played", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [
        game("bot", { automated: BOT_OWN, portraits: { p1: "shredder", p2: "timmy" } }),
        game("mine", { automated: BOT_THEIRS, portraits: { p1: "gary", p2: "timmy" } }),
      ],
      nextBefore: null,
    });
    openAt(null);

    await waitFor(() => expect(headerPortrait()).toBe("gary"));
  });

  it("R8984000 a page of only the bot's games wears the default portrait", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [game("bot", { automated: BOT_OWN, portraits: { p1: "shredder", p2: "timmy" } })],
      nextBefore: null,
    });
    openAt("history");

    await screen.findByTestId(accountTestid.historyRow("bot"));
    expect(headerPortrait()).toBe("vanilla");
  });

  it("R8984000 a row shows the Automated badge on the bot's side", async () => {
    vi.mocked(getReplays).mockResolvedValue({
      replays: [game("own", { automated: BOT_OWN }), game("theirs", { automated: BOT_THEIRS }), game("people")],
      nextBefore: null,
    });
    openAt("history");

    const badges = (matchId: string): (string | null)[] =>
      within(screen.getByTestId(accountTestid.historyRow(matchId)))
        .queryAllByTestId(automatedTestid.badge)
        .map((badge) => badge.getAttribute("title"));
    await screen.findByTestId(accountTestid.historyRow("own"));
    expect(badges("own")).toEqual(["This player is a bot run by Max#3 through the Bot API"]);
    expect(badges("theirs")).toEqual(["This player is a bot run by Grape#12 through the Bot API"]);
    expect(badges("people")).toEqual([]);
    expect(screen.getByTestId(accountTestid.historyRow("own"))).toHaveTextContent(/^WinAutomated · vs Grape#12 ·/u);
    expect(screen.getByTestId(accountTestid.historyRow("theirs"))).toHaveTextContent(/^Win · vs Grape#12Automated ·/u);
  });
});
