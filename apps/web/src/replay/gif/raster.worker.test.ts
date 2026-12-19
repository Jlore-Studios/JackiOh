// #8158: the raster worker reports a rejected raster with the shared failure sentence.

import { afterAll, describe, expect, it, vi } from "vitest";

import { messageOf } from "../../net/errors.ts";
import type { Ctx2D, RasterAnswer } from "./raster.ts";
import type { RasterRequest } from "./raster.ts";

const rejected = vi.hoisted(() => ({ cause: undefined as unknown }));

vi.mock("./raster.ts", async (actual) => {
  const real = await actual<typeof import("./raster.ts")>();
  return {
    ...real,
    canvasContext: () => ({}) as unknown as Ctx2D,
    rasterize: () => Promise.reject(rejected.cause),
  };
});

type Scope = {
  onmessage: ((event: { data: RasterRequest }) => void) | null;
  postMessage(message: RasterAnswer): void;
};

const posted: RasterAnswer[] = [];
const scope: Scope = {
  onmessage: null,
  postMessage: (message) => {
    posted.push(message);
  },
};
vi.stubGlobal("self", scope);
vi.stubGlobal("OffscreenCanvas", function () {});
await import("./raster.worker.ts");

afterAll(() => {
  vi.unstubAllGlobals();
});

function send(cause: unknown): void {
  rejected.cause = cause;
  posted.length = 0;
  scope.onmessage?.({
    data: {
      plan: { width: 1, height: 1, fps: 1, frames: [] },
      assets: { faces: {}, portraits: {} },
      maxBytes: 1,
    },
  });
}

describe("#8158 the raster worker's failure message", () => {
  it("#8158 a raster that rejects with an Error posts its message", async () => {
    const cause = new Error("boom");
    send(cause);
    await vi.waitFor(() => {
      expect(posted).toEqual([{ type: "failed", message: "boom" }]);
    });
    expect(posted).toEqual([{ type: "failed", message: messageOf(cause) }]);
  });

  it("#8158 a raster that rejects with a non-Error posts String(cause)", async () => {
    const causes: unknown[] = ["offline", { code: 7 }];
    for (const cause of causes) {
      send(cause);
      await vi.waitFor(() => {
        expect(posted).toEqual([{ type: "failed", message: messageOf(cause) }]);
      });
    }
  });
});
