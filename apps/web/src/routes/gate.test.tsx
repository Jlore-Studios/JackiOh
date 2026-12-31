// `main.tsx`: the route table and SPEC §9.4's gate, through the real modules, with
// `window.location.pathname` as the answer because that is what specs 09 and 10 read. The gate
// enforces nothing (CLAUDE.md rule 7; the server 403s `account_pending` at every door): asserted
// here is only that the browser is sent to the screen §9.4 says the account may see.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

import { announceAccountChange } from "../net/gate.ts";
import { readQueued, rememberQueued } from "../net/liveGame.ts";
import { READ_CACHE_FRESH_MS, cachedRead, expireRead } from "../net/readCache.ts";
import { tokenFromProtocols } from "../net/socketProtocols.ts";
import { SKELETON_DELAY_MS } from "../skeleton/Skeleton.tsx";
import { expectSkeleton } from "../test/skeleton.ts";
import { at, jsonResponse, meBody, signIn } from "../test/stubServer.ts";

// `main.tsx` mounts itself except under vitest (the guard at its foot): if vitest ever stops
// reporting `MODE === "test"`, this fails instead of the suite silently double-mounting.
it("vitest runs in MODE=test, which is what main.tsx's mount guard keys on", () => {
  expect(import.meta.env.MODE).toBe("test");
});

const { App, Gated, Loading, redirectFor, resetUsernamePromptForTests } = await import("../main.tsx");

// the stubbed server

type Status = "pending" | "active" | "banned";

/** R1435: the caller's own username on `/api/auth/me`; omitted, as a server before it would. */
type OwnUsername = { name: string; nextChangeAt: number | null; promptOwed: boolean };

/** Stub `/api/auth/me` (and the catalog the match route reads) for one account status. */
function serveAs(status: Status | "unauthorized", username?: OwnUsername): void {
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown) => {
      const url = String(input);
      if (url.endsWith("/api/auth/me")) {
        if (status === "unauthorized") {
          return Promise.resolve(
            jsonResponse(401, { error: { code: "unauthorized", message: "sign in first" } }),
          );
        }
        const me = meBody({ profile: { id: "profile-1", status }, username });
        return Promise.resolve(jsonResponse(200, me));
      }
      if (url.endsWith("/api/catalog")) {
        return Promise.resolve(jsonResponse(200, { version: "v1", defs: {} }));
      }
      // The reads `/decks` makes, so this file asserts the gate, not a deckbuilder failing to load.
      if (url.endsWith("/api/loadout")) {
        return Promise.resolve(jsonResponse(200, { catalogVersion: "v1", loadout: null }));
      }
      if (url.endsWith("/api/collection")) {
        return Promise.resolve(jsonResponse(200, { catalogVersion: "v1", entries: [] }));
      }
      if (url.endsWith("/api/account/activation")) {
        return Promise.resolve(jsonResponse(200, { siteKey: null, paused: false }));
      }
      return Promise.resolve(
        jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }),
      );
    }),
  );
}

/** A lazily-imported route chunk plus a stubbed round trip can outrun testing-library's 1 s default. */
const SLOW = { timeout: 5_000 } as const;

/**
 * The gate has answered and the gated screen has mounted: `gate-loading` is both the gate's panel
 * and the Suspense fallback. Not the screen's own markup: other tasks own `/decks` and `/invite`.
 */
async function gateOpened(): Promise<void> {
  await waitFor(() => {
    expect(screen.queryByTestId("gate-loading")).toBeNull();
  }, SLOW);
}

function pathname(): string {
  return window.location.pathname;
}

