// The run's map (DR14 part F, #2707) as one climbing path read bottom to top (#3587). Only the nodes the one stood on
// leads to can be chosen (`go`, R3583000); the rest stay focusable for their details. Presentation only (rule 7): the
// run answers every rule, and every word goes through `t()` at render.

import { useEffect, useRef, type ReactElement } from "react";

import type { RunContent, RunNodeKind, RunState } from "@jackioh/run";

import { t } from "../../i18n/i18n.ts";
import { MapGraph } from "./MapGraph.tsx";
import { NodeIcon } from "./NodeIcon.tsx";
import { dungeonMapTestid } from "./testids.ts";
import type { SendRunAction } from "./RunDisplay.tsx";

/** Untranslated; `t()` at render, never at module scope. */
export const NODE_LABELS: Readonly<Record<RunNodeKind, string>> = {
  fight: "Fight",
  elite: "Elite",
  ghost: "Ghost",
  miniBoss: "Mini-boss",
  boss: "Final boss",
  shop: "Shop",
  campfire: "Campfire",
  event: "Event",
  chest: "Chest",
  shrine: "Shrine",
};

/**
 * R3583000: the next row's columns `go` may step onto, by the run's own `next`: the whole first row before the
 * first step. The run still answers every step (rule 7); this only says which buttons are live.
 */
export function nextCols(run: RunState): readonly number[] {
  if (run.row === null) return (run.map[0] ?? []).map((_node, col) => col);
  return run.map[run.row]?.[run.col]?.next ?? [];
}

type MapScreenProps = {
  run: RunState;
  content: RunContent;
  /** The columns stepped onto, one per `go`; the graph marks the path walked. */
  trail: readonly number[];
  send: SendRunAction;
};

export function MapScreen({ run, content, trail, send }: MapScreenProps): ReactElement {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    // No current node to scroll to yet: the live first row sits at the bottom, so open there, not at the boss.
    if (run.row === null && scrollRef.current !== null) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [run.row]);
  return (
    <section className="dungeon-run-map" data-testid={dungeonMapTestid.map} aria-label={t("Map")}>
      <div className="dungeon-run-map__scroll" ref={scrollRef}>
        <MapGraph run={run} content={content} trail={trail} send={send} />
      </div>
      <div
        className="dungeon-run-map__legend"
        data-testid={dungeonMapTestid.mapLegend}
        role="list"
        aria-label={t("Legend")}
      >
        {(Object.keys(NODE_LABELS) as RunNodeKind[]).map((kind) => (
          <span
            className="dungeon-run-map__legend-item"
            data-testid={dungeonMapTestid.mapLegendItem(kind)}
            role="listitem"
            key={kind}
          >
            <NodeIcon kind={kind} />
            {t(NODE_LABELS[kind])}
          </span>
        ))}
      </div>
    </section>
  );
}
