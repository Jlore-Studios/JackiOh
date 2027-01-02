// What shows Battlegrounds, only where the server says it is on (R9262000), and the door's two ways in: the ranked
// queue and its cancel, and a custom lobby.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEVICE_KEY_PREFIX, MIN_ACCOUNT_AGE_YEARS, QUEUE_ENDED_AFTER_READS, SERIES_POLL_SECONDS } from "@jackioh/server-config";

import { utcToday } from "../auth/consent.ts";
import { consentTestid, guestTestid, shellTestid } from "../auth/testids.ts";
import { formatList } from "../i18n/i18n.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import { waitingLines } from "../modes/WaitingLine.tsx";
import type { MeResponse } from "../net/api.ts";
import { battlegroundsOpenNow, noteBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { keepGuest } from "../net/guest.ts";
import { noteGuestPlay } from "../net/guestPlay.ts";
import { documentTitleFor } from "../net/head.ts";
import { forgetQueued, readWaiting, rememberQueued } from "../net/liveGame.ts";
import { paths } from "../net/navigate.ts";
import { commandActions } from "../routes/commandEntries.ts";
import { playCards } from "../routes/playModes.ts";
import { puzzlesTestid } from "../puzzles/testids.ts";
import { playGroupTestid, playTestid } from "../routes/playTestids.ts";
import { menuShellTestid } from "../shell/testids.ts";
import { settle } from "../test/settle.ts";
import { at, meBody, refusal, signIn, stubServer, type Call, type Reply, type StubServer } from "../test/stubServer.ts";
import { SITE_KEY, stubTurnstile } from "../test/turnstile.ts";
import { bgConstants } from "./content.ts";
import { TRIBES, modeWords } from "./terms.ts";
import { bgTestid } from "./testids.ts";

const { App } = await import("../main.tsx");
await Promise.all([import("./Door.tsx"), import("./CustomLobby.tsx"), import("./HowToPlay.tsx"), import("../routes/play.tsx")]);

const SLOW = { timeout: 5000 };
const GAME = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";
const RATING = { rank: null, username: "Ana", rating: 1042, games: 3, top4Rate: 0.5, needed: 2 };

/** A server whose switch is `open`; `special` answers first. */
function serve(open: boolean, me: Partial<MeResponse> = {}, special: (call: Call) => Reply | undefined = () => undefined): StubServer {
  return stubServer((call) => {
    const answer = special(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (path === "/api/auth/me") return { status: 200, body: meBody({ ...(open ? { battlegroundsOpen: true } : {}), ...me }) };
    if (!open) return undefined;
    if (path === "/api/battlegrounds/constants") return { status: 200, body: { open: true } };
    if (path === "/api/battlegrounds/leaderboard") return { status: 200, body: { rows: [], nextAfter: null, you: RATING } };
    if (path === "/api/battlegrounds/queue") return { status: 200, body: method === "POST" ? { matched: false, gameId: null } : { cancelled: true } };
    if (path === "/api/battlegrounds/lobbies" && method === "GET") return { status: 200, body: { lobby: null } };
    return undefined;
  });
}

const asked = (server: StubServer): Call[] => server.calls.filter((call) => call.path.startsWith("/api/battlegrounds"));
const found = (testId: string): Promise<HTMLElement> => screen.findByTestId(testId, undefined, SLOW);

beforeEach(() => {
  noteBattlegroundsOpen(null);
  noteGuestPlay(null);
  window.localStorage.clear();
  window.sessionStorage.clear();
});

afterEach(() => {
  cleanup();
  forgetQueued();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  window.sessionStorage.clear();
  noteBattlegroundsOpen(null);
  noteGuestPlay(null);
  at("/");
});

describe("R10668000 the mode's puzzles are the Puzzles tab's", () => {
  it.each([
    ["the door's link", null],
    ["an old link", `${paths.battlegroundsPuzzles}?tier=easy`],
  ])("%s leads to the Puzzles tab on the mode's side", async (_from, link) => {
    const server = serve(true);
    signIn();
    at(link ?? paths.battlegrounds);
    render(<App />);
    if (link === null) fireEvent.click(await found(bgTestid.toPuzzles));
    expect(await found(puzzlesTestid.side("battlegrounds"))).toHaveAttribute("aria-pressed", "true");
    expect(window.location.pathname).toBe(paths.puzzles);
    expect(new URLSearchParams(window.location.search).get("game")).toBe("battlegrounds");
    // Only the tab's own screen plays one: none was fetched on the way.
    expect(server.to("GET", "/api/battlegrounds/puzzles/next")).toEqual([]);
  });
});

describe("R9262000 the mode shows only where the server says it is on", () => {
  const PAGES = [paths.battlegrounds, paths.battlegroundsHowTo, paths.battlegroundsPuzzles, paths.battlegroundsLeaderboard, paths.battlegroundsStats, paths.battlegroundsLobby("K7Q2XM"), paths.battlegroundsGame(GAME)];

  it.each([true, false])("R9262000 every address is a 404 while it is off, signed in: %s", async (signedIn) => {
    for (const path of PAGES) {
      noteBattlegroundsOpen(null);
      serve(false);
      if (signedIn) signIn();
      at(path);
      render(<App />);
      expect(await found(shellTestid.notFound), path).toBeTruthy();
      expect(document.title, path).toContain("Page not found");
      expect((document.body.textContent ?? "").replaceAll(path, ""), path).not.toMatch(/battlegrounds/i);
      cleanup();
    }
  });

  it("R9262000 the Play hub and the command menu are what they were while it is off, and ask nothing more", async () => {
    const server = serve(false);
    signIn();
    at(paths.play);
    render(<App />);
    await found(playTestid.modeBo1);
    expect(screen.queryByTestId(playTestid.battlegrounds)).toBeNull();
    expect(document.body.textContent).not.toMatch(/battlegrounds/i);
    expect(commandActions().filter((entry) => /battlegrounds/i.test(JSON.stringify(entry)))).toEqual([]);
    expect(asked(server)).toEqual([]);
  });

  it("R9262000 an answer that says nothing of the mode, and none yet, both keep it hidden", () => {
    expect(battlegroundsOpenNow()).toBeNull();
    expect(playCards({ signedIn: true, dailyWaiting: 0 }).map((card) => card.id)).not.toContain("battlegrounds");
    expect(commandActions().map((entry) => entry.id)).not.toContain("action-battlegrounds");
    expect(documentTitleFor(paths.battlegrounds)).not.toContain("Battlegrounds");
  });

  it("R9262000 the Play hub's card and the command menu lead to the door while it is on", async () => {
    serve(true);
    signIn();
    at(paths.play);
    render(<App />);
    const card = await found(playTestid.battlegrounds);
    expect(commandActions().find((entry) => entry.id === "action-battlegrounds")?.path).toBe(paths.battlegrounds);
    // R9987000: the first press picks the card, and the second opens the door.
    fireEvent.click(card);
    fireEvent.click(card);
    await found(bgTestid.door);
    expect(window.location.pathname).toBe(paths.battlegrounds);
    expect(document.title).toBe("Battlegrounds · JackiOh");
  });

  it("R9959000 the hub draws Battlegrounds in the Online group ahead of Conquest while it is on", async () => {
    serve(true);
    signIn();
    at(paths.play);
    render(<App />);
    await found(playTestid.battlegrounds);
    const drawn = screen.getByTestId(playGroupTestid("online")).querySelectorAll("[data-card]");
    expect([...drawn].map((card) => card.getAttribute("data-card"))).toEqual(["bo1", "random", "battlegrounds", "bo3", "daily"]);
  });

  it("signed out, the door says an account is needed and reads nothing of anyone", async () => {
    const server = serve(true);
    at(paths.battlegrounds);
    render(<App />);
    expect(await found(bgTestid.door)).toHaveTextContent("You need an account");
    expect(screen.getByTestId(bgTestid.signIn)).toHaveAttribute("href", paths.login);
    expect(screen.queryByTestId(bgTestid.ranked)).toBeNull();
    expect(screen.queryByTestId(bgTestid.toPuzzles)).toBeNull();
    expect(asked(server).map((call) => call.path)).toEqual(["/api/battlegrounds/constants"]);
  });

  it("a read that fails says so and tries again, and is no 404", async () => {
    let down = true;
    serve(true, {}, ({ path }) => (down && path === "/api/battlegrounds/constants" ? { status: 503 } : undefined));
    at(paths.battlegrounds);
    render(<App />);
    const retry = await screen.findByRole("button", { name: "Try again" }, SLOW);
    expect(screen.queryByTestId(shellTestid.notFound)).toBeNull();
    down = false;
    fireEvent.click(retry);
    await found(bgTestid.door);
  });
});

describe("the ranked queue", () => {
  async function door(server: StubServer): Promise<StubServer> {
    signIn();
    at(paths.battlegrounds);
    render(<App />);
    await found(bgTestid.queue);
    return server;
  }

  it("R9262002 R10049001 queues, says so on every menu screen, and cancels", async () => {
    let queued = false;
    const server = await door(
      serve(true, {}, ({ method, path }) => {
        if (path === "/api/battlegrounds/queue") {
          queued = method === "POST";
          return { status: 200, body: queued ? { matched: false, gameId: null } : { cancelled: true } };
        }
        return path === "/api/auth/me" ? { status: 200, body: meBody({ battlegroundsOpen: true, battlegroundsQueued: queued }) } : undefined;
      }),
    );
    expect(await screen.findByText("1,042", undefined, SLOW)).toBeTruthy();
    expect(screen.getByTestId(bgTestid.rating)).toHaveTextContent("Games this season: 3. 2 more to be on the leaderboard.");
    fireEvent.click(screen.getByTestId(bgTestid.queue));
    await waitFor(() => {
      expect(readWaiting()).toBe("battlegrounds");
    }, SLOW);
    expect(screen.getByTestId(bgTestid.queue)).toBeDisabled();
    expect(screen.getByTestId(bgTestid.queueStatus)).toHaveTextContent("We'll take you to your game from any screen.");
    // R10049001: the mode's own line keeps company, and a screen reader is told the status alone.
    expect(screen.getByText(waitingLines("battlegrounds")[0] ?? "none")).toHaveAttribute("aria-hidden", "true");
    fireEvent.click(await found(menuShellTestid.queueLeave));
    await waitFor(() => {
      expect(server.to("DELETE", "/api/battlegrounds/queue")).toHaveLength(1);
      expect(screen.getByTestId(bgTestid.queueStatus)).toHaveTextContent("");
    }, SLOW);
    expect(readWaiting()).toBeNull();
    expect(screen.getByTestId(bgTestid.queue)).toBeEnabled();
  });

  it("R9262002 a ticket the account holds already is taken up again, and any other refusal is shown in its words", async () => {
    let answer = refusal(409, "already_queued", "You are already in a queue.");
    let me: Partial<MeResponse> = { battlegroundsOpen: true, battlegroundsQueued: true };
    await door(
      serve(true, {}, ({ method, path }) => {
        if (path === "/api/auth/me") return { status: 200, body: meBody(me) };
        return path === "/api/battlegrounds/queue" && method === "POST" ? answer : undefined;
      }),
    );
    fireEvent.click(screen.getByTestId(bgTestid.queue));
    await waitFor(() => {
      expect(readWaiting()).toBe("battlegrounds");
    }, SLOW);

    act(() => {
      forgetQueued();
    });
    me = { battlegroundsOpen: true };
    fireEvent.click(await waitFor(() => screen.getByTestId(bgTestid.queue), SLOW));
    expect(await found(bgTestid.doorError)).toHaveTextContent("You are already in a queue.");
    expect(readWaiting()).toBeNull();

    answer = {
      status: 409,
      body: { error: { code: "already_in_match", message: "Finish your Battlegrounds game first.", details: { battlegroundsGameId: GAME } } },
    };
    fireEvent.click(screen.getByTestId(bgTestid.queue));
    expect(await found(bgTestid.rejoin)).toHaveAttribute("href", paths.battlegroundsGame(GAME));
  });
});

describe("R10421004 with no account", () => {
  const KEY = `${DEVICE_KEY_PREFIX}first`;
  const ALLOWED = ["/api/auth/me", "/api/battlegrounds/queue", "/api/battlegrounds/lobbies"];

  /** A server with the mode open whose guest play is `guests`, and which refuses a device's key what it may not ask. */
  function serveGuests(guests: boolean, special: (call: Call) => Reply | undefined = () => undefined): StubServer {
    return serve(true, { guestPlay: guests }, (call) => {
      const answer = special(call);
      if (answer !== undefined) return answer;
      if (call.path === "/api/device-accounts") {
        if (!guests) return refusal(404, "not_found", "no such endpoint");
        return call.method === "GET" ? { status: 200, body: { open: true, siteKey: SITE_KEY } } : { status: 201, body: { key: KEY, username: "Guest#7" } };
      }
      const authorization = call.headers.authorization ?? "";
      if (!authorization.startsWith("Device ")) return undefined;
      if (!guests || authorization !== `Device ${KEY}`) return refusal(401, "unauthorized", "this device key is not valid");
      return ALLOWED.includes(call.path) ? undefined : refusal(403, "device_forbidden", "this needs an account; sign up to use it");
    });
  }

  const joined = (server: StubServer): unknown[] => server.to("POST", "/api/battlegrounds/queue").map((call) => call.body);

  function expectNothingForbidden(server: StubServer): void {
    const asked = server.calls.filter((call) => (call.headers.authorization ?? "").startsWith("Device ")).map((call) => call.path);
    expect([...new Set(asked)].filter((path) => !ALLOWED.includes(path))).toEqual([]);
  }

  async function open(testid: string): Promise<HTMLElement> {
    at(paths.battlegrounds);
    render(<App />);
    return await found(testid);
  }

  it("R10421004 with guest play off the door is as it was, signed in and out", async () => {
    const server = serveGuests(false);
    keepGuest(KEY);
    expect(await open(bgTestid.door)).toHaveTextContent("You need an account");
    await waitFor(() => {
      expect(server.to("GET", "/api/device-accounts")).not.toHaveLength(0);
    }, SLOW);
    expect(screen.getByTestId(bgTestid.door)).toHaveTextContent("Sign in to queue for a ranked game or to open a lobby.");
    expect(screen.queryByTestId(bgTestid.unranked)).toBeNull();
    expect(screen.queryByTestId(bgTestid.custom)).toBeNull();
    cleanup();

    signIn();
    const ways = (await open(bgTestid.ranked)).parentElement;
    expect([...(ways?.children ?? [])].map((panel) => panel.getAttribute("data-testid"))).toEqual([bgTestid.ranked, bgTestid.custom]);
    expect(screen.getByTestId(bgTestid.ranked)).toContainElement(screen.getByTestId(bgTestid.queueStatus));
  });

  it("R10421004 a visitor's press goes through the one screen into the unranked queue", async () => {
    const check = stubTurnstile();
    const server = serveGuests(true);
    fireEvent.click(await open(bgTestid.queueUnranked));
    await found(guestTestid.screen);
    await check.pass();
    fireEvent.change(screen.getByTestId(consentTestid.birthMonth), { target: { value: "1" } });
    fireEvent.change(screen.getByTestId(consentTestid.birthYear), { target: { value: String(utcToday().year - MIN_ACCOUNT_AGE_YEARS - 1) } });
    fireEvent.click(screen.getByTestId(consentTestid.agree));
    fireEvent.click(screen.getByTestId(guestTestid.submit));
    await waitFor(() => {
      expect(joined(server)).toEqual([{ ranked: false }]);
      expect(readWaiting()).toBe("battlegrounds");
    }, SLOW);
    expect(await found(menuShellTestid.queue)).toHaveTextContent("Looking for Battlegrounds players");
    expect(screen.getByTestId(bgTestid.queueUnranked)).toBeDisabled();
    expectNothingForbidden(server);
  });

  it("R10421004 a guest's door asks for no rating and links no leaderboard", async () => {
    keepGuest(KEY);
    const server = serveGuests(true, ({ method, path }) =>
      method === "POST" && path === "/api/battlegrounds/lobbies" ? { status: 201, body: { code: "K7Q2XM", link: paths.battlegroundsLobby("K7Q2XM") } } : undefined,
    );
    await open(bgTestid.queueUnranked);
    await waitFor(() => {
      expect(server.to("GET", "/api/battlegrounds/lobbies")).toHaveLength(1);
    }, SLOW);
    expect(screen.queryByTestId(bgTestid.ranked)).toBeNull();
    expect(screen.queryByTestId(bgTestid.rating)).toBeNull();
    expect(screen.queryByTestId(bgTestid.toLeaderboard)).toBeNull();
    expect(screen.getByTestId(bgTestid.signIn)).toHaveAttribute("href", paths.login);
    expect(joined(server), "it searches only when it is asked to").toEqual([]);
    fireEvent.click(screen.getByTestId(bgTestid.createLobby));
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegroundsLobby("K7Q2XM"));
    }, SLOW);
    expect(server.calls.filter((call) => call.path === "/api/battlegrounds/leaderboard")).toEqual([]);
  });

  it("R10421004 a guest whose ticket is held already takes it up again", async () => {
    keepGuest(KEY);
    serveGuests(true, ({ method, path }) => {
      if (path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true, battlegroundsQueued: true }) };
      return method === "POST" && path === "/api/battlegrounds/queue" ? refusal(409, "already_queued", "You are already in a queue.") : undefined;
    });
    fireEvent.click(await open(bgTestid.queueUnranked));
    await waitFor(() => {
      expect(readWaiting()).toBe("battlegrounds");
    }, SLOW);
    expect(screen.queryByTestId(bgTestid.doorError)).toBeNull();
  });

  it("R10421004 a person picks Ranked or Unranked", async () => {
    const server = serveGuests(true);
    signIn();
    for (const [testid, ranked] of [[bgTestid.queueUnranked, false], [bgTestid.queue, true]] as const) {
      fireEvent.click(await open(testid));
      await waitFor(() => {
        expect(readWaiting()).toBe("battlegrounds");
      }, SLOW);
      expect(joined(server).at(-1)).toEqual({ ranked });
      for (const button of [bgTestid.queue, bgTestid.queueUnranked]) expect(screen.getByTestId(button)).toBeDisabled();
      expect(screen.getAllByTestId(bgTestid.queueStatus)).toHaveLength(1);
      cleanup();
      forgetQueued();
    }
  });
});

