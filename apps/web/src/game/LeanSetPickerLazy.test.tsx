// R2031000: the shell's way to the "More cards from" picker (#778). If the engine's module never
// arrives it shows nothing, without throwing: the shell that mounts it must keep painting.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { expectSkeleton } from "../test/skeleton.ts";

afterEach(() => {
  cleanup();
  vi.doUnmock("../wasm/index.ts");
  vi.resetModules();
});

const noop = (): void => undefined;

describe("R2031000 the lazy More cards from picker", () => {
  it("R2031000 shows the picker once the engine is in", async () => {
    const { LeanSetPickerLazy } = await import("./LeanSetPickerLazy.tsx");
    render(<LeanSetPickerLazy value="Classic" onChange={noop} testid="lazy-lean" />);
    expect(((await screen.findByTestId("lazy-lean")) as HTMLSelectElement).value).toBe("Classic");
  });

  it("R2031000 shows a labelled placeholder while the engine is still loading", async () => {
    let resolveEngine!: () => void;
    const gate = new Promise<void>((resolve) => {
      resolveEngine = resolve;
    });
    let loadWasm!: ReturnType<typeof vi.fn>;
    vi.resetModules();
    vi.doMock("../wasm/index.ts", async (importOriginal) => {
      const actual = await importOriginal<{ loadWasm: () => Promise<void>; loadWasmSync: (bytes: BufferSource) => void } & Record<string, unknown>>();
      // Still gated on the test's deferred (the placeholder shows while it is pending), but once it
      // opens the fresh module graph initializes from the same bytes as `test/setup.ts` (jsdom
      // cannot fetch the file URL `loadWasm` downloads), so the picker reads its WASM numbers.
      const bytes = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../wasm/pkg/jackioh_wasm_bg.wasm"));
      loadWasm = vi.fn(
        (): Promise<void> =>
          gate.then(() => {
            actual.loadWasmSync(bytes);
          }),
      );
      return { ...actual, loadWasm };
    });
    const { LeanSetPickerLazy } = await import("./LeanSetPickerLazy.tsx");
    render(<LeanSetPickerLazy value="Classic" onChange={noop} testid="lazy-lean" />);
    await vi.waitFor(() => {
      expect(loadWasm).toHaveBeenCalledTimes(1);
    });
    // The engine is still pending, so the picker's code cannot show yet: the labelled placeholder
    // holds the row instead. The skeleton root paints at once (`data-shown` flips only after its
    // delay), so assert the label now rather than waiting for the shimmer.
    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("More cards from");
    expectSkeleton(status, "panel");
    expect(screen.queryByTestId("lazy-lean")).toBeNull();
    await act(async () => {
      resolveEngine();
      await gate;
    });
    expect(((await screen.findByTestId("lazy-lean")) as HTMLSelectElement).value).toBe("Classic");
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("R2031000 shows nothing, and throws nothing, when the engine never arrives", async () => {
    const loadWasm = vi.fn((): Promise<void> => Promise.reject(new Error("Failed to fetch /assets/jackioh_wasm_bg.wasm")));
    vi.resetModules();
    vi.doMock("../wasm/index.ts", async (importOriginal) => ({
      ...(await importOriginal<Record<string, unknown>>()),
      loadWasm,
    }));
    const { LeanSetPickerLazy } = await import("./LeanSetPickerLazy.tsx");
    render(
      <div data-testid="shell">
        <LeanSetPickerLazy value="Classic" onChange={noop} testid="lazy-lean" />
      </div>,
    );
    await vi.waitFor(() => {
      expect(loadWasm).toHaveBeenCalledTimes(1);
    });
    // Let the refused load and the picker's code settle: a lazy load that threw would take the shell with it.
    for (let turn = 0; turn < 5; turn += 1) {
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 0));
      });
    }
    expect(screen.getByTestId("shell")).toBeEmptyDOMElement();
  });
});
