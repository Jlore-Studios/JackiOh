// Which Unit is in a Sack (R10354004). Everyone sees it go in, so the fight's own events say it: its picture is on the Sack,
// and the Sack's face names it.

import type { CardView, PlayerView } from "@jackioh/shared";

import { CATALOG } from "@jackioh/cards";

import { CardArt } from "../../cards/art/CardArt.tsx";
import { cardInView } from "../../game/cardInView.ts";
import type { CardLookup } from "../../game/catalog.ts";
import { t } from "../../i18n/i18n.ts";

type Held = { defId: string; radiant: boolean };

/** The Unit in each card that ever holds one, and the definitions of those cards. */
function heldIn(views: readonly PlayerView[]): { units: ReadonlyMap<string, Held>; holders: ReadonlySet<string> } {
  const units = new Map<string, Held>();
  const holders = new Set<string>();
  views.forEach((view, at) => {
    for (const event of view.events) {
      if (event.type !== "held") continue;
      const before = views[at - 1];
      const radiant = before !== undefined && cardInView(before, event.instanceId)?.radiant === true;
      units.set(event.holderId, { defId: event.defId, radiant });
      for (const made of view.events) if (made.type === "summoned" && made.instanceId === event.holderId) holders.add(made.defId);
    }
  });
  return { units, holders };
}

/** `lookup` for the fight of `views`, whose holders say what they hold. */
export function withHeld(lookup: CardLookup, views: readonly PlayerView[]): CardLookup {
  const { units, holders } = heldIn(views);
  if (holders.size === 0) return lookup;
  const inside = (card: CardView | undefined): Held | undefined => (card === undefined ? undefined : units.get(card.instanceId));
  return (defId, radiant) => {
    const info = lookup(defId, radiant);
    if (info === undefined || !holders.has(defId)) return info;
    return {
      ...info,
      finish: (drawn, card) => {
        const face = info.finish?.(drawn, card) ?? drawn;
        const held = inside(card);
        const name = held === undefined ? undefined : lookup(held.defId, held.radiant)?.name;
        if (name === undefined) return face;
        const text = t("{name} is in this. It gets out with all its Health.", { name });
        return { ...face, grants: [...face.grants, { full: text, spans: [{ kind: "text", text }] }] };
      },
      badge: (card) => {
        const held = inside(card);
        const def = held === undefined ? undefined : CATALOG[held.defId];
        if (held === undefined || def === undefined) return null;
        return (
          <span className="bg-held" data-held={held.defId} aria-hidden="true">
            <CardArt defId={def.id} radiant={held.radiant} tags={def.tags} type={def.type} shape="oval" name={def.name} />
          </span>
        );
      },
    };
  };
}
