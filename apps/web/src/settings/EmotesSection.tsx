// R10041001: the Settings panel's Emotes tab. Every tab's panel stays mounted, and the first load holds this module, so the
// picker's code (its art, its sounds) and its reads wait until the tab is first opened.

import { Suspense, useState, type ReactElement } from "react";

import { LoadFailed } from "../failed/LoadFailed.tsx";
import { PanelErrorBoundary } from "../failed/PanelErrorBoundary.tsx";
import { t } from "../i18n/i18n.ts";
import { routeChunk } from "../routes/routeChunk.tsx";
import { Skeleton } from "../skeleton/Skeleton.tsx";

const emotesPanelChunk = routeChunk(() => import("./EmotesPanel.tsx"));

export function EmotesSection({ active }: { active: boolean }): ReactElement {
  const [opened, setOpened] = useState(active);
  if (active && !opened) setOpened(true);
  return (
    <div data-testid="settings-emotes">
      {opened ? (
        <PanelErrorBoundary
          load={emotesPanelChunk.load}
          fallback={({ busy, retry }) => (
            <LoadFailed
              alert
              compact
              what={t("Your emotes didn't load.")}
              busy={busy}
              onRetry={retry}
              testId="settings-emotes-failed"
              retryTestId="settings-emotes-retry"
            />
          )}
        >
          <Suspense fallback={<Skeleton variant="panel" label={t("Loading your emotes…")} />}>
            <emotesPanelChunk.Screen />
          </Suspense>
        </PanelErrorBoundary>
      ) : null}
    </div>
  );
}
