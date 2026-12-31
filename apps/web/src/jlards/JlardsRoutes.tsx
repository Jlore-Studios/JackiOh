// #10376, #10378: everything under `/jlards`, one chunk that `main.tsx` opens. As Battlegrounds'
// (`battlegrounds/BattlegroundsRoutes.tsx`), each is a missing page like any other where the server has the mode closed
// (R10378000); a dev or e2e build, which may have no server, always has the game against the AI. The gates and the 404
// are the app's, handed in: its module is no other's import.

import { useEffect, useState, type ComponentType, type ReactElement, type ReactNode } from "react";

import { shellTestid } from "../auth/testids.ts";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { t } from "../i18n/i18n.ts";
import type { GatedProps } from "../main.tsx";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { askJlardsOpen } from "../net/jlards.ts";
import { useJlardsOpen } from "../net/jlardsOpen.ts";
import { paths } from "../net/navigate.ts";
import { routeChunk } from "../routes/routeChunk.tsx";
import { HomeLink, Loading, ShellPanel } from "../shell/Loading.tsx";
import Door from "./Door.tsx";
import HowToPlay from "./HowToPlay.tsx";

const practice = routeChunk(() => import("../routes/practice.tsx"));

export type JlardsRoutesProps = {
  path: string;
  signedIn: boolean;
  Gated: ComponentType<GatedProps>;
  EngineGate: ComponentType<{ children: ReactNode }>;
  NotFound: ComponentType<{ path: string }>;
};

export default function JlardsRoutes({ path, signedIn, Gated, EngineGate, NotFound }: JlardsRoutesProps): ReactElement {
  // Read as it renders, so a test can stub MODE.
  const always = path === paths.jlardsPractice && import.meta.env.MODE !== "production";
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
    switch (path) {
      case paths.jlardsPractice:
        return (
          <EngineGate>
            <practice.Screen page="jlards" />
          </EngineGate>
        );
      case paths.jlardsHowTo:
        return (
          <EngineGate>
            <HowToPlay />
          </EngineGate>
        );
      default:
        return signedIn ? (
          <Gated engine>
            {(account) => (
              <EngineGate>
                <Door token={account.token} />
              </EngineGate>
            )}
          </Gated>
        ) : (
          <Door token={null} />
        );
    }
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
