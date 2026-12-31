// The profile pictures and frames as tiles (#10039, R10039001, R10043002): an owned one's press picks it at once through
// `PUT /api/profile/face`, one of each and no favorites, and a refusal is said in the server's words and changes nothing. A
// picture is one of its own kind, then a hero's portrait (R641). It is tried in the frame worn, and a frame round the
// picture worn. The server decides (CLAUDE.md rule 7).

import { useState, type ReactElement } from "react";

import { useOwnsAccountCosmetic } from "../cards/cosmetics.ts";
import { t } from "../i18n/i18n.ts";
import { putProfileFace } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { drawnFace, type FacePicks, type FaceSlotKind } from "../profile/face.ts";
import { ProfileFace } from "../profile/ProfileFace.tsx";
import { collectionTestid as T, cosmeticKindWords, wardrobeTiles, type AccountTile } from "./collection.ts";
import { CosmeticFullView } from "./CosmeticFullView.tsx";
import { browseTiles, type CosmeticsBrowse } from "./cosmeticsBrowse.ts";
import WardrobeTile from "./WardrobeTile.tsx";
import { useNewMark } from "./wardrobeWear.ts";

import "../settings/settings.css";

export default function FaceTiles({
  token,
  kind,
  picks,
  browse,
  onPicked,
}: {
  token: string;
  kind: FaceSlotKind;
  picks: FacePicks;
  browse?: CosmeticsBrowse;
  onPicked: (face: FacePicks) => void;
}): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const { isNew, seen } = useNewMark();
  const [previewing, setPreviewing] = useState<AccountTile | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const slot = kind === "profilePicture" ? "picture" : "frame";
  // What others are shown now: an unpicked half is its default.
  const shown = drawnFace(picks);
  const drawn = (id: string): ReactElement => (
    <div className="collection-tile__face" aria-hidden="true">
      <ProfileFace face={{ ...shown, [slot]: id }} size="header" />
    </div>
  );
  const pick = (id: string): void => {
    seen(id);
    if (busy || picks[slot] === id) return;
    setBusy(true);
    setError(null);
    attempt(() => putProfileFace(token, { [slot]: id }))
      .then(onPicked, (cause: unknown) => {
        setError(messageOf(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  };
  const groups = [
    { id: kind, title: cosmeticKindWords(kind), hint: kind === "profilePicture" ? t("The picture beside your name.") : t("The ring around your picture."), tiles: wardrobeTiles(kind, owns) },
    ...(kind === "profilePicture"
      ? [{ id: "portrait", title: t("Heroes"), hint: t("A hero you own can be your picture too."), tiles: wardrobeTiles("portrait", owns) }]
      : []),
  ];
  return (
    <>
      {error === null ? null : (
        <p className="notice" role="alert" data-testid={T.wardrobeError}>
          {t(error)}
        </p>
      )}
      {groups.map(({ id, title, hint, tiles: all }) => {
        const tiles = browse === undefined ? all : browseTiles(all, browse);
        return tiles.length === 0 ? null : (
          <section key={id} className="collection-tiles" data-testid={T.tiles(id)} aria-label={title} aria-busy={busy}>
            <h3 className="collection-tiles__title">{title}</h3>
            <p className="settings-hint">{hint}</p>
            <ul className="collection-tiles__list">
              {tiles.map((tile) => (
                <WardrobeTile
                  key={tile.cosmetic.id}
                  cosmetic={tile.cosmetic}
                  owned={tile.owned}
                  worn={shown[slot] === tile.cosmetic.id}
                  picture={drawn(tile.cosmetic.id)}
                  isNew={isNew(tile.cosmetic.id)}
                  onPress={() => {
                    pick(tile.cosmetic.id);
                  }}
                  onPreview={() => {
                    setPreviewing(tile);
                  }}
                />
              ))}
            </ul>
          </section>
        );
      })}
      {previewing === null ? null : (
        <CosmeticFullView
          cosmetic={previewing.cosmetic}
          owned={owns(previewing.cosmetic.id)}
          token={token}
          picture={drawn(previewing.cosmetic.id)}
          onClose={() => {
            setPreviewing(null);
          }}
        />
      )}
    </>
  );
}
