// A card as it stands on the table, the fight's own two faces: a Unit's portrait with its stats, tier and keyword marks,
// and a backrow card or a tavern spell as its picture and name. The whole card is a hover or a hold away.

import type { ReactElement } from "react";

import type { BgCardView } from "@jackioh/run";
import type { UnitView } from "@jackioh/shared";

import { CardFace, MinionFace, type FaceModel } from "../cards/index.ts";
import { useCardSettings } from "../cards/settings.ts";
import { usePhonePortrait } from "../game/phoneBar.ts";
import { bgEntry } from "./content.ts";
import { TableBadges } from "./TableBadges.tsx";

/** Whether its words, or what the shop gave it, act as it dies: the board's skull. */
function hasDeath(card: BgCardView): boolean {
  const found = card.id === undefined || card.vanilla === true ? null : bgEntry(card.id);
  const text = found?.kind === "unit" ? (card.radiant ? found.entry.radiantText : found.entry.text) : "";
  return card.will !== undefined || /\bDeath:/.test(text);
}

function unitOf(card: BgCardView, face: FaceModel): UnitView {
  return {
    instanceId: `bg-${String(card.uid)}`,
    defId: face.defId,
    radiant: card.radiant,
    cost: 0,
    owner: "p1",
    controller: "p1",
    attack: card.attack,
    health: card.health,
    maxHealth: card.health,
    keywords: face.keywords,
    armor: 0,
    position: "ATK",
    counters: {},
    buried: 0,
    canAct: false,
    ...(card.vanilla === true ? { vanilla: true as const } : {}),
    ...(hasDeath(card) ? { hasDeath: true as const } : {}),
  };
}

/**
 * R9962002: a card for sale wears no look; one on the lanes its seat's, unless the board's setting draws them plain (R9235000).
 * #10444: on a phone held upright its marks stand beside the face, as a duel's do (`game/FieldBadges.tsx`).
 */
export function TableFace({ card, face, sold }: { card: BgCardView; face: FaceModel; sold: boolean }): ReactElement {
  const plain = useCardSettings().boardDefaultLooks || sold;
  const offFace = usePhonePortrait();
  return (
    <>
      {face.type === "Unit" ? (
        <MinionFace face={face} unit={unitOf(card, face)} defaultLooks={plain} keywordsOffFace={offFace} eagerArt />
      ) : (
        <CardFace face={face} layout="compact" onBoard defaultLooks={plain} marksOffFace={offFace} eagerArt />
      )}
      {offFace && <TableBadges face={face} />}
    </>
  );
}
