// R711000: a refused Assault action or try-again is worded when the page draws it, so a
// language switch re-words it while it shows. The store is faked (its own behavior is
// `store.test.ts`'s); the fakes word refusals when drawn, as the store does.

import { act as flush, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { AssaultState } from "@jackioh/run";

import { resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { type Assault, useAssault } from "./store.ts";
import { assaultTestid } from "./testids.ts";
import { CONSTANTS, CONTENT, DAY, RECORD, setupOf } from "./test/fixtures.ts";
import AssaultPage from "./AssaultPage.tsx";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("./test/fixtures.ts")).bindingFixtures,
}));

vi.mock("./store.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  useAssault: vi.fn(),
}));

const mockedAssault = vi.mocked(useAssault);

function fakeAssault(over: Partial<Assault> = {}): Assault {
  return {
    constants: CONSTANTS,
    content: CONTENT,
    day: DAY,
    state: null,
    record: RECORD,
    records: { [DAY.date]: RECORD },
    unkept: false,
    start: vi.fn(() => null),
    act: vi.fn(() => null),
    hold: vi.fn(),
    tryAgain: vi.fn(() => null),
    dismiss: vi.fn(),
    ...over,
  };
}

const briefing: AssaultState = { setup: setupOf(), level: 1, phase: "briefing", beaten: [], turns: 0 };
const lost: AssaultState = { setup: setupOf(), level: 2, phase: "lost", beaten: [1], turns: 5 };

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date("2026-11-23T12:00:00Z"));
  window.localStorage.clear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  resetLocaleForTests();
});

describe("R711000 a refused Assault action or try-again follows a language switch", () => {
  it("R711000 a language switch re-words a refused Assault action and a refused try-again", async () => {
    const actVerb = vi.fn(() => ({ say: () => t("The attempt is over.") }));
    mockedAssault.mockReturnValue(fakeAssault({ state: briefing, act: actVerb }));
    render(<AssaultPage />);
    expect(screen.getByTestId(assaultTestid.page)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(assaultTestid.fightStart));
    expect(actVerb).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("The attempt is over.");

    await flush(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("这次尝试已经结束");

    await flush(async () => {
      await setLocale("en");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("The attempt is over.");
    cleanup();

    const tryAgain = vi.fn(() => ({ say: () => t("No attempt is in progress.") }));
    mockedAssault.mockReturnValue(fakeAssault({ state: lost, tryAgain }));
    render(<AssaultPage />);

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(tryAgain).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("No attempt is in progress.");

    await flush(async () => {
      await setLocale("zh-CN");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("当前没有进行中的尝试");

    await flush(async () => {
      await setLocale("en");
    });
    expect(screen.getByTestId(assaultTestid.refusal)).toHaveTextContent("No attempt is in progress.");
  });
});
