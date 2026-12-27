// `test/setup.ts` loads the module already, so these pin the ready branch (#778): the children draw, the
// fallback does not.

import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { deferSceneDataForTests, loadSceneData } from "../cards/art/sceneLoader.ts";
import { cardTablesReady, loadCardTables, resetCardTablesForTests } from "../cards/chinese.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { engineHold, landingHold } from "./bootHold.ts";
import { wasmLoaded } from "./index.ts";
import { useEngineReady } from "./useEngineReady.ts";
import { WhenEngineReady } from "./WhenEngineReady.tsx";

function Probe(): string {
  return useEngineReady() ? "ready" : "waiting";
}

afterEach(async () => {
  cleanup();
  engineHold.release();
  landingHold.release();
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

describe("R9647000 a reader on /", () => {
  it("R9647000 waits while the boot holds the engine, and asks once it is released", async () => {
    const deferred = deferSceneDataForTests();
    resetCardTablesForTests();
    engineHold.hold();
    render(<Probe />);
    // The Chinese tables are asked for with the engine, so they show whether anything was.
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(cardTablesReady()).toBe(false);

    engineHold.release();
    await deferred.resolve();
    await waitFor(() => expect(screen.getByText("ready")).toBeInTheDocument());
    await waitFor(() => expect(cardTablesReady()).toBe(true));
  });

  it("R9647000 an English / asks for no Chinese tables, and a Chinese one does", async () => {
    const deferred = deferSceneDataForTests();
    resetCardTablesForTests();
    landingHold.hold();
    const english = render(<Probe />);
    await deferred.resolve();
    await waitFor(() => expect(screen.getByText("ready")).toBeInTheDocument());
    expect(cardTablesReady()).toBe(false);
    english.unmount();

    try {
      await setLocale("zh-CN");
      // The dictionary brings them too (`i18n.ts`): emptied, only the reader can.
      resetCardTablesForTests();
      const held = deferSceneDataForTests();
      render(<Probe />);
      await waitFor(() => expect(cardTablesReady()).toBe(true));
      await held.resolve();
      await waitFor(() => expect(screen.getByText("ready")).toBeInTheDocument());
    } finally {
      resetLocaleForTests();
    }
  });
});
