// R768000, issue #768: a result screen opens a replay at step 0, or at the last step making that turn's
// GIF, once. A finished match loads its first page first (`openOnlineMatchReplay`) and says why when it cannot.

import { CATALOG } from "@jackioh/cards";
import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import { ApiRequestError, getReplaySteps } from "../net/api.ts";
import { fakeReplaySource, foldedReplaySteps } from "../test/replay.ts";
import { signIn } from "../test/stubServer.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { REPLAY_OPEN_ATTEMPTS } from "./config.ts";
import { canShareFile, exportGif, shareGif } from "./gif/export.ts";
import type { GifExportResult } from "./gif/export.ts";
import OpenedReplay from "./OpenedReplay.tsx";
import ReplayPlayer, { replayTestid } from "./ReplayPlayer.tsx";
import { ReplayFailure } from "./source.ts";
import type { ReplaySource } from "./source.ts";
import { gifTestid } from "./ShareGif.tsx";
import { openOnlineMatchReplay } from "./sources.ts";

vi.mock("./gif/export.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./gif/export.ts")>();
  return { ...actual, exportGif: vi.fn(), canShareFile: vi.fn(), shareGif: vi.fn() };
});

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getReplaySteps: vi.fn() };
});

const steps = foldedReplaySteps();
const last = steps.length - 1;
const lookup = lookupFromDefs(CATALOG);
const exporting = vi.mocked(exportGif);
const GIF_FILE = new File([Uint8Array.from([0x47, 0x49, 0x46])], "jackioh-replay-last.gif", { type: "image/gif" });
const READY: GifExportResult = { kind: "ready", file: GIF_FILE, attempt: { preset: "landscape", fps: 10 } };
const LAST_TURN = steps.flatMap((step) => (step.turn === steps[last]?.turn ? [step.step] : []));

beforeEach(() => {
  exporting.mockReset();
  vi.mocked(canShareFile).mockReset();
  vi.mocked(shareGif).mockReset();
  vi.mocked(getReplaySteps).mockReset();
  // The online pages are asked as the signed-in account (R194).
  signIn("token-1");
});

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

function serveSteps(portraits?: unknown): void {
  vi.mocked(getReplaySteps).mockImplementation((_token, matchId, from, count) =>
    Promise.resolve({
      matchId,
      from,
      steps: steps.slice(from, from + Math.min(count, REPLAY_PAGE_STEPS)),
      total: steps.length,
      ...(portraits === undefined ? {} : { portraits }),
    }),
  );
}

