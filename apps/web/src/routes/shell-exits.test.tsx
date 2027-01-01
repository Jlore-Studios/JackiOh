// B40: gate errors offer retry, home and sign-out; banned and 404 panels offer home.
// Tests import self-mounting `main.tsx`, stub `fetch`, and assert URL and storage outcomes.
// Fixture sessions omit refresh tokens, so R194 renewal cannot determine these panels.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createRoot } from "react-dom/client";

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { notFoundHtml } from "../../static-pages.ts";
import { activateTestid, landingTestid, shellTestid } from "../auth/testids.ts";
import { resetProficiencySyncForTests } from "../cards/proficiencySync.ts";
import { SITE_ORIGIN, paths } from "../net/navigate.ts";
import { E2E_SESSION_STORAGE_KEY, SESSION_STORAGE_KEY } from "../net/session.ts";
import { at, jsonResponse, meBody, signIn } from "../test/stubServer.ts";

import { DELETE_CONFIRM_WORD, deleteAccountTestid } from "./DeleteAccount.tsx";

const main = await import("../main.tsx");
const { App, Gated } = main;

const SUPABASE_URL = "https://project.supabase.co";
const SUPABASE_KEY = "sb_publishable_test";
const TOKEN = "e2e-token-shell";

/** Lazy routes and stubbed requests can exceed Vitest's default timeout. */
const SLOW = { timeout: 5_000 } as const;

// The stubbed server

type MeAnswer = "active" | "pending" | "banned" | "unauthorized" | "failing" | "unreachable";

let meAnswer: MeAnswer = "active";
let meCalls = 0;
/** The `Authorization` of each `DELETE /api/account`. */
let deletions: (string | null)[] = [];

function meReply(): Promise<Response> {
  switch (meAnswer) {
    case "unreachable":
      return Promise.reject(new TypeError("Failed to fetch"));
    case "failing":
      return Promise.resolve(
        jsonResponse(500, { error: { code: "internal", message: "the server fell over" } }),
      );
    case "unauthorized":
      return Promise.resolve(jsonResponse(401, { error: { code: "unauthorized", message: "sign in first" } }));
    default:
      return Promise.resolve(
        jsonResponse(200, meBody({ profile: { id: "profile-1", status: meAnswer } })),
      );
  }
}

function serve(): void {
  vi.stubGlobal(
    "fetch",
    vi.fn((input: unknown, init?: RequestInit) => {
      const url = typeof input === "string" ? input : String((input as URL).href ?? input);
      if (url.endsWith("/api/auth/me")) {
        meCalls += 1;
        return meReply();
      }
      if (url.endsWith("/api/account") && init?.method === "DELETE") {
        deletions.push(new Headers(init.headers).get("authorization"));
        return Promise.resolve(jsonResponse(204));
      }
      if (url.endsWith("/api/account/activation")) {
        return Promise.resolve(
          jsonResponse(200, { siteKey: null, paused: false }),
        );
      }
      if (url.endsWith("/api/catalog")) return Promise.resolve(jsonResponse(200, { version: "v1", defs: {} }));
      if (url.endsWith("/api/loadout")) {
        return Promise.resolve(jsonResponse(200, { catalogVersion: "v1", loadout: null }));
      }
      if (url.endsWith("/api/collection")) {
        return Promise.resolve(jsonResponse(200, { catalogVersion: "v1", entries: [] }));
      }
      // B34: sign-out revokes at the provider and must never reach a real network.
      if (url.startsWith(`${SUPABASE_URL}/auth/v1/`)) return Promise.resolve(jsonResponse(204));
      return Promise.resolve(
        jsonResponse(404, { error: { code: "not_found", message: `no stub for ${url}` } }),
      );
    }),
  );
}

function renderGated(): void {
  render(
    <Gated>
      {(account) => <p data-testid="opened">{account.token}</p>}
    </Gated>,
  );
}

