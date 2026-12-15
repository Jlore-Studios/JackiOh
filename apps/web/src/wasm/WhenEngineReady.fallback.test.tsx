// The fallback branch of `WhenEngineReady` (#778): a mocked `useEngineLoad` holds the module back, so the
// fallback stands in and the children are never worked out; #7429: a failed load shows the notice instead.
// It lives here so Stryker's `related` runs it.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { shellTestid } from "../auth/testids.ts";
import { t } from "../i18n/i18n.ts";
import { WhenEngineReady } from "./WhenEngineReady.tsx";

const engine = vi.hoisted(() => ({ failed: false, retry: vi.fn() }));

vi.mock("./useEngineReady.ts", () => ({
  useEngineLoad: () => ({ ready: false, failed: engine.failed, retry: engine.retry }),
}));

afterEach(() => {
  cleanup();
  engine.failed = false;
  engine.retry.mockReset();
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
    expect(screen.queryByTestId(shellTestid.engineNotice)).toBeNull();
    expect(children).not.toHaveBeenCalled();
  });

  it("stands in nothing when no fallback is given", () => {
    const children = vi.fn(() => <span>face</span>);
    const { container } = render(<WhenEngineReady>{children}</WhenEngineReady>);
    expect(container.textContent).toBe("");
    expect(children).not.toHaveBeenCalled();
  });
});

describe("#7429 WhenEngineReady when the module did not load", () => {
  it("replaces the fallback with the didn't-load notice and never works out the children", () => {
    engine.failed = true;
    const children = vi.fn(() => <span>face</span>);
    render(
      <WhenEngineReady fallback={<span>loading</span>}>
        {children}
      </WhenEngineReady>,
    );
    const notice = screen.getByTestId(shellTestid.engineNotice);
    expect(notice.textContent).toContain(t("The game didn't load. Check your connection, then try again."));
    expect(screen.getByRole("alert")).toBeInTheDocument();
    expect(screen.queryByText("loading")).toBeNull();
    expect(children).not.toHaveBeenCalled();
  });

  it("its Try again asks for the load again", () => {
    engine.failed = true;
    render(<WhenEngineReady>{() => <span>face</span>}</WhenEngineReady>);
    const retry = screen.getByTestId(shellTestid.engineNoticeRetry);
    expect(retry.textContent).toBe(t("Try again"));
    expect(engine.retry).not.toHaveBeenCalled();
    fireEvent.click(retry);
    expect(engine.retry).toHaveBeenCalledTimes(1);
  });
});
