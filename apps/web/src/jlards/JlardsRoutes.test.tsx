// `/jlards/practice` (#10376): closed on a server that has the mode closed, open in a dev or e2e build, and a game's
// setup that asks for its strength alone. The door and the rules page are `Door.test.tsx`'s.

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { noteJlardsOpen } from "../net/jlardsOpen.ts";
import { COMPLEXITY_KEY } from "./complexity.ts";
import { jlardsTestid } from "./testids.ts";
import { practiceTestid } from "../practice/testids.ts";
import JlardsRoutes from "./JlardsRoutes.tsx";
import { JlardsSetup } from "./JlardsSetup.tsx";

vi.mock("../routes/practice.tsx", () => ({ default: ({ page }: { page: string }) => <p>practice {page}</p> }));

afterEach(() => {
  cleanup();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  noteJlardsOpen(null);
});

function open(): void {
  render(<JlardsRoutes path="/jlards/practice" signedIn={false} Gated={() => null} EngineGate={({ children }) => <>{children}</>} NotFound={() => <p>no such page</p>} asGuest={() => <p>a guest</p>} />);
}

function answer(status: number, body: unknown): ReturnType<typeof vi.fn> {
  const fetched = vi.fn(() => Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } })));
  vi.stubGlobal("fetch", fetched);
  return fetched;
}

describe("#10376 whether the game against the AI is there", () => {
  it("#10376 a dev or e2e build has them with no server asked", async () => {
    const fetched = answer(404, {});
    open();
    expect(await screen.findByText("practice jlards")).toBeInTheDocument();
    expect(fetched).not.toHaveBeenCalled();
  });

  it("#10376 in production a server with the mode closed has no such page", async () => {
    vi.stubEnv("MODE", "production");
    answer(404, { error: "not found" });
    open();
    expect(await screen.findByText("no such page")).toBeInTheDocument();
    expect(screen.queryByText("practice jlards")).toBeNull();
  });

  it("#10376 in production a server with the mode open has them, and a screen once shown stays", async () => {
    vi.stubEnv("MODE", "production");
    answer(200, { open: true });
    open();
    expect(await screen.findByText("practice jlards")).toBeInTheDocument();
    noteJlardsOpen(false);
    await waitFor(() => expect(screen.getByText("practice jlards")).toBeInTheDocument());
  });
});

describe("#10376 the setup of a game against the AI", () => {
  it("#10376 asks for no deck, and starts at the strength picked and the whole mode", () => {
    const onStart = vi.fn();
    render(<JlardsSetup initial="medium" onStart={onStart} />);
    expect(screen.getByText(/First to 100 Valor wins/u)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: /Hard/u }));
    fireEvent.click(screen.getByTestId(practiceTestid.start));
    expect(onStart.mock.calls).toEqual([["hard", 4]]);
  });

  it("R10807001 each level says what it adds; the pick is remembered, apart from the strength, and a link's goes first", () => {
    const onStart = vi.fn();
    render(<JlardsSetup initial="medium" onStart={onStart} />);
    const picker = screen.getByTestId(jlardsTestid.complexity);
    const levels = within(picker).getAllByRole("radio");
    expect(levels).toHaveLength(4);
    for (const level of levels) expect(level).toHaveAccessibleDescription(/.{20}/u);
    expect(picker).toHaveTextContent("Start at level 1");
    fireEvent.click(within(picker).getByRole("radio", { name: "Level 2" }));
    expect(window.localStorage.getItem(COMPLEXITY_KEY)).toBeNull();
    fireEvent.click(screen.getByTestId(practiceTestid.start));
    expect(onStart.mock.calls).toEqual([["medium", 2]]);
    cleanup();

    render(<JlardsSetup initial="easy" onStart={onStart} />);
    expect(screen.getByTestId(jlardsTestid.complexityLevel(2))).toBeChecked();
    cleanup();
    render(<JlardsSetup initial="easy" complexity={1} onStart={onStart} />);
    expect(screen.getByTestId(jlardsTestid.complexityLevel(1))).toBeChecked();
  });
});
