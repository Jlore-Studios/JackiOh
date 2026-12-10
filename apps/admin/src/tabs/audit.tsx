// Audit tab (order 80): the Audit section as it is.

import type { ReactElement } from "react";

import { Audit as AuditSection } from "../Audit.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function AuditTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/audit" data-testid={testids.overviewTile("audit")}>
        Audit
      </a>
      <p className="note">Every recorded admin action, newest first.</p>
    </div>
  );
}

function AuditPanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <AuditSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = { id: "audit", title: "Audit", order: 80, Tile: AuditTile, Panel: AuditPanel };
