// R768000: a replay whose source is not in hand yet: the online match a result screen has just
// shown, whose length is known only once its first page is in (`openOnlineMatchReplay`). One load
// per mount and per Try again (#1568); a failure says why, with the way back.

import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ReactElement } from "react";

import { t } from "../i18n/i18n.ts";
import { BackLink } from "../routes/nav.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import ReplayPlayer, { replayTestid } from "./ReplayPlayer.tsx";
import type { ReplayPlayerProps } from "./ReplayPlayer.tsx";
import { replayFailureOf, replayFailureText } from "./source.ts";
import type { ReplayFailure, ReplaySource } from "./source.ts";

export type OpenedReplayProps = Omit<ReplayPlayerProps, "source"> & {
  /** Called when the component mounts, and again on each Try again. */
  load: () => Promise<ReplaySource>;
};

export default function OpenedReplay({ load, onLeave, ...player }: OpenedReplayProps): ReactElement {
  const [source, setSource] = useState<ReplaySource | null>(null);
  const [failure, setFailure] = useState<ReplayFailure | null>(null);
  const [attempt, setAttempt] = useState(0);

  // Read as each attempt starts: a new `load` on a re-render starts no read of its own.
  const loader = useRef(load);
  useLayoutEffect(() => {
    loader.current = load;
  });
  useEffect(() => {
    let canceled = false;
    loader.current().then(
      (loaded) => {
        if (!canceled) setSource(loaded);
      },
      (cause: unknown) => {
        if (!canceled) setFailure(replayFailureOf(cause));
      },
    );
    return () => {
      canceled = true;
    };
  }, [attempt]);

  if (source !== null) return <ReplayPlayer source={source} onLeave={onLeave} {...player} />;
  return (
    <div className="app-shell">
      <BackLink onPress={onLeave} testId={replayTestid.back} showSettings={false} title={t("Replays")} />
      <ReplayLoadStatus
        failure={failure}
        onRetry={() => {
          setFailure(null);
          setAttempt((before) => before + 1);
        }}
      />
    </div>
  );
}

/** A loading replay, or why it failed with Try again when that can help: what both loaded replays show (`duos/DuosReplay.tsx`). */
export function ReplayLoadStatus({ failure, onRetry }: { failure: ReplayFailure | null; onRetry: () => void }): ReactElement {
  return failure === null ? (
    <Skeleton variant="panel" label={t("Loading the replay…")} testId={replayTestid.loading} />
  ) : (
    <>
      <p className="notice" role="alert" data-testid={replayTestid.failure}>
        {replayFailureText(failure)}
      </p>
      {failure.reason === "error" ? (
        <div className="row">
          <button
            type="button"
            className="button-primary"
            data-testid={replayTestid.retry}
            onClick={onRetry}
          >
            {t("Try again")}
          </button>
        </div>
      ) : null}
    </>
  );
}
