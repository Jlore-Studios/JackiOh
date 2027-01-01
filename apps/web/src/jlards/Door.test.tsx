// Jlore Jlards' door, its rules page, and all that leads to them, only where the server says the mode is on (R10378000).

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  JLARDS_BUYS_PER_TURN,
  JLARDS_DRAFT_PILES,
  JLARDS_GLORY_PRIZES,
  JLARDS_GLORY_THRESHOLDS,
  JLARDS_GOAL,
  JLARDS_HAND,
  JLARDS_HERO_HEALTH,
  JLARDS_RADIANT_PRICE_STEP,
  JLARDS_STARTING_COPPERS,
} from "@jackioh/engine/config";
import { DEVICE_KEY_PREFIX, QUEUE_ENDED_AFTER_READS, SERIES_POLL_SECONDS } from "@jackioh/server-config";

import { consentTestid, guestTestid, shellTestid } from "../auth/testids.ts";
import { cardNameOf } from "../collection/collection.ts";
import { resetLocaleForTests, setLocaleForTests, SHOWN_LOCALES, t, type Dictionary } from "../i18n/i18n.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import { waitingLines } from "../modes/WaitingLine.tsx";
import type { MeResponse } from "../net/api.ts";
import { keepGuest } from "../net/guest.ts";
import { noteGuestPlay } from "../net/guestPlay.ts";
import { documentTitleFor } from "../net/head.ts";
import { jlardsOpenNow, noteJlardsOpen } from "../net/jlardsOpen.ts";
import { forgetQueued, readWaiting, rememberQueued } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { commandActions } from "../routes/commandEntries.ts";
import { playCards } from "../routes/playModes.ts";
import { playGroupTestid, playTestid } from "../routes/playTestids.ts";
import { menuShellTestid } from "../shell/testids.ts";
import { settle } from "../test/settle.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { SITE_KEY, stubTurnstile } from "../test/turnstile.ts";
import HowToPlay from "./HowToPlay.tsx";
import { jlardsTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await Promise.all([import("./JlardsRoutes.tsx"), import("../routes/play.tsx")]);

const SLOW = { timeout: 5000 };
const RANK = {
  season: "v0.5",
  ladder: "jlards",
  profileId: "p-1",
  username: "Ana",
  rank: { tier: "golden", division: 2, pips: 1, pipsPerDivision: 3, floor: "normal" },
  streak: 0,
  record: { games: 5, wins: 3, losses: 2, draws: 0 },
  badges: [],
};

/** A server whose switch is `open`; `special` answers first. */
function serve(open: boolean, me: Partial<MeResponse> = {}, special: (call: Call) => Reply | undefined = () => undefined): StubServer {
  return stubServer((call) => {
    const answer = special(call);
    if (answer !== undefined) return answer;
    const { method, path, query } = call;
    if (path === "/api/auth/me") return { status: 200, body: meBody({ ...(open ? { jlardsOpen: true } : {}), ...me }) };
    if (!open) return undefined;
    if (path === "/api/jlards/constants") return { status: 200, body: { open: true } };
    if (path === "/api/ranked" && query.get("ladder") === "jlards") return { status: 200, body: RANK };
    if (path === "/api/queue") return { status: 200, body: method === "POST" ? { status: "queued" } : { cancelled: true } };
    return undefined;
  });
}

const KEY = `${DEVICE_KEY_PREFIX}first`;

/** A server with the mode and guest play open, which knows one device key. */
function serveGuests(): StubServer {
  return serve(true, { profile: { id: "p-guest", status: "pending" }, guestPlay: true }, ({ method, path }) => {
    if (path === "/api/device-accounts") {
      return method === "GET" ? { status: 200, body: { open: true, siteKey: SITE_KEY } } : { status: 201, body: { key: KEY, username: "Guest#7" } };
    }
    if (path === "/api/lobbies") return method === "GET" ? { status: 200, body: { lobbies: [] } } : refusal(503, "unavailable", "later");
    return undefined;
  });
}

const asked = (server: StubServer): Call[] =>
  server.calls.filter((call) => /jlards/iu.test(`${call.path}?${call.query.toString()}${JSON.stringify(call.body ?? null)}`));
const found = (testId: string): Promise<HTMLElement> => screen.findByTestId(testId, undefined, SLOW);

function open(path: string): void {
  at(path);
  render(<App />);
}

function reset(): void {
  forgetQueued();
  window.localStorage.clear();
  window.sessionStorage.clear();
  noteJlardsOpen(null);
  noteGuestPlay(null);
}

beforeEach(reset);

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  reset();
  at("/");
});

