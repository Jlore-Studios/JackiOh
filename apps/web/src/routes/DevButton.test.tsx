// R3156000 (#3156): the Dev button, a dev account's door to the Dev tools on a computer; R7327000: in the
// top bar of every menu screen, made once by the menus' shell. jsdom has no media queries, so each test
// answers `DEV_PANEL_HIDDEN_QUERY` itself.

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
import { DEV_PANEL_HIDDEN_QUERY, DEV_PANEL_MIN_WIDTH_PX } from "./devPanel.ts";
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

/** Answers `DEV_PANEL_HIDDEN_QUERY` for a computer's window or a phone's, every other query as the setup does. */
function screenIs(onComputer: boolean): void {
  const original = window.matchMedia;
  vi.stubGlobal("matchMedia", (query: string): MediaQueryList => {
    if (query !== DEV_PANEL_HIDDEN_QUERY) return original(query);
    return {
      media: query,
      matches: !onComputer,
      onchange: null,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      addListener: () => undefined,
      removeListener: () => undefined,
      dispatchEvent: () => false,
    } as unknown as MediaQueryList;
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
  it("R3156000 a computer's window is any but a phone's or a tablet's: as narrow as the board's line, or a coarse pointer", () => {
    expect(DEV_PANEL_HIDDEN_QUERY).toBe(`(max-width: ${String(DEV_PANEL_MIN_WIDTH_PX - 1)}px), (pointer: coarse)`);
    expect(DEV_PANEL_MIN_WIDTH_PX).toBe(1025);
  });

  it("R3156000 shows for a dev account on a computer and opens the Dev tools in a dialog", async () => {
    screenIs(true);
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
    expect(within(panel).getByTestId(devToolsTestid.panel)).toBeInTheDocument();
    expect(within(panel).getByTestId(devToolsTestid.unlockCosmetics)).toHaveTextContent("Unlock all cosmetics");
    expect(within(panel).getByTestId(devToolsTestid.fill)).toBeInTheDocument();
  });

  it("R7327000 wears the top bar's one skin, marked a dev's", () => {
    screenIs(true);
    render(<DevButton account={ready(true)} />);
    expect(screen.getByTestId(devButtonTestid.button)).toHaveClass("top-bar-button", "top-bar-button--text", "dev-button");
  });

  it("R3156000 Escape, the close button and the scrim each close it, and the focus goes back to the button", async () => {
    screenIs(true);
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
    screenIs(true);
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

  it("R3156000 shows on no phone or tablet, even for a dev account", () => {
    screenIs(false);
    render(<DevButton account={ready(true)} />);
    expect(screen.queryByTestId(devButtonTestid.button)).toBeNull();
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
    "R7327000 %s shows one Dev button, in its top bar, for a dev account on a computer, and it opens the Dev tools",
    async (path) => {
      screenIs(true);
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
      expect(within(screen.getByTestId(devButtonTestid.panel)).getByTestId(devToolsTestid.panel)).toBeInTheDocument();
    },
    15_000,
  );

  it("R7327000 the front screen still shows exactly one, in its corner", async () => {
    screenIs(true);
    serveMe(true);
    at(paths.landing);
    render(<App />);
    const button = await screen.findByTestId(devButtonTestid.button, undefined, SLOW);
    expect(screen.getAllByTestId(devButtonTestid.button)).toHaveLength(1);
    expect(button.parentElement).toHaveClass("landing-corner");
  }, 15_000);

  it("R7327000 a menu screen shows none to a player the server does not call a dev account, nor on a phone or tablet", async () => {
    // The bar's Jlore pill reads the wallet after the account, so once it shows the account has been read.
    for (const [onComputer, isDev] of [
      [true, false],
      [false, true],
    ] as const) {
      vi.unstubAllGlobals();
      clearReadCache();
      screenIs(onComputer);
      serveMe(isDev);
      at(paths.collection);
      const view = render(<App />);
      const pill = await screen.findByTestId(jlorePillTestid, undefined, SLOW);
      expect(pill.parentElement, `computer ${String(onComputer)}, isDev ${String(isDev)}`).toHaveClass("screen-nav__end");
      expect(screen.queryByTestId(devButtonTestid.button), `computer ${String(onComputer)}, isDev ${String(isDev)}`).toBeNull();
      view.unmount();
    }
  }, 15_000);
});
