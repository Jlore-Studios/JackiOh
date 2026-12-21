// R8355000–R8355002: `/dev/puzzle` plays a pasted puzzle on the practice machine, in-thread here as a worker would.

import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";

import { AI_GATE_BUDGET } from "@jackioh/ai";

import { testid } from "../../game/contract.ts";
import { memorySaveStore } from "../../practice/saveStore.ts";
import { createPracticeHost, type PracticeHost } from "../../practice/host.ts";
import type { PracticeRequestBody } from "../../practice/protocol.ts";
import { catalogVersion } from "../../wasm/index.ts";
import type { Puzzle } from "../../wire/generated/Puzzle.ts";
import PuzzleDevRoute, { puzzleDevTestid } from "./puzzle.tsx";

/** Core #8, Mr. Vanilla, ready at a 4-health hero: Submit without attacking fails the Lethal goal. */
function lethal(): Puzzle {
  return {
    id: "dev-route-lethal",
    catalogVersion: catalogVersion(),
    generatorVersion: 1,
    policyVersion: "v1",
    tier: "easy",
    goal: { kind: "lethal" },
    rating: 1000,
    position: { seed: "r8355000-route", turn: 9, active: "p1", p1: { field: ["core-008"] }, p2: { health: 4 } },
  };
}

function host() {
  return createPracticeHost({ forceInThread: true, env: { now: () => 0, budget: AI_GATE_BUDGET, saves: memorySaveStore() } });
}

/** The real in-thread host, recording every request the route's controller sends it. */
function recordingHost(sent: PracticeRequestBody[]): () => PracticeHost {
  return () => {
    const inner = host();
    return {
      request(body) {
        sent.push(body);
        return inner.request(body);
      },
      dispose() {
        inner.dispose();
      },
    };
  };
}

afterEach(() => {
  cleanup();
});

describe("R8355000 /dev/puzzle", () => {
  it("R8355000 plays a pasted puzzle: End turn reads Submit, and the verdict is shown", async () => {
    render(<PuzzleDevRoute createHost={host} />);
    fireEvent.change(screen.getByTestId(puzzleDevTestid.paste), { target: { value: JSON.stringify(lethal()) } });
    fireEvent.click(screen.getByTestId(puzzleDevTestid.start));

    const submit = await screen.findByTestId(testid.endTurn, undefined, { timeout: 10_000 });
    expect(submit).toHaveTextContent("Submit");
    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).not.toBeDisabled();
    });
    fireEvent.click(screen.getByTestId(testid.endTurn));

    const verdict = await screen.findByTestId(puzzleDevTestid.verdict, undefined, { timeout: 10_000 });
    expect(verdict).toHaveAttribute("data-solved", "false");
    expect(verdict).toHaveTextContent("the enemy hero did not fall");

    // Undo reopens the game, and the stale verdict goes.
    fireEvent.click(screen.getByTestId(puzzleDevTestid.undo));
    await waitFor(() => {
      expect(screen.queryByTestId(puzzleDevTestid.verdict)).toBeNull();
    });
  });

  it("R8352001 /dev/puzzle pins the automatic turn end off: Start sends no setAutoEndTurn and shows no action error", async () => {
    // The setting is left at its default (on): the board must not ask a puzzle game to change it.
    const sent: PracticeRequestBody[] = [];
    render(<PuzzleDevRoute createHost={recordingHost(sent)} />);
    fireEvent.change(screen.getByTestId(puzzleDevTestid.paste), { target: { value: JSON.stringify(lethal()) } });
    fireEvent.click(screen.getByTestId(puzzleDevTestid.start));

    await screen.findByTestId(testid.endTurn, undefined, { timeout: 10_000 });
    await waitFor(() => {
      expect(screen.getByTestId(testid.endTurn)).not.toBeDisabled();
    });
    expect(sent.some((body) => body.type === "start")).toBe(true);
    expect(sent.filter((body) => body.type === "act" && body.action.type === "setAutoEndTurn")).toEqual([]);
    expect(screen.queryByTestId("action-error")).toBeNull();
  });

  it("R8355000 a puzzle that is not JSON, or one the machine refuses, says why", async () => {
    render(<PuzzleDevRoute createHost={host} />);
    fireEvent.change(screen.getByTestId(puzzleDevTestid.paste), { target: { value: "{" } });
    fireEvent.click(screen.getByTestId(puzzleDevTestid.start));
    expect(screen.getByTestId(puzzleDevTestid.problem)).toHaveTextContent("The puzzle is not JSON");

    fireEvent.change(screen.getByTestId(puzzleDevTestid.paste), { target: { value: JSON.stringify({ ...lethal(), catalogVersion: "v-gone" }) } });
    fireEvent.click(screen.getByTestId(puzzleDevTestid.start));
    expect(await screen.findByText(/cannot play catalog version v-gone/, undefined, { timeout: 10_000 })).toBeInTheDocument();
  });
});
