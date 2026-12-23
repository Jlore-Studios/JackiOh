// The run's climbing-path map (#3587), read bottom to top: jittered badges on grid columns, one SVG line per
// edge, the walked path bold. Presentation only (rule 7): the run answers every step, the screen only reads its
// `next` edges, and every word goes through `t()` at render.

import { useEffect, useRef, useState, useSyncExternalStore, type ReactElement } from "react";

import type { RunContent, RunNodeKind, RunState } from "@jackioh/run";

import { queryList, subscribeTo } from "../../game/mediaQuery.ts";
import { formatNumber, t } from "../../i18n/i18n.ts";
import { MAP_WIDE_QUERY } from "../config.ts";
import { NodeIcon } from "./NodeIcon.tsx";
import { dungeonMapTestid } from "./testids.ts";
import { NODE_LABELS, nextCols } from "./MapScreen.tsx";
import { passiveName, type SendRunAction } from "./RunDisplay.tsx";

/** The column pitch and the most a badge strays sideways from its column's middle, both in px. */
export type MapLayout = { colW: number; jitterX: number };
/**
 * A phone's map (#8946): seven columns span 322 px and fit 360. A jitter of 1 keeps neighbouring badges'
 * centres 44 px apart or more, so two badges never overlap.
 */
export const MAP_NARROW: MapLayout = { colW: 46, jitterX: 1 };
/** Where there is room: neighbouring badges' centres stay 79 px apart or more, clear of a 76 px caption. */
export const MAP_WIDE: MapLayout = { colW: 88, jitterX: 5 };
/** px: a badge with its captions stacked under it. */
export const MAP_ROW_H = 140;
/** px; the button is its badge, its captions hanging below, so every tap target is 44 px or more. */
export const MAP_BADGE = 44;
/** px, for the emblem at the top and the two mini-bosses. */
export const MAP_BADGE_BOSS = 64;
/** px up or down: the map reads as drawn paths, never a spreadsheet. */
export const MAP_JITTER_Y = 5;
/** px, bold against the thin lines around it. */
export const MAP_WALKED_W = 3;

/** An integer inside ±`reach`, never `Math.random`, so the map holds still across renders. */
function jitterOf(hash: number, reach: number): number {
  const span = reach * 2 + 1;
  return ((hash % span) + span) % span - reach;
}

export function mapJitter(row: number, column: number, layout: MapLayout): { x: number; y: number } {
  return {
    x: jitterOf(row * 7 + column * 13 + 3, layout.jitterX),
    y: jitterOf(row * 11 + column * 5 + 7, MAP_JITTER_Y),
  };
}

export function mapBadge(kind: RunNodeKind): number {
  return kind === "boss" || kind === "miniBoss" ? MAP_BADGE_BOSS : MAP_BADGE;
}

/** Row 0 at the bottom; the node's button is its badge, centred on `x`, `y`: its corner is `left`, `top`. */
export function mapCenter(
  rowCount: number,
  row: number,
  column: number,
  badge: number,
  layout: MapLayout,
): { x: number; y: number; left: number; top: number } {
  const jitter = mapJitter(row, column, layout);
  const x = column * layout.colW + layout.colW / 2 + jitter.x;
  const y = (rowCount - 1 - row) * MAP_ROW_H + 52 + jitter.y;
  return { x, y, left: x - badge / 2, top: y - badge / 2 };
}

/** `to` is an index of the next row. */
export type MapEdge = { fromRow: number; fromCol: number; to: number };

/** As each node's own `next` names it (R3583000). */
export function mapEdges(run: RunState): MapEdge[] {
  return run.map.flatMap((nodes, fromRow) =>
    nodes.flatMap((node, fromCol) => node.next.map((to) => ({ fromRow, fromCol, to }))),
  );
}

function subscribeWide(onChange: () => void): () => void {
  return subscribeTo(MAP_WIDE_QUERY, onChange);
}

function isWide(): boolean {
  return queryList(MAP_WIDE_QUERY)?.matches === true;
}

/** Which outer column a node stands in, so its open tip grows inward, inside the map. */
function tipAlign(column: number, cols: number): "start" | "end" | undefined {
  if (column < 2) return "start";
  return column >= cols - 2 ? "end" : undefined;
}

type MapGraphProps = {
  run: RunState;
  content: RunContent;
  /** The columns stepped onto, one per `go`; a short trail simply marks what lines up. */
  trail: readonly number[];
  send: SendRunAction;
};

/**
 * Every node focusable in climbing order. Only the nodes the one stood on leads to are live; the rest keep
 * `aria-disabled` and tap open their details instead of sending anything.
 */
