// R3156000 (#3156): the Dev button; R7327000: in every menu screen's top bar; R9832000: on a phone too.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { jlorePillTestid } from "../economy/JlorePill.tsx";
import type { MeResponse } from "../net/api.ts";
import type { Account } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { menuShellTestid } from "../shell/testids.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { DevButton, devButtonTestid } from "./DevButton.tsx";
import { devToolsTestid } from "./DevTools.tsx";

const { App } = await import("../main.tsx");

const TOKEN = "token-1";
const SLOW = { timeout: 8_000 } as const;

function me(isDev: boolean | undefined): MeResponse {
  return {
    profile: { id: "d0000000-0000-4000-8000-000000003156", status: "active" },
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId: null,
    email: "dev@example.test",
    ...(isDev === undefined ? {} : { isDev }),
  };
}

function ready(isDev: boolean | undefined): Account {
  return { kind: "ready", token: TOKEN, me: me(isDev) };
}

/** A phone's window: 375 px wide with a coarse pointer, every other query as the setup answers it. */
function screenIsPhone(): void {
  const original = window.matchMedia;
  vi.stubGlobal("matchMedia", (query: string): MediaQueryList => {
    const phone = /pointer: coarse|hover: none|max-width/.test(query);
    return phone ? ({ ...original(query), media: query, matches: true } as MediaQueryList) : original(query);
  });
}

beforeEach(() => {
  // The Dev tools read the held quests when they open.
  vi.stubGlobal(
    "fetch",
    vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        text: () => Promise.resolve(JSON.stringify({ quests: [], nextDueAt: null })),
      } as unknown as Response),
    ),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("R3156000 the front screen's Dev button", () => {
  it("R3156000 shows for a dev account and opens the Dev tools in a dialog", async () => {
    render(<DevButton account={ready(true)} />);
    const button = screen.getByTestId(devButtonTestid.button);
    expect(button).toHaveTextContent("Dev");
    expect(button).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByTestId(devButtonTestid.panel)).toBeNull();

    await userEvent.click(button);
    const panel = screen.getByTestId(devButtonTestid.panel);
    expect(panel).toHaveAttribute("role", "dialog");
    expect(panel).toHaveAttribute("aria-modal", "true");
    expect(button).toHaveAttribute("aria-expanded", "true");
    expect(button).toHaveAttribute("aria-controls", panel.id);
    expect(within(panel).getByRole("heading", { name: "Dev tools" })).toBeInTheDocument();
    expect(await within(panel).findByTestId(devToolsTestid.panel)).toBeInTheDocument();
    expect(within(panel).getByTestId(devToolsTestid.unlockCosmetics)).toHaveTextContent("Unlock all cosmetics");
    expect(within(panel).getByTestId(devToolsTestid.fill)).toBeInTheDocument();
  });

  it("R7327000 wears the top bar's one skin, marked a dev's", () => {
    render(<DevButton account={ready(true)} />);
    expect(screen.getByTestId(devButtonTestid.button)).toHaveClass("top-bar-button", "top-bar-button--text", "dev-button");
  });

  it("R3156000 Escape, the close button and the scrim each close it, and the focus goes back to the button", async () => {
    render(<DevButton account={ready(true)} />);
    const button = screen.getByTestId(devButtonTestid.button);

    await userEvent.click(button);
    await waitFor(() => {
      expect(screen.getByTestId(devButtonTestid.close)).toHaveFocus();
    });
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByTestId(devButtonTestid.panel)).toBeNull();
    expect(button).toHaveFocus();

    await userEvent.click(button);
    await userEvent.click(screen.getByTestId(devButtonTestid.close));
    expect(screen.queryByTestId(devButtonTestid.panel)).toBeNull();
    expect(button).toHaveFocus();

    await userEvent.click(button);
    const scrim = screen.getByTestId(devButtonTestid.panel).parentElement;
    if (scrim === null) throw new Error("the dialog sits on its scrim");
    await userEvent.click(scrim);
    expect(screen.queryByTestId(devButtonTestid.panel)).toBeNull();
  });

  it("R3156000 shows for no account the server does not call a dev account", () => {
    for (const isDev of [false, undefined]) {
      const view = render(<DevButton account={ready(isDev)} />);
      expect(screen.queryByTestId(devButtonTestid.button), `isDev ${String(isDev)}`).toBeNull();
      view.unmount();
    }
    for (const account of [{ kind: "loading" }, { kind: "anonymous" }, { kind: "error", message: "down" }] as const) {
      const view = render(<DevButton account={account} />);
      expect(screen.queryByTestId(devButtonTestid.button), account.kind).toBeNull();
      view.unmount();
    }
  });

  it("R9832000 shows on a phone, whatever its media queries answer, and Fetch live there sends its request", async () => {
    screenIsPhone();
    render(<DevButton account={ready(true)} />);
    await userEvent.click(screen.getByTestId(devButtonTestid.button));
    const panel = screen.getByTestId(devButtonTestid.panel);
    await userEvent.click(await within(panel).findByTestId(devToolsTestid.fetchLive));
    await waitFor(() => {
      expect(vi.mocked(fetch).mock.calls.some(([url, init]) => String(url).endsWith("/api/dev/stats-refresh") && init?.method === "POST")).toBe(true);
    });
  });
});

