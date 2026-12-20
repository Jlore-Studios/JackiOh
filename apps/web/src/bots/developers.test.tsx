// #7864: `/developers` names every Bot API limit from serverConfig.ts and restates no number of its own. The
// server's numbers are replaced here by markers no real limit has, so each marker found on the page was read
// from serverConfig.ts, and any other number on the page is one the page wrote itself (R7864002 also: the
// notice while the Bot API is off, and the links to openapi.json and the reference bot).

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import * as real from "../wire/serverConfig.ts";

/** The Bot API's numbers in serverConfig.ts: every `BOT_` number and the two the guide names beside them. */
const LIMITS = Object.entries(real)
  .filter(([name, value]) => typeof value === "number" && (name.startsWith("BOT_") || name === "API_REQUESTS_PER_MINUTE" || name === "ARENA_LEADERBOARD_SIZE"))
  .map(([name]) => name)
  .sort();

/** Each limit's marker: a number no real limit has, one per name. */
const MARKER_BASE = 7_864_000;
const marker = (name: string): number => MARKER_BASE + LIMITS.indexOf(name);

vi.mock("../wire/serverConfig.ts", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const names = Object.entries(actual)
    .filter(([name, value]) => typeof value === "number" && (name.startsWith("BOT_") || name === "API_REQUESTS_PER_MINUTE" || name === "ARENA_LEADERBOARD_SIZE"))
    .map(([name]) => name)
    .sort();
  return Object.fromEntries(Object.entries(actual).map(([name, value]) => [name, names.includes(name) ? 7_864_000 + names.indexOf(name) : value]));
});

const { default: DevelopersPage } = await import("./DevelopersPage.tsx");
const { developersTestid } = await import("./testids.ts");
const { OPENAPI_PATH } = await import("./developers.ts");

/** The words that hold digits and are no number: the API's version, the encoding, the status a 429 is. */
const NOT_NUMBERS = [/\/v[12]\b/gu, /\bv[12]\b/gu, /\bbase64url\b/gu, /\b429\b/gu];

afterEach(() => {
  cleanup();
});

describe("#7864 /developers", () => {
  it("renders every Bot API limit from serverConfig.ts and restates no number", () => {
    expect(LIMITS.length).toBeGreaterThan(30);
    render(<DevelopersPage live />);
    const text = screen.getByTestId(developersTestid.screen).textContent ?? "";
    const missing = LIMITS.filter((name) => !text.includes(String(marker(name))));
    // `BOT_API_LIVE` is a switch, not a number; every other limit is on the page.
    expect(missing).toEqual([]);
    let rest = text;
    for (const name of LIMITS) rest = rest.replaceAll(String(marker(name)), " ");
    for (const pattern of NOT_NUMBERS) rest = rest.replace(pattern, " ");
    expect(rest.match(/\d+/gu) ?? []).toEqual([]);
  });

  it("R7864002 says the Bot API isn't open while it is off, and links openapi.json and the reference bot either way", () => {
    const { unmount } = render(<DevelopersPage live={false} />);
    expect(screen.getByTestId(developersTestid.notLive)).toBeTruthy();
    expect(screen.getByTestId(developersTestid.openapi).getAttribute("href")).toBe(OPENAPI_PATH);
    unmount();
    render(<DevelopersPage live />);
    expect(screen.queryByTestId(developersTestid.notLive)).toBeNull();
    expect(screen.getByTestId(developersTestid.referenceBot).getAttribute("href")).toContain("bot-play");
  });
});
