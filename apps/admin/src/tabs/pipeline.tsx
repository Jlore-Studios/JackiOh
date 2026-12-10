// Pipeline tab (order 100): what is live where, the super runs, the alerts and the hosts' usage (#6028).

import type { ReactElement } from "react";

import { Pipeline as PipelineSection } from "../Pipeline.tsx";
import type { Tab, TabPanelProps } from "../tabs.ts";
import { testids } from "../testids.ts";

function PipelineTile(): ReactElement {
  return (
    <div className="card">
      <a href="#/pipeline" data-testid={testids.overviewTile("pipeline")}>
        Pipeline
      </a>
      <p className="note">What is live where, the super runs, the alerts and the hosts' usage.</p>
    </div>
  );
}

function PipelinePanel({ api, revision, working, run }: TabPanelProps): ReactElement {
  return <PipelineSection api={api} revision={revision} working={working} run={run} />;
}

export const tab: Tab = { id: "pipeline", title: "Pipeline", order: 100, Tile: PipelineTile, Panel: PipelinePanel };