// jsdom lays nothing out, so the sheets are read: each of these once pushed a phone's page past its screen.
describe("R9832000 a phone has room for the Dev button and its panel", () => {
  const sheet = (name: string): string => readFileSync(join(dirname(fileURLToPath(import.meta.url)), name), "utf8");

  it("R9832000 the panel's sections stand in one column in a narrow window, and its shell draws no table", () => {
    const css = sheet("dev-panel.css");
    const narrow = css.slice(css.indexOf("@media (max-width: 760px)"));
    expect(narrow).toMatch(/\.dev-tools__sections \{\s*grid-template-columns: minmax\(0, 1fr\);/);
    expect(css).toMatch(/\.tavern\.app-shell\.dev-layer::before \{\s*content: none;/);
  });

  it("R9832000 a phone's bar with the Dev button in it drops the language button and shows Back and Account as glyphs", () => {
    const css = sheet("top-bar.css");
    expect(css).toMatch(/:has\(> \.dev-button\) \.language-button \{\s*display: none;/);
    expect(css).toMatch(/:has\(\.dev-button\) \.top-bar-button--compact \.top-bar-button__glyph \{\s*display: block;/);
  });
});

describe("R7327000 the Dev button on every menu screen", () => {
  beforeEach(() => {
    window.localStorage.clear();
    clearReadCache();
  });

  afterEach(() => {
    window.localStorage.clear();
  });

  /** A signed-in player, `isDev` as given, with every other read refused. */
  function serveMe(isDev: boolean): void {
    signIn("tok-dev");
    stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody({ isDev }) };
      if (call.path === "/api/quests") return { status: 200, body: { quests: [], nextDueAt: null } };
      if (call.path === "/api/wallet") return { status: 200, body: { jlore: 120 } };
      return undefined;
    });
  }

  it.each([paths.collection, paths.shop, paths.patchNotes])(
    "R7327000 %s shows one Dev button, in its top bar, for a dev account, and it opens the Dev tools",
    async (path) => {
      serveMe(true);
      at(path);
      render(<App />);
      const button = await screen.findByTestId(devButtonTestid.button, undefined, SLOW);
      expect(screen.getAllByTestId(devButtonTestid.button)).toHaveLength(1);
      expect(within(screen.getByTestId(menuShellTestid.root)).getByTestId(devButtonTestid.button)).toBe(button);
      // The end group's first control, before the Jlore pill (R3218000's order otherwise).
      expect(button.parentElement).toHaveClass("screen-nav__end");
      expect(button.parentElement?.firstElementChild).toBe(button);

      await userEvent.click(button);
      expect(await within(screen.getByTestId(devButtonTestid.panel)).findByTestId(devToolsTestid.panel)).toBeInTheDocument();
    },
    15_000,
  );

  it("R7327000 the front screen still shows exactly one, in its corner", async () => {
    serveMe(true);
    at(paths.landing);
    render(<App />);
    const button = await screen.findByTestId(devButtonTestid.button, undefined, SLOW);
    expect(screen.getAllByTestId(devButtonTestid.button)).toHaveLength(1);
    expect(button.parentElement).toHaveClass("landing-corner");
  }, 15_000);

  it("R7327000 a menu screen shows none to a player the server does not call a dev account", async () => {
    // The bar's Jlore pill reads the wallet after the account, so once it shows the account has been read.
    serveMe(false);
    at(paths.collection);
    render(<App />);
    const pill = await screen.findByTestId(jlorePillTestid, undefined, SLOW);
    expect(pill.parentElement).toHaveClass("screen-nav__end");
    expect(screen.queryByTestId(devButtonTestid.button)).toBeNull();
  }, 15_000);
});
