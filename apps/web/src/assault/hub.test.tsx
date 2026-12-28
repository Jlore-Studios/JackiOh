import { render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { PUBLIC_PAGES, PAGE_TEXT } from "../../static-pages.ts";
import { assaultTurnsWord } from "../game/countWords.ts";
import zh from "../i18n/zh-CN.json";
import { paths } from "../net/navigate.ts";
import { setAssaultOpenForTests } from "./config.ts";
import { playCards } from "../routes/playModes.ts";
import { TowerPicker } from "./TowerPicker.tsx";
import { assaultTestid } from "./testids.ts";

afterEach(() => { setAssaultOpenForTests(true); });

it("R9987002 the version picker says how long until the Infinite Assault's next tower, and nothing else of it", () => {
  // Wednesday, 2026-12-30, 15:48 UTC: the week turns on Monday at midnight.
  vi.spyOn(Date, "now").mockReturnValue(Date.UTC(2026, 11, 30, 15, 48));
  render(<TowerPicker />);
  expect(screen.getByTestId(assaultTestid.version("infinite-assault"))).toHaveTextContent(/^Infinite Assault ?New tower in 4d 8h$/u);
});

it("the Tower card (id assault) shows since the release, after Dungeon run, and hides while a test closes ASSAULT_OPEN", () => {
  const cards = playCards({ signedIn: false, dailyWaiting: 0 });
  const ids = cards.map((card) => card.id);
  expect(ids).toContain("assault");
  expect(ids.indexOf("assault")).toBe(ids.indexOf("dungeon") + 1);
  expect(cards.find((card) => card.id === "assault")).toEqual(expect.objectContaining({
    testid: "play-assault",
    name: "The Tower",
    action: { kind: "link", href: "/tower" },
  }));

  setAssaultOpenForTests(false);
  expect(playCards({ signedIn: false, dailyWaiting: 0 }).some((card) => card.id === "assault")).toBe(false);
});

/** The Tower's own source, tests and fixtures left out. */
const SOURCES = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!./test/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Every literal a `t("…")` call of the Tower words. */
function wordedByTower(): string[] {
  return Object.values(SOURCES).flatMap((source) =>
    [...source.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)].map((match) => JSON.parse(`"${match[1] ?? ""}"`) as string),
  );
}

/** The Chinese `english` is worded as; a line with none fails. */
function chinese(english: string): string {
  const line = (zh as Readonly<Record<string, string>>)[english];
  expect(line, `no Chinese for ${english}`).toBeDefined();
  return line ?? "";
}

const DAILY_ENGLISH = /today|daily|every day|day's/i;
const DAILY_CHINESE = /今日|今天|当天|每日|每天|新的一天/;

it("R9498000 no line of the Tower says day", () => {
  const hubCard = playCards({ signedIn: false, dailyWaiting: 0 }).find((card) => card.id === "assault");
  const turns = [1, 2].map((count) => assaultTurnsWord(count).replace(String(count), "{turns}"));
  const pages = PUBLIC_PAGES.filter((page) => page.path === paths.towerInfiniteAssault || page.path === paths.tower);
  const literals = [...wordedByTower(), hubCard?.line ?? "", ...turns];
  // The scan reads the screens: it finds the day screen's heading.
  expect(literals).toContain("This week's tower");
  expect(pages).toHaveLength(2);

  for (const line of literals) {
    expect(line).not.toMatch(DAILY_ENGLISH);
    expect(chinese(line)).not.toMatch(DAILY_CHINESE);
  }
  for (const page of pages) {
    expect(page.description).not.toMatch(DAILY_ENGLISH);
    expect(chinese(page.description)).not.toMatch(DAILY_CHINESE);
    expect(PAGE_TEXT[page.path] ?? "").not.toMatch(DAILY_ENGLISH);
  }
});
