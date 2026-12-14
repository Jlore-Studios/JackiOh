// The fallback branch of `WhenEngineReady` (#778): a mocked `useEngineReady` holds the module back, so the
// fallback stands in and the children are never worked out. It lives here so Stryker's `related` runs it.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { WhenEngineReady } from "./WhenEngineReady.tsx";

vi.mock("./useEngineReady.ts", () => ({ useEngineReady: () => false }));

afterEach(() => {
  cleanup();
});

describe("WhenEngineReady while the module is out", () => {
  it("stands in the fallback and never works out the children", () => {
    const children = vi.fn(() => <span>face</span>);
    render(
      <WhenEngineReady fallback={<span>loading</span>}>
        {children}
      </WhenEngineReady>,
    );
    expect(screen.getByText("loading")).toBeInTheDocument();
    expect(screen.queryByText("face")).toBeNull();
    expect(children).not.toHaveBeenCalled();
  });

  it("stands in nothing when no fallback is given", () => {
    const children = vi.fn(() => <span>face</span>);
    const { container } = render(<WhenEngineReady>{children}</WhenEngineReady>);
    expect(container.textContent).toBe("");
    expect(children).not.toHaveBeenCalled();
  });
});