beforeEach(() => {
  window.localStorage.clear();
  resetUsernamePromptForTests();
  at("/");
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

// redirectFor: the whole decision, with no DOM in the way

describe("redirectFor", () => {
  it("sends an account with no session to /login", () => {
    expect(redirectFor({ kind: "anonymous" }, false)).toBe("/login");
    expect(redirectFor({ kind: "anonymous" }, true)).toBe("/login");
  });

  it("sends a session the provider refused to renew to /login?reason=expired, and nothing else in the query", () => {
    expect(redirectFor({ kind: "anonymous", reason: "expired" }, false)).toBe("/login?reason=expired");
    expect(redirectFor({ kind: "anonymous", reason: "expired" }, true)).toBe("/login?reason=expired");
  });

  it("sends a pending account to the activation screen (§9.4)", () => {
    const me = meBody({ profile: { id: "profile-1", status: "pending" } });
    const pending = { kind: "ready", token: "t", me } as const;
    expect(redirectFor(pending, false)).toBe("/activate");
  });

  it("leaves a pending account on /invite: that is the one screen §9.4 allows it", () => {
    const me = meBody({ profile: { id: "profile-1", status: "pending" } });
    const pending = { kind: "ready", token: "t", me } as const;
    expect(redirectFor(pending, true)).toBeNull();
  });

  it("leaves an active account alone", () => {
    const active = { kind: "ready", token: "t", me: meBody() } as const;
    expect(redirectFor(active, false)).toBeNull();
    expect(redirectFor(active, true)).toBeNull();
  });

  it("holds a loading account where it is: a redirect on an unanswered /api/auth/me would flap", () => {
    expect(redirectFor({ kind: "loading" }, false)).toBeNull();
    expect(redirectFor({ kind: "error", message: "offline" }, false)).toBeNull();
  });
});

// the three redirect outcomes, through the real route table

describe("the gate, as specs 09 and 10 read it", () => {
  it("anonymous: /decks sends the browser to /login", async () => {
    serveAs("active"); // Never reached: there is no session to send.
    at("/decks");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/login");
    }, SLOW);
  });

  it("anonymous: /collection sends the browser to /login", async () => {
    serveAs("active"); // Never reached: there is no session to send.
    at("/collection");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/login");
    }, SLOW);
  });

  it("anonymous: /shop sends the browser to /login", async () => {
    serveAs("active"); // Never reached: there is no session to send.
    at("/shop");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/login");
    }, SLOW);
  });

  it("a token the server no longer accepts is the same as having none", async () => {
    signIn("stale");
    serveAs("unauthorized");
    at("/play");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/login");
    }, SLOW);
  });

  it("spec 10: a pending account visiting /decks lands on /activate", async () => {
    signIn();
    serveAs("pending");
    at("/decks");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/activate");
    }, SLOW);
    await gateOpened();
  });

  it("spec 10: a pending account visiting /shop lands on /activate", async () => {
    signIn();
    serveAs("pending");
    at("/shop");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/activate");
    }, SLOW);
    await gateOpened();
  });

  it("spec 10: /activate is reachable by a pending account and stays put", async () => {
    signIn();
    serveAs("pending");
    at("/activate");
    render(<App />);
    await gateOpened();
    expect(pathname()).toBe("/activate");
  });

  it("spec 09 and 10: an active account stays on /decks, neither on /login nor on /activate", async () => {
    signIn();
    serveAs("active");
    at("/decks");
    render(<App />);
    await gateOpened();
    expect(pathname()).toBe("/decks");
    expect(pathname()).not.toBe("/login");
    expect(pathname()).not.toBe("/activate");
  });

  describe("R10423004 the old /invite link", () => {
    it.each([
      ["pending", "/activate"],
      ["active", "/play"],
      ["unauthorized", "/login"],
    ] as const)("takes a %s account to %s", async (status, to) => {
      signIn();
      serveAs(status);
      at("/invite");
      render(<App />);
      await waitFor(() => {
        expect(pathname()).toBe(to);
      }, SLOW);
      await gateOpened();
      expect(pathname()).toBe(to);
    });
  });

  it("holds the screen while /api/auth/me is in flight, instead of guessing", async () => {
    signIn();
    serveAs("active");
    at("/decks");
    render(
      <Gated>
        {() => (
          <p>the gate opened</p>
        )}
      </Gated>,
    );
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
    expectSkeleton(screen.getByTestId("gate-loading"), "panel");
    expect(pathname()).toBe("/decks");

    expect(await screen.findByText("the gate opened", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    expect(screen.queryByText("Checking your account…")).toBeNull();
  });
});

