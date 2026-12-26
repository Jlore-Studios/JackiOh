// The collection's printed face (§10.10) from that version's snapshot (R388). cards/ is imported by path,
// not its barrel, whose detail view holds the History section that holds this face: an import loop.

import { useMemo, type ReactElement } from "react";

import type { CardDef } from "@jackioh/shared";

import { CardFace } from "../cards/CardFace.tsx";
import { faceModel } from "../cards/model.ts";
import { NearFace } from "../cards/NearFace.tsx";
import { useLocale } from "../i18n/i18n.ts";
import type { FaceKey } from "./diff.ts";

type Printed = { def: CardDef; face: FaceKey };

/** Its own component, so a holder that has not drawn it makes no call into the engine module. */
function PrintedFace({ def, face, lazyArt }: Printed & { lazyArt: boolean }): ReactElement {
  const locale = useLocale();
  const model = useMemo(() => faceModel({ defId: def.id, def, radiant: face === "radiant" }, locale), [def, face, locale]);
  return <CardFace face={model} layout="full" lazyArt={lazyArt} />;
}

/**
 * `deferred` (#9420), for a long list: the face is drawn once its box nears the screen, with lazy art. The
 * box keeps its 5:7 either way, and patches.css lets the browser skip it.
 */
export function PatchFace({ def, face, deferred = false }: Printed & { deferred?: boolean }): ReactElement {
  if (deferred) {
    return (
      <NearFace className="patch-face patch-face--deferred" data-face={face}>
        <PrintedFace def={def} face={face} lazyArt />
      </NearFace>
    );
  }
  return (
    <span className="patch-face" data-face={face}>
      <PrintedFace def={def} face={face} lazyArt={false} />
    </span>
  );
}
