// #8811: the Dev tools arrive with the dialog's first opening. `lazy()` remembers a loaded module, so this
// stands apart from `DevButton.test.tsx`, where the wait would depend on test order.

import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { skeletonTestid } from "../skeleton/Skeleton.tsx";
import { expectSkeleton } from "../test/skeleton.ts";
import { DevButton, devButtonTestid } from "./DevButton.tsx";

const download = vi.hoisted(() => {
  let release = (): void => undefined;
  const arrived = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { arrived, release: (): void => release() };
});

vi.mock("./DevTools.tsx", async () => {
  await download.arrived;
  return { default: () => <div data-testid="dev-tools-stub" /> };
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("#8811 the Dev dialog's wait", () => {
  it("#8811 the Dev dialog shows a panel skeleton until the Dev tools arrive", async () => {
    // jsdom has no media queries: answer every one "no", so the window is a computer's.
    vi.stubGlobal(
      "matchMedia",
      (query: string) =>
        ({
          media: query,
          matches: false,
          addEventListener: () => undefined,
          removeEventListener: () => undefined,
        }) as unknown as MediaQueryList,
    );
    render(
      <DevButton
        account={{
          kind: "ready",
          token: "token-1",
          me: {
            profile: { id: "d0000000-0000-4000-8000-000000008811", status: "active" },
            needsInviteCode: false,
            emailVerified: true,
            currentMatchId: null,
            email: "dev@example.test",
            isDev: true,
          },
        }}
      />,
    );

    await userEvent.click(screen.getByTestId(devButtonTestid.button));
    const panel = screen.getByTestId(devButtonTestid.panel);
    expectSkeleton(within(panel).getByTestId(skeletonTestid.status), "panel");
    expect(within(panel).getByText("Loading the dev tools…")).toBeInTheDocument();
    expect(within(panel).getByTestId(devButtonTestid.close)).toBeInTheDocument();
    expect(within(panel).queryByTestId("dev-tools-stub")).toBeNull();

    download.release();
    expect(await within(panel).findByTestId("dev-tools-stub")).toBeInTheDocument();
    expect(within(panel).queryByTestId(skeletonTestid.root)).toBeNull();
  });
});