describe("R10378000 the mode shows only where the server says it is on", () => {
  it.each([true, false])("R10378000 the door and the rules are a 404 while it is off, signed in: %s", async (signedIn) => {
    for (const path of [paths.jlards, paths.jlardsHowTo]) {
      noteJlardsOpen(null);
      serve(false);
      if (signedIn) signIn();
      open(path);
      expect(await found(shellTestid.notFound), path).toBeTruthy();
      expect(document.title, path).toContain("Page not found");
      expect((document.body.textContent ?? "").replaceAll(path, ""), path).not.toMatch(/jlards/iu);
      cleanup();
    }
  });

  it("R10378000 the Play hub and the command menu are what they were while it is off, and ask nothing more", async () => {
    const server = serve(false);
    signIn();
    open(paths.play);
    await found(playTestid.modeBo1);
    expect(screen.queryByTestId(playTestid.modeJlards)).toBeNull();
    expect(document.body.textContent).not.toMatch(/jlards/iu);
    expect(commandActions().filter((entry) => /jlards/iu.test(JSON.stringify(entry)))).toEqual([]);
    expect(asked(server)).toEqual([]);
  });

  it("R10378000 no answer yet keeps it hidden too", () => {
    expect(jlardsOpenNow()).toBeNull();
    expect(playCards({ signedIn: true, dailyWaiting: 0 }).map((card) => card.id)).not.toContain("jlards");
    expect(commandActions().map((entry) => entry.id)).not.toContain("action-jlards");
    expect(documentTitleFor(paths.jlards)).not.toContain("Jlards");
    expect(documentTitleFor(paths.jlardsHowTo)).not.toContain("Jlards");
  });

  it("R10378000 the hub's card, ahead of Conquest, and the command menu lead to the door while it is on", async () => {
    serve(true);
    signIn();
    open(paths.play);
    const card = await found(playTestid.modeJlards);
    const drawn = screen.getByTestId(playGroupTestid("online")).querySelectorAll("[data-card]");
    expect([...drawn].map((each) => each.getAttribute("data-card"))).toEqual(["bo1", "random", "jlards", "bo3", "daily"]);
    expect(commandActions().find((entry) => entry.id === "action-jlards")?.path).toBe(paths.jlards);
    // R9987000: the first press picks the card, and the second opens the door.
    fireEvent.click(card);
    fireEvent.click(card);
    await found(jlardsTestid.door);
    expect(window.location.pathname).toBe(paths.jlards);
    expect(document.title).toBe("Jlore Jlards · JackiOh");
  });

  it("signed out, the door says an account is needed, still leads to the AI and the rules, and reads nothing of anyone", async () => {
    const server = serve(true);
    open(paths.jlards);
    expect(await found(jlardsTestid.door)).toHaveTextContent("You need an account");
    expect(screen.getByTestId(jlardsTestid.signIn)).toHaveAttribute("href", paths.login);
    expect(screen.getByTestId(jlardsTestid.toPractice)).toHaveAttribute("href", paths.jlardsPractice);
    expect(screen.getByTestId(jlardsTestid.howTo)).toHaveAttribute("href", paths.jlardsHowTo);
    expect(screen.queryByTestId(jlardsTestid.ranked)).toBeNull();
    expect(screen.queryByTestId(jlardsTestid.toLeaderboard)).toBeNull();
    expect(asked(server).map((call) => call.path)).toEqual(["/api/jlards/constants"]);
  });

  it("R10637000 while guest play is off a visitor's door is the one it was", async () => {
    const server = serve(true, {}, ({ path }) => (path === "/api/device-accounts" ? refusal(404, "not_found", "no such endpoint") : undefined));
    open(paths.jlards);
    await waitFor(() => {
      expect(server.to("GET", "/api/device-accounts")).toHaveLength(1);
    }, SLOW);
    expect(await found(jlardsTestid.door)).toHaveTextContent("You need an account");
    expect(screen.queryByTestId(jlardsTestid.queue)).toBeNull();
    expect(screen.queryByTestId(lobbyTestid.panel)).toBeNull();
  });

  it("R10637000 while it is on a visitor searches unranked and opens a lobby, each through the one screen", async () => {
    const check = stubTurnstile();
    for (const [press, path, body] of [
      [jlardsTestid.queue, "/api/queue", { mode: "jlards", ranked: false }],
      [lobbyTestid.create, "/api/lobbies", { format: "duel", mode: "jlards" }],
    ] as const) {
      const server = serveGuests();
      open(paths.jlards);
      const button = await found(press);
      expect(screen.getByTestId(jlardsTestid.unranked)).toHaveTextContent("No rank is at stake, win or lose.");
      expect(screen.queryByTestId(jlardsTestid.ranked)).toBeNull();
      expect(screen.queryByTestId(jlardsTestid.rank)).toBeNull();
      expect(screen.getByTestId(jlardsTestid.signIn)).toHaveAttribute("href", paths.login);
      expect(screen.getByTestId(jlardsTestid.toPractice)).toBeInTheDocument();
      expect(server.to("GET", "/api/lobbies"), "nothing is read for nobody").toHaveLength(0);
      fireEvent.click(button);
      await found(guestTestid.screen);
      await check.pass();
      fireEvent.change(screen.getByTestId(consentTestid.birthMonth), { target: { value: "1" } });
      fireEvent.change(screen.getByTestId(consentTestid.birthYear), { target: { value: "1990" } });
      fireEvent.click(screen.getByTestId(consentTestid.agree));
      fireEvent.click(screen.getByTestId(guestTestid.submit));
      await waitFor(() => {
        expect(server.to("POST", path).map((call) => [call.headers.authorization, call.body])).toEqual([[`Device ${KEY}`, body]]);
      }, SLOW);
      expect(asked(server).some((call) => call.path === "/api/ranked")).toBe(false);
      cleanup();
      reset();
      noteGuestPlay(null);
    }
  });

  it("R10637000 a device with its guest goes straight in, and searches only when it is asked to", async () => {
    keepGuest(KEY);
    const server = serveGuests();
    open(paths.jlards);
    await found(jlardsTestid.unranked);
    await waitFor(() => {
      expect(server.to("GET", "/api/auth/me")).not.toHaveLength(0);
    }, SLOW);
    expect(server.to("POST", "/api/queue")).toHaveLength(0);
    fireEvent.click(await found(jlardsTestid.queue));
    await waitFor(() => {
      expect(server.to("POST", "/api/queue")).toHaveLength(1);
      expect(readWaiting()).toBe("jlards");
    }, SLOW);
  });

  it("a read that fails says so and tries again, and is no 404", async () => {
    let down = true;
    serve(true, {}, ({ path }) => (down && path === "/api/jlards/constants" ? { status: 503 } : undefined));
    open(paths.jlards);
    const retry = await screen.findByRole("button", { name: "Try again" }, SLOW);
    expect(screen.queryByTestId(shellTestid.notFound)).toBeNull();
    down = false;
    fireEvent.click(retry);
    await found(jlardsTestid.door);
  });
});

