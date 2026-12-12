// The Daily screen's own numbers (#3727, rule 9); the rules' numbers are `dailyConstants`, from the WebAssembly module.

/** The text counts hours, so a minute is plenty. */
export const DAILY_TICK_MS = 60_000;

/** While the tab shows, and (R3205000) once more when it shows again. An end on the opponent's move leaves `dailyWaiting` unchanged (R3840000); one on the player's lowers it, read at once (R6544000). Slow on purpose: a count change is read at once. */
export const DAILY_REREAD_MS = 60_000;

/** So sign-out can drop it without waiting on the worker. */
export const DAILY_PUSH_ENDPOINT_KEY = "jackioh.daily.pushEndpoint";

/** At the site's root so its scope is the site. */
export const DAILY_SERVICE_WORKER_PATH = "/sw.js";
