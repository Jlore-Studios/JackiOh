// A seat's starscape map (Stinkyscape #148 Alteran Reach, R1847000). It renders the seat's view alone, which
// carries the map for both seats once its player has first traveled (CLAUDE.md rule 7); the travel is the card's
// Activate ability, offered and refused by the engine.

import type { ReactElement } from "react";

import type { StarscapeNodeView, StarscapeView } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { BadgeBubble } from "./badgeBubble.tsx";
import type { Side } from "./contract.ts";
import "./starscape.css";

function rewardWords(node: StarscapeNodeView): string {
  const amount = formatNumber(node.amount ?? 0);
  switch (node.reward) {
    case "heal":
      return t("Heal your hero by {amount}", { amount });
    case "draw":
      return t("Draw {amount}", { amount });
    case "mana":
      return t("Gain {amount} mana", { amount });
    case "damage":
      return t("Deal {amount} damage to the enemy hero", { amount });
    case "edge":
      return t("The edge of the universe");
    // R8566017: the dealt map's nodes.
    case "empty":
      return t("Empty space");
    case "asteroid":
      return t("Asteroids: add {amount} random Stinkyscape Resource to your hand", { amount });
    case "friendlyDrone":
      return t("Friendly Drone: summon a Drone Interceptor");
    case "jadeComet":
      return t("Jade Comet: add an Auspicious Rock to your hand");
    case "spiceCrate":
      return t("Spice Crate: add a Spice that costs (0) to your hand");
    case "ancientFleet":
      return t("The Ancient Fleet: add a Map to the Ancient Fleet to your hand");
  }
}

// One star of the map (#7094): a bare span would leave its reward words in a hover `title` a
// finger never gets, so, like the title-only badges (badgeBubble.tsx, #6988), the node owns a
// `BadgeBubble` opening the same words beside it on a tap. The hover `title` stays as it was,
// and the node keeps no tab stop and no key, since nothing sits beneath the map to receive a pass-through.
function StarscapeNode({ node, index, at }: { node: StarscapeNodeView; index: number; at: number }): ReactElement {
  const words = rewardWords(node);
  return (
    <BadgeBubble
      className="starscape-node"
      data-reward={node.reward}
      data-here={index + 1 === at ? "true" : undefined}
      data-visited={index + 1 < at ? "true" : undefined}
      title={words}
      note={words}
    />
  );
}

export default function StarscapeMap({ side, starscape }: { side: Side; starscape: StarscapeView }): ReactElement {
  const { nodes, at } = starscape;
  const label = t("Starscape map: node {at} of {total}", { at: formatNumber(at), total: formatNumber(nodes.length) });
  return (
    <span className="starscape" data-testid={`starscape-${side}`} data-at={at} aria-label={label} title={label}>
      {nodes.map((node, index) => (
        <StarscapeNode key={index} node={node} index={index} at={at} />
      ))}
    </span>
  );
}