describe("the door's custom lobby", () => {
  it("makes one, joins one by its code, and leads back to your own", async () => {
    const server = serve(true, {}, ({ method, path }) =>
      method === "POST" && path === "/api/battlegrounds/lobbies" ? { status: 201, body: { code: "K7Q2XM", link: paths.battlegroundsLobby("K7Q2XM") } } : undefined,
    );
    signIn();
    at(paths.battlegrounds);
    render(<App />);
    fireEvent.click(await found(bgTestid.createLobby));
    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.battlegroundsLobby("K7Q2XM"));
    }, SLOW);
    expect(server.to("POST", "/api/battlegrounds/lobbies")).toHaveLength(1);
    cleanup();

    at(paths.battlegrounds);
    render(<App />);
    fireEvent.change(await found(lobbyTestid.joinInput), { target: { value: "abc" } });
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(await found(bgTestid.doorError)).toHaveTextContent("letters and digits");
    fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q2xm" } });
    expect(screen.queryByTestId(bgTestid.doorError)).toBeNull();
    fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
    expect(window.location.pathname).toBe(paths.battlegroundsLobby("K7Q2XM"));
    cleanup();

    serve(true, {}, ({ method, path }) => (method === "GET" && path === "/api/battlegrounds/lobbies" ? { status: 200, body: { lobby: "K7Q2XM" } } : undefined));
    at(paths.battlegrounds);
    render(<App />);
    expect(await found(bgTestid.myLobby)).toHaveAttribute("href", paths.battlegroundsLobby("K7Q2XM"));
  });
});