export function MapGraph({ run, content, trail, send }: MapGraphProps): ReactElement {
  const next = (run.row ?? -1) + 1;
  const open = nextCols(run);
  const rowCount = run.map.length;
  const cols = Math.max(1, ...run.map.flatMap((nodes) => nodes.map((node) => node.column + 1)));
  // Badges and lines read the one layout, so they move together.
  const wide = useSyncExternalStore(subscribeWide, isWide, () => false);
  const layout = wide ? MAP_WIDE : MAP_NARROW;
  const width = cols * layout.colW;
  const height = rowCount * MAP_ROW_H;
  const edges = mapEdges(run);
  const centerOf = (row: number, col: number): { x: number; y: number } => {
    const node = run.map[row]?.[col];
    const column = node?.column ?? col;
    return mapCenter(rowCount, row, column, MAP_BADGE, layout);
  };
  // Held open until another node is tapped (`hover` and focus show theirs through CSS alone).
  const [openKey, setOpenKey] = useState<string | null>(null);
  const currentRef = useRef<HTMLButtonElement | null>(null);
  useEffect(() => {
    // jsdom draws no layout, so the scroll call stays optional.
    currentRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [run.row, run.col]);
  return (
    <div
      className="dungeon-run-map__graph"
      data-testid={dungeonMapTestid.mapGraph}
      data-layout={wide ? "wide" : "narrow"}
      style={{ width, height }}
    >
      <svg
        className="dungeon-run-map__lines"
        width={width}
        height={height}
        viewBox={`0 0 ${String(width)} ${String(height)}`}
        aria-hidden="true"
      >
        {edges.map(({ fromRow, fromCol, to }) => {
          const from = centerOf(fromRow, fromCol);
          const into = centerOf(fromRow + 1, to);
          const walked = trail[fromRow] === fromCol && trail[fromRow + 1] === to;
          const live =
            run.row !== null && fromRow === run.row && fromCol === run.col && open.includes(to);
          const dim = run.row !== null && fromRow < run.row && !walked;
          return (
            <line
              key={`${String(fromRow)}-${String(fromCol)}-${String(to)}`}
              data-testid={dungeonMapTestid.mapEdge(fromRow, fromCol, to)}
              data-walked={walked ? "true" : undefined}
              data-live={live ? "true" : undefined}
              data-dim={dim ? "true" : undefined}
              x1={from.x}
              y1={from.y}
              x2={into.x}
              y2={into.y}
            />
          );
        })}
      </svg>
      {run.map.map((nodes, row) =>
        nodes.map((node, col) => {
          const name = t(NODE_LABELS[node.kind]);
          const live = row === next && open.includes(col);
          const current = run.row === row && run.col === col;
          const walked = trail[row] === col;
          const past = run.row !== null && row < run.row;
          const badge = mapBadge(node.kind);
          const { left, top } = mapCenter(rowCount, row, node.column, badge, layout);
          const key = `${String(row)}-${String(col)}`;
          const label =
            node.enemy === null
              ? t("{node} {col}", { node: name, col: formatNumber(col + 1) })
              : t("{node} {col}: {enemy}", {
                  node: name,
                  col: formatNumber(col + 1),
                  enemy: t(node.enemy.name),
                });
          const relic = node.artifact === null ? null : passiveName(content, node.artifact);
          return (
            <button
              type="button"
              className="dungeon-run-map__node"
              data-testid={dungeonMapTestid.mapNode(row, col)}
              data-kind={node.kind}
              data-live={live ? "true" : undefined}
              data-current={current ? "true" : undefined}
              data-walked={walked ? "true" : undefined}
              data-dim={past && !walked ? "true" : undefined}
              data-open={openKey === key ? "true" : undefined}
              key={key}
              ref={current ? currentRef : undefined}
              style={{ left, top, width: badge, height: badge }}
              aria-label={label}
              aria-disabled={live ? undefined : "true"}
              title={label}
              onClick={() => {
                if (live) {
                  send({ type: "go", col });
                } else {
                  setOpenKey(openKey === key ? null : key);
                }
              }}
            >
              <span
                className="dungeon-run-map__badge"
                aria-hidden="true"
                style={{ width: badge, height: badge }}
              >
                <NodeIcon kind={node.kind} />
              </span>
              <span className="dungeon-run-map__label">{name}</span>
              {node.enemy === null ? null : (
                <>
                  <span className="dungeon-run-map__enemy">{t(node.enemy.name)}</span>
                  <span
                    className="dungeon-run-map__tier"
                    data-testid={dungeonMapTestid.mapTier(row, col)}
                  >
                    {t("Tier {tier}", { tier: formatNumber(node.enemy.tier) })}
                  </span>
                </>
              )}
              {relic === null ? null : (
                <span
                  className="dungeon-run-map__relic"
                  data-testid={dungeonMapTestid.mapArtifact(row, col)}
                >
                  {t("Relic: {name}", { name: relic })}
                </span>
              )}
              {walked ? <span className="dungeon-run-map__visited">{t("Visited")}</span> : null}
              {current ? (
                <span className="dungeon-run-map__current" data-testid={dungeonMapTestid.mapCurrent}>
                  {t("You are here")}
                </span>
              ) : null}
              <span
                className="dungeon-run-map__tip"
                data-testid={dungeonMapTestid.mapTip(row, col)}
                data-align={tipAlign(node.column, cols)}
                aria-hidden="true"
              >
                {name}
                {node.enemy === null
                  ? null
                  : ` · ${t(node.enemy.name)} · ${t("Tier {tier}", { tier: formatNumber(node.enemy.tier) })}`}
                {relic === null ? null : ` · ${t("Relic: {name}", { name: relic })}`}
              </span>
            </button>
          );
        }),
      )}
    </div>
  );
}
