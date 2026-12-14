// Drawing a card's face only once the module is in (`./WhenEngineReady.tsx`, `./useEngineReady.ts`,
// #778): behind `EngineGate` the module is already loaded by `test/setup.ts`, so these pin the ready
// branch — the children draw, the fallback does not. The unready branch belongs to the landing and
// shop screens' suites, which hold the module back.

import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { deferSceneDataForTests, loadSceneData } from "../cards/art/sceneLoader.ts";
import { cardTablesReady, loadCardTables, resetCardTablesForTests } from "../cards/chinese.ts";
import { wasmLoaded } from "./index.ts";
import { useEngineReady } from "./useEngineReady.ts";
import { WhenEngineReady } from "./WhenEngineReady.tsx";

function Probe(): string {
  return useEngineReady() ? "ready" : "waiting";
}

afterEach(async () => {
  cleanup();
  await loadSceneData();
  await loadCardTables();
});

describe("useEngineReady", () => {
  it("is ready once the module has loaded", () => {
    expect(wasmLoaded()).toBe(true);
    render(<Probe />);
    expect(screen.getByText("ready")).toBeInTheDocument();
  });
});

describe("WhenEngineReady", () => {
  it("draws the children once the module is in, not the fallback", () => {
    render(
      <WhenEngineReady fallback={<span>loading</span>}>
        {() => <span>face</span>}
      </WhenEngineReady>,
    );
    expect(screen.getByText("face")).toBeInTheDocument();
    expect(screen.queryByText("loading")).toBeNull();
  });

  it("stands in nothing when no fallback is given", () => {
    const { container } = render(<WhenEngineReady>{() => <span>face</span>}</WhenEngineReady>);
    expect(screen.getByText("face")).toBeInTheDocument();
    expect(container.textContent).toBe("face");
  });
});

describe("#4222 readiness waits for the scene tables", () => {
  it("#4222 useEngineReady stays false until the scene tables arrive", async () => {
    expect(wasmLoaded()).toBe(true);
    const deferred = deferSceneDataForTests();
    render(<Probe />);
    // The module is in but the tables are held back: the face must not draw yet.
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getByText("waiting")).toBeInTheDocument();
    await deferred.resolve();
    await waitFor(() => expect(screen.getByText("ready")).toBeInTheDocument());
  });
});

describe("#4180 R711000 the Chinese card tables load beside the module", () => {
  it("R711000 a screen that waits for the engine starts the Chinese card tables loading, and draws once the rest is in", async () => {
    resetCardTablesForTests();
    const deferred = deferSceneDataForTests();
    render(<Probe />);

    await waitFor(() => expect(cardTablesReady()).toBe(true));
    // The tables are best-effort beside the module: readiness waits only for the module and the scene tables.
    expect(screen.getByText("waiting")).toBeInTheDocument();
    await deferred.resolve();
    await waitFor(() => expect(screen.getByText("ready")).toBeInTheDocument());
  });
});
