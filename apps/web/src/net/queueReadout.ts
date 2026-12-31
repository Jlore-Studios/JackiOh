// What the queue search says about the wait (R640002, R3729001): the expected wait per mode, as the server
// counted it over the last hour, read for the shell's queue banner (`shell/QueueBanner.tsx`) and `/play`'s
// tiles. Informational only (CLAUDE.md rule 7): a read that fails leaves the readout as it was, and nothing
// waits on it.

import { isDeviceKey } from "./guest.ts";
import { useCallback, useEffect, useState } from "react";

import { QUEUE_POPULATION_POLL_SECONDS } from "@jackioh/server-config";
import { pollWhileVisible } from "../game/net.ts";
import { formatNumber, t } from "../i18n/i18n.ts";
import { getPopulation, type PopulationResponse } from "./api.ts";
import { attempt } from "./errors.ts";

/** Unit conversion, not configuration. */
const MS_PER_SECOND = 1000;
const SECONDS_PER_MINUTE = 60;

/** R640002: an expected wait the server counted, in seconds, as its tile says it. */
export function waitWords(seconds: number): string {
  if (seconds < SECONDS_PER_MINUTE) return t("Usually under {n} s", { n: formatNumber(seconds) });
  return t("Usually under {n} min", { n: formatNumber(Math.ceil(seconds / SECONDS_PER_MINUTE)) });
}

/** R3792000: the wait's unreachable notice, one sentence for `/play` and the shell banner alike. */
export function queueUnreachableWords(): string {
  return t("Can't reach the server. Still trying…");
}

/**
 * R3729001: the population readout, read once when the caller mounts, then every
 * `QUEUE_POPULATION_POLL_SECONDS` while `active` (a hidden tab reads nothing: the read holds no ticket, R3205000).
 * Null until the first read answers, and after a failed one with nothing before it.
 */
export function useQueueReadout(token: string, active: boolean): PopulationResponse | null {
  const [population, setPopulation] = useState<PopulationResponse | null>(null);
  const read = useCallback(
    (canceled: () => boolean): void => {
      attempt(() => getPopulation(token)).then(
        (answer) => {
          if (!canceled()) setPopulation(answer);
        },
        () => undefined,
      );
    },
    [token],
  );

  // R10420005: the server answers a guest no readout.
  const none = isDeviceKey(token);

  useEffect(() => {
    if (none) return undefined;
    let done = false;
    read(() => done);
    return () => {
      done = true;
    };
  }, [none, read]);

  useEffect(() => {
    if (!active || none) return;
    let done = false;
    const stop = pollWhileVisible(() => {
      read(() => done);
    }, QUEUE_POPULATION_POLL_SECONDS * MS_PER_SECOND);
    return () => {
      done = true;
      stop();
    };
  }, [none, read, active]);

  return population;
}