describe("R9565000 the ranked queue's Cancel that canceled nothing", () => {
  const POLL_MS = SERIES_POLL_SECONDS * 1000;

  afterEach(() => {
    vi.useRealTimers();
  });

  /**
   * The door on a wait this tab remembers, on a faked poll clock. The account names the Battlegrounds ticket, never
   * the card queue's, until Cancel is answered `cancelled: false`, then what `me.now` says.
   */
  async function cancelTooLate(): Promise<{ now: Partial<MeResponse> }> {
    const me: { now: Partial<MeResponse> } = { now: { queued: false, battlegroundsQueued: true } };
    serve(true, {}, ({ method, path }) => {
      if (path === "/api/auth/me") return { status: 200, body: meBody({ battlegroundsOpen: true, ...me.now }) };
      return path === "/api/battlegrounds/queue" && method === "DELETE" ? { status: 200, body: { cancelled: false } } : undefined;
    });
    signIn();
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("battlegrounds");
    at(paths.battlegrounds);
    render(<App />);
    await found(bgTestid.queue);
    const cancel = await found(menuShellTestid.queueLeave);
    await settle({ advance: 0 });
    fireEvent.click(cancel);
    await waitFor(() => {
      expect(screen.getByTestId(menuShellTestid.queueLeave)).toBeDisabled();
    }, SLOW);
    return me;
  }

  it("R9262002 a wait that ends with no game and no Leave is said to have expired, on the door that saw it", async () => {
    serve(true, { queued: false, battlegroundsQueued: false });
    signIn();
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("battlegrounds");
    at(paths.battlegrounds);
    render(<App />);
    expect(await found(bgTestid.queueStatus)).toHaveTextContent("We'll take you to your game from any screen.");
    for (let read = 0; read < QUEUE_ENDED_AFTER_READS; read += 1) await settle({ advance: POLL_MS });

    expect(readWaiting()).toBeNull();
    expect(screen.getByTestId(bgTestid.queueStatus)).toHaveTextContent("Your queue expired. Find a match to queue again.");
  });

  it("R9565000 with no game, ends with the ticket left and the door not saying it expired", async () => {
    const me = await cancelTooLate();
    me.now = { queued: false, battlegroundsQueued: false };
    for (let read = 0; read < QUEUE_ENDED_AFTER_READS; read += 1) await settle({ advance: POLL_MS });

    expect(readWaiting()).toBeNull();
    expect(screen.queryByTestId(menuShellTestid.queue)).toBeNull();
    expect(screen.getByTestId(bgTestid.queueStatus)).toHaveTextContent("");
  });

  it("R9565000 a read that names the Battlegrounds ticket again gives Cancel back", async () => {
    await cancelTooLate();
    await settle({ advance: POLL_MS });

    expect(screen.getByTestId(menuShellTestid.queueLeave)).toBeEnabled();
    expect(readWaiting()).toBe("battlegrounds");
  });
});