describe("R768000 a result screen's way into a replay", () => {
  it("R768000 Watch the replay opens at step 0 and Share the last turn at the last step", async () => {
    const { unmount } = render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={fakeReplaySource(steps)} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    unmount();

    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={fakeReplaySource(steps)} onLeave={vi.fn()} start="last" />
      </CatalogContext.Provider>,
    );
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", String(last)));
    expect(screen.getByTestId(replayTestid.end)).toBeDisabled();
    expect(screen.getByTestId(gifTestid.toggle), "Share as GIF waits to be opened").toHaveAttribute("aria-expanded", "false");
    expect(exporting).not.toHaveBeenCalled();
  });

  it("R768000 Share the last turn opens Share as GIF and makes the last turn's GIF, once", async () => {
    exporting.mockResolvedValue(READY);
    vi.mocked(canShareFile).mockReturnValue(false);
    render(
      <CatalogContext.Provider value={lookup}>
        <ReplayPlayer source={fakeReplaySource(steps)} onLeave={vi.fn()} start="last" shareOnOpen />
      </CatalogContext.Provider>,
    );
    await waitFor(() => expect(exporting).toHaveBeenCalledTimes(1));
    expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", String(last));
    expect((exporting.mock.calls[0]?.[0].clip ?? []).map((step) => step.step)).toEqual(LAST_TURN);
    await waitFor(() => expect(screen.getByTestId(gifTestid.toggle)).toHaveAttribute("aria-expanded", "true"));
    expect(await screen.findByTestId(gifTestid.share)).toBeInTheDocument();

    // A step back and forward again is the viewer's own move: nothing is made again.
    fireEvent.click(screen.getByTestId(replayTestid.backStep));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", String(last - 1)));
    fireEvent.click(screen.getByTestId(replayTestid.forwardStep));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", String(last)));
    expect(exporting).toHaveBeenCalledTimes(1);
  });

  it("R768000 a finished match's replay learns its length from its first page, which step 0 reuses", async () => {
    serveSteps();
    const source = await openOnlineMatchReplay("m-1");
    expect(source.total).toBe(steps.length);
    expect(getReplaySteps).toHaveBeenCalledWith("token-1", "m-1", 0, REPLAY_PAGE_STEPS);
    expect(await source.page(0, 4)).toEqual(steps.slice(0, 4));
    expect(getReplaySteps).toHaveBeenCalledTimes(1);
    expect(await source.page(REPLAY_PAGE_STEPS, 4)).toEqual(steps.slice(REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS + 4));
    expect(getReplaySteps).toHaveBeenLastCalledWith("token-1", "m-1", REPLAY_PAGE_STEPS, 4);
  });

  it("R768000 a match whose result is still being written is asked again, and a match that never finishes says so", async () => {
    const waits: number[] = [];
    const wait = (ms: number): Promise<void> => {
      waits.push(ms);
      return Promise.resolve();
    };
    const notYet = new ApiRequestError(409, { code: "conflict", message: "this match has not finished" });
    serveSteps();
    vi.mocked(getReplaySteps).mockRejectedValueOnce(notYet).mockRejectedValueOnce(notYet);
    const source = await openOnlineMatchReplay("m-1", wait);
    expect(source.total).toBe(steps.length);
    expect(waits).toEqual([1000, 2000]);

    vi.mocked(getReplaySteps).mockReset().mockRejectedValue(notYet);
    waits.length = 0;
    await expect(openOnlineMatchReplay("m-2", wait)).rejects.toMatchObject({ reason: "error", message: "this match has not finished" });
    expect(getReplaySteps).toHaveBeenCalledTimes(REPLAY_OPEN_ATTEMPTS);
    expect(waits).toEqual([1000, 2000, 4000, 4000, 4000, 4000, 4000, 4000, 4000]);
  });

  it("R768000 a first page answered 409 past the old five asks still opens, with no Try again", async () => {
    const notYet = new ApiRequestError(409, { code: "conflict", message: "this match has not finished" });
    serveSteps();
    for (let refusal = 0; refusal < 7; refusal += 1) vi.mocked(getReplaySteps).mockRejectedValueOnce(notYet);
    const wait = (): Promise<void> => Promise.resolve();
    render(
      <CatalogContext.Provider value={lookup}>
        <OpenedReplay load={() => openOnlineMatchReplay("m-1", wait)} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(screen.queryByTestId(replayTestid.failure)).toBeNull();
    expect(screen.queryByTestId(replayTestid.retry)).toBeNull();
  });

  it.each([
    [410, "gone", undefined, "expired"],
    [422, "replay_unavailable", { reason: "earlier_patch" }, "earlier_patch"],
    [422, "replay_unavailable", { reason: "rules_changed" }, "rules_changed"],
    [404, "not_found", undefined, "error"],
    [429, "rate_limited", undefined, "error"],
    [500, "internal", undefined, "error"],
  ] as const)("R768000 any refusal but a 409 fails at once: %i %s", async (status, code, details, reason) => {
    const wait = vi.fn<(ms: number) => Promise<void>>().mockResolvedValue(undefined);
    const refused = new ApiRequestError(status, { code, message: "refused", ...(details === undefined ? {} : { details }) });
    vi.mocked(getReplaySteps).mockRejectedValue(refused);
    await expect(openOnlineMatchReplay("m-1", wait)).rejects.toMatchObject({ reason, message: "refused" });
    expect(getReplaySteps).toHaveBeenCalledTimes(1);
    expect(wait).not.toHaveBeenCalled();

    // The same refusal after a 409 ends the asking there.
    vi.mocked(getReplaySteps)
      .mockReset()
      .mockRejectedValueOnce(new ApiRequestError(409, { code: "conflict", message: "this match has not finished" }))
      .mockRejectedValue(refused);
    await expect(openOnlineMatchReplay("m-1", wait)).rejects.toMatchObject({ reason, message: "refused" });
    expect(getReplaySteps).toHaveBeenCalledTimes(2);
    expect(wait).toHaveBeenCalledTimes(1);
  });

  it("R768000 OpenedReplay loads the source, then plays it; a refused first page says why, with the way back", async () => {
    serveSteps();
    const { unmount } = render(
      <CatalogContext.Provider value={lookup}>
        <OpenedReplay load={() => openOnlineMatchReplay("m-1")} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(replayTestid.loading), "panel");
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(screen.queryByText("Loading the replay…")).toBeNull();
    unmount();

    vi.mocked(getReplaySteps).mockRejectedValue(
      new ApiRequestError(422, { code: "replay_unavailable", message: "this replay cannot be shown: earlier_patch", details: { reason: "earlier_patch" } }),
    );
    const onLeave = vi.fn();
    render(<OpenedReplay load={() => openOnlineMatchReplay("m-2")} onLeave={onLeave} />);
    expect(await screen.findByTestId(replayTestid.failure)).toHaveTextContent("This game was played on an earlier patch.");
    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(onLeave).toHaveBeenCalledTimes(1);
  });

  it("R3976000 a finished match's replay, as Watch the replay and a friend's share open it, draws the portraits its first page carries", async () => {
    const viewer = steps[0]?.view.viewer ?? "p1";
    serveSteps(viewer === "p1" ? { p1: "gary", p2: "shredder" } : { p1: "shredder", p2: "gary" });
    // Only the first page ever answers, so the portraits drawn are its own.
    const first = vi.mocked(getReplaySteps).getMockImplementation();
    vi.mocked(getReplaySteps).mockImplementation((token, matchId, from, count) =>
      from === 0 && first !== undefined ? first(token, matchId, from, count) : new Promise(() => undefined),
    );
    render(
      <CatalogContext.Provider value={lookup}>
        <OpenedReplay load={() => openOnlineMatchReplay("m-1")} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    const portraitOf = (side: "you" | "opponent"): string | null =>
      screen.getByTestId(testid.hero(side)).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null;
    expect([portraitOf("you"), portraitOf("opponent")]).toEqual(["gary", "shredder"]);
  });

  it("#1568 OpenedReplay offers Try again when the source could not be loaded, and plays once it can", async () => {
    const load = vi
      .fn<() => Promise<ReplaySource>>()
      .mockRejectedValueOnce(new ReplayFailure("error", "Couldn't reach JackiOh."))
      .mockResolvedValueOnce(fakeReplaySource(steps));
    render(
      <CatalogContext.Provider value={lookup}>
        <OpenedReplay load={load} onLeave={vi.fn()} />
      </CatalogContext.Provider>,
    );

    expect(await screen.findByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");
    expect(screen.getByTestId(replayTestid.retry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(replayTestid.retry));
    expect(screen.getByTestId(replayTestid.loading)).toBeInTheDocument();
    expectSkeleton(screen.getByTestId(replayTestid.loading), "panel");

    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(load).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("#5872 OpenedReplay reads once per attempt: a new load on a re-render starts no read, and Try again asks the newest", async () => {
    const first = vi.fn<() => Promise<ReplaySource>>().mockRejectedValue(new ReplayFailure("error", "Couldn't reach JackiOh."));
    const second = vi.fn<() => Promise<ReplaySource>>().mockResolvedValue(fakeReplaySource(steps));
    const view = (load: () => Promise<ReplaySource>): ReactElement => (
      <CatalogContext.Provider value={lookup}>
        <OpenedReplay load={load} onLeave={vi.fn()} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(view(first));
    expect(await screen.findByTestId(replayTestid.failure)).toHaveTextContent("Couldn't reach JackiOh.");

    rerender(view(second));
    expect(second).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(replayTestid.retry));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(first).toHaveBeenCalledTimes(1);
    expect(second).toHaveBeenCalledTimes(1);
  });
});
