// #7865: the Bot API is live. With no switch passed, every screen and control `BOT_API_LIVE` gates is there:
// `/account/bots` (signed in), `/arena` and `/developers` through the app's own routes, and the bots opt-in
// on the Gameplay tab. The components' own tests (bots.test.tsx, developers.test.tsx, SettingsPanel.test.tsx)
// still pass `live` both ways; this file holds the switch as it ships. The server's own test is
// `r7858001_r7858003_the_bot_api_is_live_as_shipped_…` (crates/server/tests/api/bot_tokens.rs).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { BOT_API_LIVE } from "@jackioh/server-config";

import { paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import SettingsPanel from "../settings/SettingsPanel.tsx";
import { __resetSettingsForTests, readSettings } from "../settings/store.ts";
import { at, meBody, signIn, stubServer } from "../test/stubServer.ts";
import { botApiLive } from "./api.ts";
import { arenaTestid, botsTestid, developersTestid } from "./testids.ts";

const { App } = await import("../main.tsx");

/** A lazily-imported route chunk can outrun the 1 s default when the whole suite runs at once. */
const SLOW = { timeout: 5_000 } as const;

beforeEach(() => {
  window.localStorage.clear();
  __resetSettingsForTests();
  clearReadCache();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  window.localStorage.clear();
});

/** A signed-in player with no tokens, and an arena no bot has played yet. */
function serve(): void {
  stubServer((call) => {
    if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
    if (call.method === "POST" && call.path === "/api/presence") return { status: 204 };
    if (call.method === "GET" && call.path === "/api/account/bots") return { status: 200, body: { bots: [] } };
    if (call.method === "GET" && call.path === "/api/arena/leaderboard") return { status: 200, body: { entries: [] } };
    return undefined;
  });
}

describe("#7865 the Bot API is live", () => {
  it("ships with the switch on, and the client reads it", () => {
    expect(BOT_API_LIVE).toBe(true);
    expect(botApiLive).toBe(true);
  });

  it("serves /account/bots to a signed-in player: the mint form and the empty list", async () => {
    signIn("tok-bots");
    serve();
    at(paths.accountBots);
    render(<App />);
    expect(await screen.findByTestId(botsTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(await screen.findByTestId(botsTestid.mintForm, undefined, SLOW)).toBeInTheDocument();
    expect(await screen.findByTestId(botsTestid.empty, undefined, SLOW)).toBeInTheDocument();
  });

  it("serves /arena with no account: the leaderboard and its link to /developers", async () => {
    serve();
    at(paths.arena);
    render(<App />);
    expect(await screen.findByTestId(arenaTestid.empty, undefined, SLOW)).toBeInTheDocument();
    expect(screen.getByTestId(arenaTestid.developers)).toHaveAttribute("href", paths.developers);
  });

  it("serves /developers with no account and no notice that the API isn't open", async () => {
    serve();
    at(paths.developers);
    render(<App />);
    expect(await screen.findByTestId(developersTestid.screen, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryByTestId(developersTestid.notLive)).toBeNull();
  });

  it("R7862003 holds Match me against player bots on the Gameplay tab, off by default", () => {
    render(<SettingsPanel onClose={() => undefined} slots={[]} />);
    expect(screen.getByTestId("setting-matchPlayerBots")).toBeInTheDocument();
    expect(readSettings().matchPlayerBots).toBe(false);
  });
});
