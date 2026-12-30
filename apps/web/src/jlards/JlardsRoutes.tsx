// #10376: everything under `/jlards`, one chunk that `main.tsx` opens: today the game against the AI. As Battlegrounds'
// (`battlegrounds/BattlegroundsRoutes.tsx`), it is a missing page like any other where the server has the mode closed;
// a dev or e2e build, which may have no server, has it open.

import { useEffect, useState, type ComponentType, type ReactElement, type ReactNode } from "react";

import { shellTestid } from "../auth/testids.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { askJlardsOpen } from "../net/jlards.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { routeChunk } from "../routes/routeChunk.tsx";
import { HomeLink, Loading, ShellPanel } from "../shell/Loading.tsx";

const practice = routeChunk(() => import("../routes/practice.tsx"));

export type JlardsRoutesProps = {
  path: string;
  EngineGate: ComponentType<{ children: ReactNode }>;
  NotFound: ComponentType<{ path: string }>;
};

export default function JlardsRoutes({ path, EngineGate, NotFound }: JlardsRoutesProps): ReactElement {
  // Read as it renders, so a test can stub MODE.
  const always = import.meta.env.MODE !== "production";
  const said = useJlardsOpen();
  const open = always ? true : said;
  // A screen once shown stays: closing the mode ends no game.
  const [shown, setShown] = useState(open === true);
  if (open === true && !shown) setShown(true);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const asking = open === null && failure === null;
  useEffect(() => {
    if (!asking) return undefined;
    const request = new AbortController();
    askJlardsOpen(request.signal).catch((cause: unknown) => {
      if (!request.signal.aborted) setFailure(readFailureOf(cause));
    });
    return () => {
      request.abort();
    };
  }, [asking]);

  if (shown) {
    return (
      <EngineGate>
        <practice.Screen page="jlards" />
      </EngineGate>
    );
  }
  if (open === false) return <NotFound path={path} />;
  if (failure === null) return <Loading what="Loading…" slow skeleton="panel" />;
  return (
    <ShellPanel>
      <LoadFailed
        what={t("This page didn't load.")}
        failure={failure}
        onRetry={() => {
          setFailure(null);
        }}
      >
        <HomeLink testId={shellTestid.home} />
      </LoadFailed>
    </ShellPanel>
  );
}