describe("how to play", () => {
  it("is linked from the door and says the crate's own numbers, with no account", async () => {
    serve(true);
    at(paths.battlegrounds);
    render(<App />);
    fireEvent.click(await found(bgTestid.howTo));
    const page = await found(bgTestid.rules);
    const { fuseCopies, unitPrice, sellPrice, damageCaps, damageCapLate, damageUncappedAlive, augmentRounds, heroHealth, topPlaces } = bgConstants();
    expect([...page.querySelectorAll("h2")].map((heading) => heading.textContent)).toEqual(["A round", "Heroes", "The shop", "Triples", "The backrow", "Augments", "Damage", "Tribes", "Words on the cards", "Ranked games"]);
    // #10318: on a panel, never on the room's picture.
    expect(page.querySelectorAll(".panel h2")).toHaveLength(page.querySelectorAll("h2").length);
    expect(page).toHaveTextContent(`${String(fuseCopies)} copies of a Unit`);
    expect(page).toHaveTextContent(`Most Units cost ${String(unitPrice)} gold`);
    expect(page).toHaveTextContent(`rounds ${formatList(augmentRounds.map(String))}`);
    expect(page).toHaveTextContent(`until ${String(damageUncappedAlive)} players are left`);
    expect(page).toHaveTextContent(
      `at most ${String(damageCaps[0]?.[1])} through round ${String(damageCaps[0]?.[0])}, at most ${String(damageCaps[1]?.[1])} through round ${String(damageCaps[1]?.[0])}, and ${String(damageCapLate)} after that`,
    );
    expect(page).toHaveTextContent(`start with ${String(heroHealth)} Health`);
    expect(page).toHaveTextContent(`the top ${String(topPlaces)} pay more`);
    // R9945000: the meanings a card shows, word for word.
    const defined = [...page.querySelectorAll("dd")].map((rule) => rule.textContent);
    expect(defined).toEqual([...Object.values(TRIBES).map((rule) => rule()), ...modeWords().map(({ rule }) => rule)]);
    expect(page).toHaveTextContent(`A Field Spell can be sold for ${String(sellPrice)} gold.`);
  });
});
