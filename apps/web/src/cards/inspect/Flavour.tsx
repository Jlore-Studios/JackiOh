// A card's flavour line and artist credit (R660) where a card is read at leisure (hover preview, touch
// sheet, detail view), never on a face, where the rules have the room. Presentation only. R711000: a
// Chinese reader shown a card the view flagged Chinese (R1301) also gets the easter egg line there, in
// Traditional for a Traditional reader (#9607).

import type { ReactElement } from "react";
import type { CardFlavour } from "@jackioh/cards";
import { readsChinese, t, useLocale } from "../../i18n/i18n.ts";
import { flavourFor, useFlavour } from "../flavour.ts";
import { INSPECT_ARTIST, INSPECT_FLAVOUR } from "./testids.ts";

/** R711000: the easter egg line inside the flavour block. */
export const INSPECT_EASTER = "inspect-easter-egg";

type FlavourProps = {
  defId: string;
  /** R711000: the card is one the view flagged Chinese (`FaceModel.flagged`); a Chinese reader gets the egg line. */
  easter?: boolean;
  /** For tests. Absent: the loaded sidecar, once `loadFlavour()` has filled it. */
  sidecar?: Readonly<Record<string, CardFlavour>>;
};

/** R711000: whether the card's reader gets the easter egg line: Chinese flagged, read in Chinese (#9607). */
export function showsEasterEgg(face: { flagged?: boolean }): boolean {
  return face.flagged === true && readsChinese();
}

export function Flavour({ defId, sidecar, easter = false }: FlavourProps): ReactElement | null {
  useLocale();
  const loaded = useFlavour();
  const entry = flavourFor(defId, sidecar ?? loaded ?? {});
  const egg = easter && readsChinese();
  if (entry === null && !egg) return null;
  return (
    <div className="inspect-flavour" data-testid={INSPECT_FLAVOUR}>
      {egg ? (
        <p className="inspect-flavour-text" data-testid={INSPECT_EASTER}>
          {t("This would be translated to Chinese, but it's already in Chinese!")}
        </p>
      ) : null}
      {entry?.flavour === undefined ? null : <p className="inspect-flavour-text">{entry.flavour}</p>}
      {entry?.artist === undefined ? null : (
        <p className="inspect-artist" data-testid={INSPECT_ARTIST}>
          {t("Art by {artist}", { artist: entry.artist })}
        </p>
      )}
    </div>
  );
}