describe("R2108000 the shell's wait", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("R2108000 a wait drawn as a skeleton keeps its panel hidden until SKELETON_DELAY_MS", () => {
    vi.useFakeTimers();
    render(<Loading what="Checking your account…" slow skeleton="panel" />);
    const panel = screen.getByTestId("gate-loading").closest(".shell-panel");
    expect(panel).toHaveAttribute("data-shown", "false");
    act(() => {
      vi.advanceTimersByTime(SKELETON_DELAY_MS - 1);
    });
    expect(panel).toHaveAttribute("data-shown", "false");
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(panel).toHaveAttribute("data-shown", "true");
  });

  it("R2108000 a sentence that waits on nothing shows at once", () => {
    render(<Loading what="Sign in to continue." />);
    expect(screen.getByTestId("gate-loading").closest(".shell-panel")).toHaveAttribute("data-shown", "true");
  });

  it("R2108000 the shell's panel is headed by the logo on the tavern's wood, both shown only with the panel", () => {
    render(<Loading what="Checking your account…" slow skeleton="panel" />);
    const heading = screen.getByRole("heading", { level: 1, name: "JackiOh" });
    const logo = heading.querySelector("img");
    expect(logo).toHaveAttribute("src", "/brand/jackioh-logo-stacked.svg");
    expect(heading.closest(".shell-panel")).toBe(screen.getByTestId("gate-loading").closest(".shell-panel"));

    const here = dirname(fileURLToPath(import.meta.url));
    expect(readFileSync(join(here, "..", "..", "public", "brand", "jackioh-logo-stacked.svg"), "utf8")).toContain("<svg");
    const css = readFileSync(join(here, "..", "auth", "tavern.css"), "utf8")
      .replace(/\/\*[\s\S]*?\*\//g, "")
      .replace(/\s+/g, " ");
    expect(css).toContain('.tavern.shell-panel[data-shown="false"] :is(.panel, .shell-panel__brand) { visibility: hidden; }');
    // The wood is drawn only on a panel that shows, never on one still waiting out SKELETON_DELAY_MS.
    const wood = css.indexOf("repeating-linear-gradient( 180deg, var(--tavern-wood) 0 var(--plank)");
    expect(wood).toBeGreaterThan(-1);
    const rule = css.lastIndexOf("{", wood);
    expect(css.slice(css.lastIndexOf("}", rule) + 1, rule).trim()).toBe('.tavern.shell-panel[data-shown="true"]');
  });
});

// the username prompt (R1435)

