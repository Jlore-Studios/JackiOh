// R9589000: the practice worker as a test drives it (`test/fakeWorker.ts`), and a tab whose build the site
// has or has not moved on from.

import { onTestFinished, vi } from "vitest";

import { isEngineHandoff, type PracticeEngineHandoff, type PracticeRequest } from "../practice/protocol.ts";
import { fakeWorkers, type FakeWorker } from "./fakeWorker.ts";

/** The page's entry script and the deployed `version.json`, for this test; the tab has made no reload. */
export function stubDeployedBuild(build: "stale" | "current"): void {
  const script = document.createElement("script");
  script.type = "module";
  script.src = "/assets/index-running.js";
  document.head.append(script);
  window.sessionStorage.clear();
  const entry = build === "stale" ? "/assets/index-next.js" : "/assets/index-running.js";
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.resolve(new Response(JSON.stringify({ entry }), { status: 200 }))),
  );
  onTestFinished(() => {
    script.remove();
    window.sessionStorage.clear();
  });
}

/** `fakeWorkers`, keeping the practice ones: newest last. */
export function practiceWorkers(): () => FakeWorker[] {
  const made = fakeWorkers();
  return () => made.filter((worker) => String(worker.url).includes("practice.worker"));
}

/** The requests a worker was sent, without the engine's handoff. */
export function requestsOf(worker: FakeWorker): PracticeRequest[] {
  return (worker.told() as (PracticeRequest | PracticeEngineHandoff)[]).flatMap((message) =>
    isEngineHandoff(message) ? [] : [message],
  );
}