/** Assert a link's href or a navigation button's resulting URL; jsdom omits native navigation. */
async function expectLeadsTo(element: HTMLElement, path: string): Promise<void> {
  const link = element.closest("a");
  if (link !== null && link.hasAttribute("href")) {
    expect(new URL(link.href, window.location.origin).pathname).toBe(path);
    return;
  }
  fireEvent.click(element);
  await waitFor(() => {
    expect(window.location.pathname).toBe(path);
  }, SLOW);
}

beforeEach(() => {
  vi.stubEnv("VITE_SUPABASE_URL", SUPABASE_URL);
  vi.stubEnv("VITE_SUPABASE_PUBLISHABLE_KEY", SUPABASE_KEY);
  window.localStorage.clear();
  meAnswer = "active";
  meCalls = 0;
  deletions = [];
  serve();
  at("/decks");
});

afterEach(() => {
  cleanup();
  // #1969: the unmount leaves the proficiency sync's release on a timer, which can fire after this file's jsdom
  // is gone and throw `window is not defined`.
  resetProficiencySyncForTests();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("B40 the gate's error panel", () => {
  it.each([
    ["the server answers 500", "failing"],
    ["the server cannot be reached", "unreachable"],
  ] as const)("B40 when %s, it offers gate-retry, gate-home and gate-sign-out", async (_name, answer) => {
    signIn(TOKEN);
    meAnswer = answer;
    renderGated();

    expect(await screen.findByTestId(shellTestid.error, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.retry)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.home)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.signOut)).toBeInTheDocument();
    expect(screen.queryByTestId("opened")).toBeNull();
  });

  it("B40 gate-retry re-reads /api/auth/me and opens the gate when it succeeds", async () => {
    signIn(TOKEN);
    meAnswer = "failing";
    renderGated();
    await screen.findByTestId(shellTestid.error, undefined, SLOW);
    const before = meCalls;

    meAnswer = "active";
    fireEvent.click(screen.getByTestId(shellTestid.retry));

    expect((await screen.findByTestId("opened", undefined, SLOW)).textContent).toBe(TOKEN);
    expect(meCalls).toBeGreaterThan(before);
    expect(screen.queryByTestId(shellTestid.error)).toBeNull();
    expect(window.location.pathname).toBe(paths.decks);
    expect(window.localStorage.getItem(E2E_SESSION_STORAGE_KEY)).not.toBeNull();
  });

  it("B40 gate-retry after an unreachable server opens the gate once the server answers", async () => {
    signIn(TOKEN);
    meAnswer = "unreachable";
    renderGated();
    await screen.findByTestId(shellTestid.error, undefined, SLOW);

    meAnswer = "active";
    fireEvent.click(screen.getByTestId(shellTestid.retry));

    expect(await screen.findByTestId("opened", undefined, SLOW)).toBeInTheDocument();
  });

  it("B40 a retry that fails again keeps the error panel and all three exits", async () => {
    signIn(TOKEN);
    meAnswer = "failing";
    renderGated();
    await screen.findByTestId(shellTestid.error, undefined, SLOW);
    const before = meCalls;

    fireEvent.click(screen.getByTestId(shellTestid.retry));

    await waitFor(() => {
      expect(meCalls).toBeGreaterThan(before);
    }, SLOW);
    expect(await screen.findByTestId(shellTestid.error, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.retry)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.home)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.signOut)).toBeInTheDocument();
    expect(screen.queryByTestId("opened")).toBeNull();
  });

  it("B40 a retry whose read is refused as unauthorised sends the browser to plain /login", async () => {
    signIn(TOKEN);
    meAnswer = "failing";
    render(<App />);
    await screen.findByTestId(shellTestid.error, undefined, SLOW);

    meAnswer = "unauthorized";
    fireEvent.click(screen.getByTestId(shellTestid.retry));

    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.login);
    }, SLOW);
    expect(window.location.search).toBe("");
  });

  it("B40 through the route table, a retry that succeeds opens the gated screen at the same URL", async () => {
    signIn(TOKEN);
    meAnswer = "failing";
    at(paths.activate);
    render(<App />);
    await screen.findByTestId(shellTestid.error, undefined, SLOW);

    meAnswer = "pending";
    fireEvent.click(screen.getByTestId(shellTestid.retry));

    expect(await screen.findByTestId(activateTestid.accountEmail, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(shellTestid.error)).toBeNull();
    expect(window.location.pathname).toBe(paths.activate);
  });

  it("B40 gate-home leads to the landing page", async () => {
    signIn(TOKEN);
    meAnswer = "failing";
    render(<App />);
    await screen.findByTestId(shellTestid.error, undefined, SLOW);

    await expectLeadsTo(screen.getByTestId(shellTestid.home), paths.landing);
  });

  it("B40 gate-sign-out clears both session keys; the panel alone signs nobody out", async () => {
    signIn(TOKEN);
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    meAnswer = "failing";
    renderGated();
    await screen.findByTestId(shellTestid.error, undefined, SLOW);
    expect(window.sessionStorage.getItem(SESSION_STORAGE_KEY)).not.toBeNull();
    expect(window.localStorage.getItem(E2E_SESSION_STORAGE_KEY)).not.toBeNull();

    fireEvent.click(screen.getByTestId(shellTestid.signOut));

    await waitFor(() => {
      expect(window.sessionStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
      expect(window.localStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
      expect(window.localStorage.getItem(E2E_SESSION_STORAGE_KEY)).toBeNull();
    }, SLOW);
  });
});

describe("B40 the banned panel", () => {
  it("B40 offers gate-home and gate-sign-out, and never opens the gate", async () => {
    signIn(TOKEN);
    meAnswer = "banned";
    renderGated();

    expect(await screen.findByTestId(shellTestid.home, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(shellTestid.signOut)).toBeInTheDocument();
    expect(screen.queryByTestId("opened")).toBeNull();
  });

  it("B40 gate-home on the banned panel leads to the landing page", async () => {
    signIn(TOKEN);
    meAnswer = "banned";
    render(<App />);

    await expectLeadsTo(await screen.findByTestId(shellTestid.home, undefined, SLOW), paths.landing);
  });

  it("B40 gate-sign-out on the banned panel clears both session keys", async () => {
    signIn(TOKEN);
    window.localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
    meAnswer = "banned";
    renderGated();

    fireEvent.click(await screen.findByTestId(shellTestid.signOut, undefined, SLOW));

    await waitFor(() => {
      expect(window.sessionStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
      expect(window.localStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
      expect(window.localStorage.getItem(E2E_SESSION_STORAGE_KEY)).toBeNull();
    }, SLOW);
  });
});

describe("R10222004 a banned player's way to delete the account", () => {
  it("R10222004 the banned panel deletes the account once the word is typed, and signs the device out", async () => {
    signIn(TOKEN);
    meAnswer = "banned";
    renderGated();

    fireEvent.click(await screen.findByTestId(deleteAccountTestid.deleteStart, undefined, SLOW));
    expect(screen.getByTestId(deleteAccountTestid.deleteConfirm), "not before the word").toBeDisabled();
    fireEvent.change(screen.getByTestId(deleteAccountTestid.deleteInput), { target: { value: DELETE_CONFIRM_WORD } });
    fireEvent.click(screen.getByTestId(deleteAccountTestid.deleteConfirm));

    await waitFor(() => {
      expect(window.sessionStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
      expect(window.localStorage.getItem(SESSION_STORAGE_KEY)).toBeNull();
    }, SLOW);
    expect(deletions).toEqual([`Bearer ${TOKEN}`]);
    expect(screen.queryByTestId("opened")).toBeNull();
  });

  it("R10222004 a pending player's panel offers no deletion of its own", async () => {
    signIn(TOKEN);
    meAnswer = "pending";
    renderGated();

    await waitFor(() => {
      expect(window.location.pathname).toBe(paths.activate);
    }, SLOW);
    expect(screen.queryByTestId(deleteAccountTestid.deleteStart)).toBeNull();
  });
});

describe("B40 the 404 panel", () => {
  it.each(["/nope", "/decks/extra", "/login/again"])(
    "B40 %s renders not-found in a player's words, and offers not-found-home",
    async (path) => {
      at(path);
      render(<App />);

      const panel = await screen.findByTestId(shellTestid.notFound, undefined, SLOW);
      expect(panel.textContent).toMatch(/That page doesn.t exist\./);
      expect(panel.textContent).not.toMatch(/no route for/i);
      expect(panel.querySelector("code")?.textContent).toBe(path);
      expect(screen.getByTestId(shellTestid.notFoundHome)).toBeInTheDocument();
      expect(window.location.pathname).toBe(path);
    },
  );

  it("B40 not-found-home leads to the landing page", async () => {
    at("/nope");
    render(<App />);

    const home = await screen.findByTestId(shellTestid.notFoundHome, undefined, SLOW);
    await expectLeadsTo(home, paths.landing);
  });

  it("B40 following not-found-home through the route table shows the landing page", async () => {
    at("/nope");
    render(<App />);

    const home = await screen.findByTestId(shellTestid.notFoundHome, undefined, SLOW);
    const link = home.closest("a");
    // Emulate link navigation, which jsdom omits.
    if (link !== null && link.hasAttribute("href")) at(new URL(link.href).pathname);
    fireEvent.click(home);
    if (link !== null && link.hasAttribute("href")) window.dispatchEvent(new PopStateEvent("popstate"));

    expect(await screen.findByTestId(landingTestid.root, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(shellTestid.notFound)).toBeNull();
  });

  it("R3127000 a cold load of an unknown path draws not-found on the first render: no wait, no sign-in", () => {
    at("/nope");
    render(<App />);

    // Synchronously: nothing before the 404 (the gate's wait, the engine's, a sign-in prompt).
    expect(screen.getByTestId(shellTestid.notFound)).toBeInTheDocument();
    expect(screen.queryByTestId(shellTestid.loading)).toBeNull();
    expect(screen.queryByTestId(shellTestid.engineLoading)).toBeNull();
    expect(screen.queryByText("Sign in to continue.")).toBeNull();
    expect(meCalls).toBe(0);
  });

  it("R3127000 the client replaces the static fallback in #root", async () => {
    // The page Cloudflare serves, whose #root holds the fallback until the entry script starts.
    const built = new DOMParser().parseFromString(
      notFoundHtml(readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../../index.html"), "utf8"), SITE_ORIGIN),
      "text/html",
    );
    const host = document.createElement("div");
    host.id = "root";
    host.innerHTML = built.querySelector("#root")?.innerHTML ?? "";
    document.body.append(host);
    expect(host.querySelector(`[data-testid="${shellTestid.notFoundStatic}"]`)).not.toBeNull();
    expect(host.querySelectorAll(".cf")).toHaveLength(3);

    at("/nope");
    const root = createRoot(host);
    await act(async () => {
      root.render(<App />);
    });
    try {
      await screen.findByTestId(shellTestid.notFound, undefined, SLOW);
      expect(host.querySelector(`[data-testid="${shellTestid.notFoundStatic}"]`)).toBeNull();
      expect(host.querySelectorAll(".shell-panel")).toHaveLength(1);
      expect(host.querySelector(".not-found-path")?.textContent).toBe("/nope");
    } finally {
      await act(async () => {
        root.unmount();
      });
      host.remove();
    }
  });
});

describe("B40 test ids", () => {
  it("B40 main.tsx re-exports shellTestid exactly as auth/testids.ts defines it", () => {
    expect(main.shellTestid).toEqual(shellTestid);
  });
});