describe("R1435 the username prompt at the gate", () => {
  const OWED: OwnUsername = { name: "Player#7", nextChangeAt: null, promptOwed: true };

  it("R1435 an active account that owes the prompt meets it before the screen it asked for", async () => {
    signIn();
    serveAs("active", OWED);
    at("/decks");
    render(<App />);

    const prompt = await screen.findByTestId("username-prompt", undefined, SLOW);
    expect(prompt).toHaveTextContent("You're Player#7 for now.");
    expect(screen.getByTestId("username-prompt-skip")).toBeInTheDocument();
    expect(pathname(), "the prompt stands in place, it does not move the browser").toBe("/decks");
  });

  it("R1435 the prompt stands in front of a gated screen's own content", async () => {
    signIn();
    serveAs("active", OWED);
    render(<Gated>{() => <p>the gate opened</p>}</Gated>);

    expect(await screen.findByTestId("username-prompt", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("the gate opened")).toBeNull();
  });

  it("R1435 an active account that has picked or skipped goes straight through", async () => {
    signIn();
    serveAs("active", { ...OWED, promptOwed: false });
    render(<Gated>{() => <p>the gate opened</p>}</Gated>);

    expect(await screen.findByText("the gate opened", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });

  it("R1435 a server that sends no username owes no prompt", async () => {
    signIn();
    serveAs("active");
    render(<Gated>{() => <p>the gate opened</p>}</Gated>);

    expect(await screen.findByText("the gate opened", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });

  it("R1435 a re-read that finds the prompt owed once the screen is up leaves the screen in place", async () => {
    signIn();
    serveAs("active");
    render(<Gated>{({ me }) => <p>{me.username === undefined ? "the gate opened" : "the gate read again"}</p>}</Gated>);
    expect(await screen.findByText("the gate opened", undefined, SLOW)).toBeInTheDocument();

    // A background re-read that now owes the prompt: the screen takes the new read and stays.
    serveAs("active", OWED);
    announceAccountChange();
    expect(await screen.findByText("the gate read again", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });

  it("R1435 a screen shown to the account keeps the prompt off every screen after it on the page", async () => {
    signIn();
    serveAs("active");
    render(<Gated>{() => <p>the first screen</p>}</Gated>);
    expect(await screen.findByText("the first screen", undefined, SLOW)).toBeInTheDocument();
    cleanup();

    // The server now owes the prompt, and the player moves on (the match a queue just paired). R3206000:
    // after the window; inside it the next screen opens on the kept answer and sends no read.
    expireRead("e2e-token", "/api/auth/me");
    serveAs("active", OWED);
    render(<Gated>{({ me }) => <p>{me.username?.promptOwed === true ? "the next screen" : "a stale read"}</p>}</Gated>);
    expect(await screen.findByText("the next screen", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });

  it("R1435 an account in a match or a Conquest series goes to its screen, prompt owed or not", async () => {
    for (const playing of [{ currentMatchId: "m-1" }, { currentSeriesId: "s-1" }]) {
      signIn();
      vi.stubGlobal(
        "fetch",
        vi.fn((input: unknown) =>
          String(input).endsWith("/api/auth/me")
            ? Promise.resolve(jsonResponse(200, { ...meBody({ username: OWED }), ...playing }))
            : Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: "no stub" } })),
        ),
      );
      render(<Gated>{() => <p>the board</p>}</Gated>);
      expect(await screen.findByText("the board", undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId("username-prompt")).toBeNull();
      cleanup();
      resetUsernamePromptForTests();
    }
  });

  it("R1435 a skip opens the screen, even when the read of the account after it fails", async () => {
    signIn();
    let skipped = false;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        const url = String(input);
        if (url.endsWith("/api/username/skip")) {
          skipped = true;
          return Promise.resolve(jsonResponse(200, { username: { ...OWED, promptOwed: false } }));
        }
        if (url.endsWith("/api/auth/me") && !skipped) return Promise.resolve(jsonResponse(200, meBody({ username: OWED })));
        return Promise.resolve(jsonResponse(503, { error: { code: "internal", message: "down" } }));
      }),
    );
    render(<Gated>{() => <p>the gate opened</p>}</Gated>);
    fireEvent.click(await screen.findByTestId("username-prompt-skip", undefined, SLOW));

    expect(await screen.findByText("the gate opened", undefined, SLOW)).toBeInTheDocument();
    expect(skipped).toBe(true);
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });

  it("R1435 a redemption on a screen open to the pending account is followed by the prompt", async () => {
    signIn();
    serveAs("pending");
    render(<Gated allowPending>{() => <p>the activation screen</p>}</Gated>);
    expect(await screen.findByText("the activation screen", undefined, SLOW)).toBeInTheDocument();

    serveAs("active", OWED);
    announceAccountChange();
    expect(await screen.findByTestId("username-prompt", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByText("the activation screen")).toBeNull();
  });

  it("R1435 a pending account sees only the activation screen, never the prompt", async () => {
    signIn();
    serveAs("pending", OWED);
    at("/decks");
    render(<App />);

    await waitFor(() => {
      expect(pathname()).toBe("/activate");
    }, SLOW);
    await gateOpened();
    expect(await screen.findByTestId("activate-account-email", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("username-prompt")).toBeNull();
  });
});

// routes that need no gate

describe("the route table", () => {
  it("/login is ungated: it is the door the gate sends people to", async () => {
    at("/login");
    render(<App />);
    expect(await screen.findByTestId("login-submit", undefined, SLOW)).toBeInTheDocument();
    expect(pathname()).toBe("/login");
  });

  it("an unknown path is a 404 panel, not a redirect", async () => {
    at("/nope");
    render(<App />);
    expect(await screen.findByText(/that page doesn.t exist/i, undefined, SLOW)).toBeInTheDocument();
    expect(pathname()).toBe("/nope");
  });
});

// /match/<id>

describe("/match/<id>", () => {
  /** The match route opens a real `WebSocket`; jsdom has one and nothing to connect it to. */
  class StubSocket {
    static opened: string[] = [];
    static offered: (readonly string[])[] = [];
    readyState = 0;
    onopen: ((event: unknown) => void) | null = null;
    onmessage: ((event: { data: unknown }) => void) | null = null;
    onclose: ((event: { code: number; reason: string; wasClean: boolean }) => void) | null = null;
    onerror: ((event: unknown) => void) | null = null;
    constructor(url: string, protocols: readonly string[] = []) {
      StubSocket.opened.push(url);
      StubSocket.offered.push(protocols);
    }
    send(): void {}
    close(): void {}
  }

  beforeEach(() => {
    StubSocket.opened = [];
    StubSocket.offered = [];
    vi.stubGlobal("WebSocket", StubSocket);
  });

  it("routes the id out of the path and opens a socket for it", async () => {
    signIn("tok-1");
    serveAs("active");
    at("/match/m-42");
    render(<App />);

    expect(await screen.findByTestId("match-connecting", undefined, SLOW)).toBeInTheDocument();
    expect(pathname()).toBe("/match/m-42");
    await waitFor(() => {
      expect(StubSocket.opened.length).toBeGreaterThan(0);
    }, SLOW);
    // `ws_server.rs` reads the match from `?matchId=` and the token from the offered subprotocols
    // (R1379000): a browser cannot put it on a handshake header, and an address is kept by logs.
    const url = StubSocket.opened[0] ?? "";
    expect(url).toContain("matchId=m-42");
    expect(url).not.toContain("token=");
    expect(tokenFromProtocols(StubSocket.offered[0] ?? [])).toBe("tok-1");
  });

  it("R765 a tab queued on /play is taken from any other screen to its game once the queue pairs it", async () => {
    signIn("tok-1");
    rememberQueued("bo1");
    let paired = false;
    vi.stubGlobal(
      "fetch",
      vi.fn((input: unknown) => {
        const url = String(input);
        if (url.endsWith("/api/auth/me")) {
          return Promise.resolve(jsonResponse(200, { ...meBody(), currentMatchId: paired ? "m-77" : null }));
        }
        if (url.endsWith("/api/catalog")) return Promise.resolve(jsonResponse(200, { version: "v1", defs: {} }));
        return Promise.resolve(jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }));
      }),
    );
    at("/");
    render(<App />);
    expect(await screen.findByTestId("landing", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("queue-found")).toBeNull();

    paired = true;
    expect(await screen.findByTestId("queue-found", undefined, { timeout: 10_000 })).toHaveTextContent("Match found!");
    expect(readQueued(), "paired: out of the queue").toBeNull();
    await waitFor(() => {
      expect(pathname()).toBe("/match/m-77");
    }, SLOW);
    expect(await screen.findByTestId("match-connecting", undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId("queue-found")).toBeNull();
  });

  it("a pending account cannot reach a match either (§9.4: 'no ... queue or match')", async () => {
    signIn();
    serveAs("pending");
    at("/match/m-42");
    render(<App />);
    await waitFor(() => {
      expect(pathname()).toBe("/activate");
    }, SLOW);
    expect(StubSocket.opened).toEqual([]);
  });
});

// ---------------------------------------------------------------------------------------------
// R2630000: a new screen's gate opens on the page's last answer
// ---------------------------------------------------------------------------------------------

describe("R2630000 a screen opens on the page's last read of the account", () => {
  /** How many times the page has asked `/api/auth/me`. */
  function meReads(): number {
    return vi.mocked(globalThis.fetch).mock.calls.filter(([input]) => String(input).endsWith("/api/auth/me")).length;
  }

  it("R2630000 the next screen opens at once on the account the last one read, and reads it again behind it", async () => {
    signIn();
    serveAs("active");
    render(<Gated>{() => <p>the first screen</p>}</Gated>);
    expect(await screen.findByText("the first screen", undefined, SLOW)).toBeInTheDocument();
    cleanup();

    // R3206000: inside the window the read behind it is not sent; this is the answer an old page left.
    expireRead("e2e-token", "/api/auth/me");
    const before = meReads();
    render(<Gated>{() => <p>the next screen</p>}</Gated>);
    // No "Checking your account…" in between: the screen is there in the first render.
    expect(screen.getByText("the next screen")).toBeInTheDocument();
    expect(screen.queryByTestId("gate-loading")).toBeNull();
    await waitFor(() => {
      expect(meReads()).toBe(before + 1);
    }, SLOW);
    expect(screen.getByText("the next screen")).toBeInTheDocument();
  });

  it("R2630000 a pending account, or one owing the username prompt, waits for the read on every screen", async () => {
    signIn();
    serveAs("pending");
    render(<Gated allowPending>{() => <p>the activation screen</p>}</Gated>);
    expect(await screen.findByText("the activation screen", undefined, SLOW)).toBeInTheDocument();
    cleanup();
    render(<Gated allowPending>{() => <p>the activation screen again</p>}</Gated>);
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
    expect(await screen.findByText("the activation screen again", undefined, SLOW)).toBeInTheDocument();
    cleanup();

    serveAs("active", { name: "Player#7", nextChangeAt: null, promptOwed: true });
    render(<Gated>{() => <p>a screen behind the prompt</p>}</Gated>);
    expect(await screen.findByTestId("username-prompt", undefined, SLOW)).toBeInTheDocument();
    cleanup();
    render(<Gated>{() => <p>another screen behind the prompt</p>}</Gated>);
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
  });

  it("R2630000 an account change announced on the page makes the next screen wait for the read", async () => {
    signIn();
    serveAs("active");
    render(<Gated>{() => <p>the first screen</p>}</Gated>);
    expect(await screen.findByText("the first screen", undefined, SLOW)).toBeInTheDocument();

    // An account activated, the terms agreed, a username picked: the kept answer goes with it.
    announceAccountChange();
    cleanup();
    render(<Gated>{() => <p>the next screen</p>}</Gated>);
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
    expect(await screen.findByText("the next screen", undefined, SLOW)).toBeInTheDocument();
  });

  it("R2630000 the answer is kept by the commit that shows it, so no late effect undoes a change announced after", async () => {
    signIn();
    serveAs("active");
    // Looked at in the microtask after the commit that draws the screen, before any later task: a
    // change announced there must not be undone by a kept answer written behind it.
    let keptWhenShown: unknown = "never shown";
    const observer = new MutationObserver(() => {
      if (keptWhenShown === "never shown" && screen.queryByText("the first screen") !== null) {
        keptWhenShown = cachedRead("e2e-token", "/api/auth/me");
      }
    });
    observer.observe(document.body, { childList: true, subtree: true });
    render(<Gated>{() => <p>the first screen</p>}</Gated>);
    expect(await screen.findByText("the first screen", undefined, SLOW)).toBeInTheDocument();
    observer.disconnect();
    expect(keptWhenShown).toMatchObject({ profile: { status: "active" } });
  });
});

describe("R3206000 a screen inside the window sends no /api/auth/me read", () => {
  const T0 = 1_800_000_000_000;

  function meReads(): number {
    return vi.mocked(globalThis.fetch).mock.calls.filter(([input]) => String(input).endsWith("/api/auth/me")).length;
  }

  /** A screen the gate opens, the requests it makes given time to be sent, and the page left again. */
  async function visit(label: string, options: { allowPending?: boolean } = {}): Promise<void> {
    render(<Gated allowPending={options.allowPending}>{() => <p>{label}</p>}</Gated>);
    expect(await screen.findByText(label, undefined, SLOW)).toBeInTheDocument();
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
  }

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(T0);
    signIn();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R3206000 the next screen inside the window sends no /api/auth/me read", async () => {
    serveAs("active");
    await visit("the first screen");
    cleanup();
    expect(meReads()).toBe(1);

    vi.setSystemTime(T0 + READ_CACHE_FRESH_MS - 1);
    render(<Gated>{() => <p>the next screen</p>}</Gated>);
    expect(screen.getByText("the next screen"), "open at once, as R2630000 has it").toBeInTheDocument();
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });
    expect(screen.getByText("the next screen")).toBeInTheDocument();
    expect(meReads(), "nothing behind it").toBe(1);
  });

  it("R3206000 a screen after the window reads again", async () => {
    serveAs("active");
    await visit("the first screen");
    cleanup();

    vi.setSystemTime(T0 + READ_CACHE_FRESH_MS);
    render(<Gated>{() => <p>the next screen</p>}</Gated>);
    expect(screen.getByText("the next screen"), "still open at once on the old answer").toBeInTheDocument();
    await waitFor(() => {
      expect(meReads()).toBe(2);
    }, SLOW);
  });

  it("R3206000 a screen that opened on the kept answer does not extend the window", async () => {
    serveAs("active");
    await visit("the first screen");
    cleanup();

    const thirtySeconds = 30_000;
    vi.setSystemTime(T0 + thirtySeconds);
    await visit("the second screen");
    cleanup();
    expect(meReads(), "inside the window").toBe(1);

    vi.setSystemTime(T0 + READ_CACHE_FRESH_MS + thirtySeconds / 2);
    render(<Gated>{() => <p>the third screen</p>}</Gated>);
    await waitFor(() => {
      expect(meReads(), "the second screen did not make the answer younger").toBe(2);
    }, SLOW);
  });

  it("R3206000 a pending account, and one owing the username prompt, reads on every screen", async () => {
    serveAs("pending");
    await visit("the activation screen", { allowPending: true });
    cleanup();
    render(<Gated allowPending>{() => <p>the activation screen again</p>}</Gated>);
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
    expect(await screen.findByText("the activation screen again", undefined, SLOW)).toBeInTheDocument();
    expect(meReads()).toBe(2);
    cleanup();

    serveAs("active", { name: "Player#7", nextChangeAt: null, promptOwed: true });
    render(<Gated>{() => <p>a screen behind the prompt</p>}</Gated>);
    expect(await screen.findByTestId("username-prompt", undefined, SLOW)).toBeInTheDocument();
    cleanup();
    render(<Gated>{() => <p>another screen behind the prompt</p>}</Gated>);
    expect(screen.getByTestId("gate-loading")).toBeInTheDocument();
    await waitFor(() => {
      expect(meReads(), "each screen asked").toBe(2);
    }, SLOW);
  });

  it("R3206000 an account change announced inside the window makes the next screen read", async () => {
    serveAs("active");
    await visit("the first screen");
    announceAccountChange();
    cleanup();

    render(<Gated>{() => <p>the next screen</p>}</Gated>);
    expect(await screen.findByText("the next screen", undefined, SLOW)).toBeInTheDocument();
    expect(meReads()).toBe(2);
  });
});