describe("#10378 the door", () => {
  it("shows your own rank on its ladder and the way to its leaderboard", async () => {
    serve(true);
    signIn();
    open(paths.jlards);
    expect(await found(jlardsTestid.rank)).toHaveTextContent("Golden Grape II · Season v0.5");
    expect(screen.getByTestId(jlardsTestid.record)).toHaveTextContent("3–2–0");
    expect(screen.getByTestId(jlardsTestid.toLeaderboard)).toHaveAttribute("href", "/leaderboard?ladder=jlards");
  });

  it("queues with no deck, says so on every menu screen, and cancels", async () => {
    let queued = false;
    const server = serve(true, {}, ({ method, path }) => {
      if (path === "/api/queue") {
        queued = method === "POST";
        return { status: 200, body: queued ? { status: "queued" } : { cancelled: true } };
      }
      return path === "/api/auth/me" ? { status: 200, body: meBody({ jlardsOpen: true, queued }) } : undefined;
    });
    signIn();
    open(paths.jlards);
    fireEvent.click(await found(jlardsTestid.queue));
    await waitFor(() => {
      expect(readWaiting()).toBe("jlards");
    }, SLOW);
    expect(server.to("POST", "/api/queue").map((call) => call.body)).toEqual([{ mode: "jlards" }]);
    expect(screen.getByTestId(jlardsTestid.queue)).toBeDisabled();
    expect(screen.getByTestId(jlardsTestid.queueStatus)).toHaveTextContent("We'll take you to your game from any screen.");
    expect(screen.getByText(waitingLines("jlards")[0] ?? "none")).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(await found(menuShellTestid.queueLeave));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/queue")).toHaveLength(1);
      expect(readWaiting()).toBeNull();
    }, SLOW);
    expect(screen.getByTestId(jlardsTestid.queueStatus)).toHaveTextContent("");
    expect(screen.getByTestId(jlardsTestid.queue)).toBeEnabled();
  });

  it("shows a refusal in the server's words", async () => {
    serve(true, {}, ({ method, path }) =>
      path === "/api/queue" && method === "POST" ? refusal(409, "already_queued", "You are already in a queue.") : undefined,
    );
    signIn();
    open(paths.jlards);
    fireEvent.click(await found(jlardsTestid.queue));
    expect(await found(jlardsTestid.queueError)).toHaveTextContent("You are already in a queue.");
    expect(readWaiting()).toBeNull();
  });

  it("says a wait that ended with no game has expired", async () => {
    serve(true, { queued: false });
    signIn();
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("jlards");
    open(paths.jlards);
    expect(await found(jlardsTestid.queueStatus)).toHaveTextContent("We'll take you to your game from any screen.");
    for (let read = 0; read < QUEUE_ENDED_AFTER_READS; read += 1) await settle({ advance: SERIES_POLL_SECONDS * 1000 });
    expect(readWaiting()).toBeNull();
    expect(screen.getByTestId(jlardsTestid.queueStatus)).toHaveTextContent("Your queue expired. Find a match to queue again.");
  });

  it("makes a private lobby of the mode to play a friend in", async () => {
    const server = serve(true, {}, ({ method, path }) =>
      method === "POST" && path === "/api/lobbies" ? { status: 200, body: { code: "K7Q2XM", link: "/lobby/K7Q2XM" } } : undefined,
    );
    signIn();
    open(paths.jlards);
    fireEvent.click(await found(lobbyTestid.create));
    await waitFor(() => {
      expect(server.to("POST", "/api/lobbies").map((call) => call.body)).toEqual([{ format: "duel", mode: "jlards" }]);
    }, SLOW);
  });
});

