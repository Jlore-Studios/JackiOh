// Moderation tab (order 67, #7860): the accounts whose bot token was disabled for its conduct.

import type { ReactElement } from "react";

import { Moderation as ModerationSection } from "../Moderation.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function ModerationTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/moderation" data-testid={testids.overviewTile("moderation")}>
        Moderation
      </a>
      <p className="note">Accounts whose bot token was disabled for its conduct, to review.</p>
    </div>
  );
}

function ModerationPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <ModerationSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = {
  id: "moderation",
  title: "Moderation",
  order: 67,
  Tile: ModerationTile,
  Panel: ModerationPanel,
};
