// Node-side tasks. Registered from cypress.config.ts's setupNodeEvents.

import { awaitServer, type AwaitServerCommand } from "./awaitServer.ts";
import { legibilityClip, legibilityReport, type LegibilityReport } from "./legibility.ts";
import { tutorialLessons } from "./lessons.ts";
import { resetRateLimits } from "./rateLimits.ts";
import { replayHash, type ReplayHashPayload } from "./replay.ts";
import { stayQueued, stopQueued, type StayQueuedCommand } from "./stayQueued.ts";
import { wsPlayer, type WsPlayerCommand } from "./wsPlayer.ts";

/** The API's origin, as specs read it (`server.http()` in support/config.ts, from cypress.config.ts's `expose`). */
function apiOrigin(config: Cypress.PluginConfigOptions): string {
  const value: unknown = config.expose.apiUrl;
  return typeof value === "string" && value.length > 0 ? value : "http://localhost:8787";
}

export function registerTasks(
  on: Cypress.PluginEvents,
  config: Cypress.PluginConfigOptions,
): void {
  on("task", {
    /** Spec 06 / M6 gate: the second player, driven from Node. */
    wsPlayer(command: WsPlayerCommand) {
      return wsPlayer(command);
    },
    /** Specs 19 and 37: a seat enqueued over HTTP keeps polling like a queued client (R897000). */
    stayQueued(command: StayQueuedCommand) {
      return stayQueued(command);
    },
    /** Spec 49: the server's answer, once it says what the spec waits for (a match, a rated game). */
    awaitServer(command: AwaitServerCommand) {
      return awaitServer(command);
    },
    /** Spec 01: fold the recorded log through the engine and compare state hashes. */
    replayHash(payload: ReplayHashPayload) {
      return replayHash(config.projectRoot, payload);
    },
    /** Spec 64: a recorded scenario's replay file and true tree (#8518). */
    legibilityClip(name: string) {
      return legibilityClip(config.projectRoot, name);
    },
    /** Spec 64: the benchmark's report, JSON and markdown, under the artifacts folder. */
    legibilityReport(report: LegibilityReport) {
      return legibilityReport(config.projectRoot, report);
    },
    /** Specs 22 and 23: the tutorial's lessons as apps/web's source states them. */
    tutorialLessons() {
      return tutorialLessons(config.projectRoot);
    },
    /** Surface a message in the terminal (Cypress swallows console.log from the browser). */
    log(message: unknown) {
      console.log(typeof message === "string" ? message : JSON.stringify(message));
      return null;
    },
  });

  // Every spec file starts from a clean set of sockets, and (R7887000) with every fixture account's whole R109
  // minute, once nothing of the last spec's is left to spend it.
  on("before:spec", async () => {
    stopQueued();
    await wsPlayer({ action: "reset" });
    await resetRateLimits(apiOrigin(config));
  });
  on("after:spec", async () => {
    stopQueued();
    await wsPlayer({ action: "reset" });
  });
}