describe("#10378 how to play", () => {
  it("is linked from the door and says the engine's own numbers, with no account", async () => {
    serve(true);
    open(paths.jlards);
    fireEvent.click(await found(jlardsTestid.howTo));
    const page = await found(jlardsTestid.rules);
    expect(document.title).toBe("How to play Jlore Jlards · JackiOh");
    const headings = [...page.querySelectorAll("h2")].map((heading) => heading.textContent);
    expect(headings).toEqual(["How to win", "Your deck", "Your turn", "The shop", "Valor and Glory", "Invoke and Prophet", "Premoves"]);
    // #10318: on a panel, never on the room's picture.
    expect(page.querySelectorAll(".panel h2")).toHaveLength(headings.length);
    expect(page).toHaveTextContent(`Reach ${String(JLARDS_GOAL)} Valor`);
    // R10379000: the mode's own Health, not the duel's.
    expect(page).toHaveTextContent(`Each hero starts with ${String(JLARDS_HERO_HEALTH)} Health.`);
    expect(page).toHaveTextContent(`${String(JLARDS_STARTING_COPPERS)} Copper cards and`);
    expect(page).toHaveTextContent(`draw ${String(JLARDS_HAND)} new cards`);
    expect(page).toHaveTextContent(`${String(JLARDS_DRAFT_PILES)} piles that are different`);
    expect(page).toHaveTextContent(`buy ${String(JLARDS_BUYS_PER_TURN)} card each turn`);
    expect(page).toHaveTextContent(`at least ${String(JLARDS_RADIANT_PRICE_STEP)} mana more`);
    // Every threshold has its reward, in the engine's order.
    const terms = [...page.querySelectorAll("dt")].map((term) => term.textContent);
    expect(terms).toEqual(JLARDS_GLORY_THRESHOLDS.map((threshold) => `${String(threshold)} Valor`));
    const rewards = within(page).getAllByRole("definition").map((reward) => reward.textContent);
    expect(rewards).toHaveLength(terms.length);
    expect(rewards.every((reward) => reward !== "")).toBe(true);
    for (const prize of JLARDS_GLORY_PRIZES) expect(rewards[1]).toContain(cardNameOf(prize));
  });

  it("R10807001 explains the level picked, with nothing of what it leaves out, in every language", async () => {
    const headings = (page: HTMLElement): (string | null)[] => [...page.querySelectorAll("h2")].map((heading) => heading.textContent);
    for (const locale of SHOWN_LOCALES) {
      setLocaleForTests(locale, locale === "en" ? {} : ((await import(`../i18n/${locale}.json`)) as { default: Dictionary }).default);
      render(<HowToPlay />);
      const page = screen.getByTestId(jlardsTestid.rules);
      const level = (complexity: number): string => {
        fireEvent.click(within(page).getByTestId(jlardsTestid.complexityLevel(complexity)));
        return [...page.querySelectorAll("section section, section > div > section")].map((part) => part.textContent).join("\n");
      };
      const sections = [1, 2, 3, 4].map((complexity) => {
        const words = level(complexity);
        return { headings: headings(page).length, rewards: within(page).queryAllByRole("definition").length, radiant: words.includes(t("Radiant")) };
      });
      expect(sections, locale).toEqual([
        { headings: 6, rewards: 0, radiant: false },
        { headings: 6, rewards: 3, radiant: false },
        { headings: 6, rewards: 3, radiant: true },
        { headings: 7, rewards: 3, radiant: true },
      ]);
      // No sentence of the page is left in English.
      if (locale !== "en") for (const sentence of ["Each hero starts with", "New here?", "A pile that is empty is gone", "Reach"]) expect(page, locale).not.toHaveTextContent(sentence);
      cleanup();
    }
    resetLocaleForTests();
  });
});

describe("R10807001 a new player's way in", () => {
  it("R10807001 the door points to the first level's setup", async () => {
    serve(true);
    open(paths.jlards);
    expect(await found(jlardsTestid.toFirstLevel)).toHaveAttribute("href", `${paths.jlardsPractice}?complexity=1`);
  });
});
