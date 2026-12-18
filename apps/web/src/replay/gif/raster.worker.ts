// The raster's worker entry (#513): progress, then the bytes, or `unsupported` where it cannot draw. `self`
// is typed with a local interface: the `WebWorker` lib would clash with the `DOM` lib (as `practice.worker.ts` does).

import { canvasContext, rasterize } from "./raster.ts";
import type { RasterAnswer, RasterRequest } from "./raster.ts";
import { messageOf } from "../../net/errors.ts";

type RasterWorkerScope = {
  onmessage: ((event: MessageEvent<RasterRequest>) => void) | null;
  postMessage(message: RasterAnswer, transfer?: Transferable[]): void;
};

const scope = self as unknown as RasterWorkerScope;

scope.onmessage = (event) => {
  const { plan, assets, maxBytes } = event.data;
  const ctx = typeof OffscreenCanvas === "function" ? canvasContext(plan.width, plan.height) : null;
  if (ctx === null) {
    scope.postMessage({ type: "unsupported" });
    return;
  }
  rasterize(ctx, plan, assets, {
    maxBytes,
    aborted: () => false,
    onFrame: (frame) => {
      scope.postMessage({ type: "frame", frame });
    },
  }).then(
    (bytes) => {
      if (bytes === null) scope.postMessage({ type: "over" });
      else scope.postMessage({ type: "done", bytes }, [bytes.buffer]);
    },
    (cause: unknown) => {
      scope.postMessage({ type: "failed", message: messageOf(cause) });
    },
  );
};
