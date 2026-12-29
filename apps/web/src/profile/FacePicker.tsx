// The picture and frame picker the account screen's own picture opens (#10039, R10039001): the ones the account
// owns, each a button that picks it at once, then the locked ones under their rarity and how it is got. Ownership
// is `useOwnsAccountCosmetic`'s, a pick goes to `PUT /api/profile/face`, and the server decides (CLAUDE.md rule 7):
// its refusal is said here and changes nothing. No spend button (R1953001): the tokens are spent in the Collection.

import { useState, type ReactElement } from "react";

import { cosmeticsOf, useOwnsAccountCosmetic, type Cosmetic } from "../cards/cosmetics.ts";
import { Dialog } from "../game/Dialog.tsx";
import { t, useLocale } from "../i18n/i18n.ts";
import { Icon } from "../icons/Icon.tsx";
import { putProfileFace } from "../net/api.ts";
import { attempt, messageOf } from "../net/errors.ts";
import { paths } from "../net/navigate.ts";
import { followInApp } from "../routes/nav.tsx";
import { COSMETIC_RARITIES, type CosmeticRarity } from "../wire/generated/cosmetics.ts";
import type { FacePicks, ProfileFace as FaceIds } from "./face.ts";
import { ProfileFace } from "./ProfileFace.tsx";

import "./facePicker.css";
import { cosmeticName } from "../cards/cosmeticNames.ts";

export const facePickerTestid = {
  dialog: "face-picker",
  now: "face-picker-now",
  error: "face-picker-error",
  /** One picture or frame, by its registry id. */
  item: (id: string) => `face-picker-${id}`,
  /** How a rarity's locked ones are got, by slot. */
  how: (slot: Slot, rarity: string) => `face-picker-how-${slot}-${rarity}`,
  collection: "face-picker-collection",
} as const;

type Slot = "picture" | "frame";

/** What each slot offers, in the registry's order: a picture is one of its own kind, then a hero portrait (R641). */
const OFFERED: Readonly<Record<Slot, readonly Cosmetic[]>> = {
  picture: [...cosmeticsOf("profilePicture"), ...cosmeticsOf("portrait")],
  frame: cosmeticsOf("profileFrame"),
};

/** Where a locked one of `rarity` comes from (§14.2): no token buys a Mythic (R2728000), and the Chase Shard only a Legendary or a Mythic. */
function howToGet(rarity: CosmeticRarity): string {
  switch (rarity) {
    case "Mythic":
      return t("From cosmetic packs, duplicate cards or a full Chase Shard bar. No token buys one.");
    case "Legendary":
      return t("From cosmetic packs, duplicate cards, a Legendary cosmetic token or a full Chase Shard bar.");
    case "Epic":
    case "Rare":
    case "Common":
      return t("From cosmetic packs, duplicate cards, or an Epic or Legendary cosmetic token.");
  }
}

function Drawn({ slot, id, shown }: { slot: Slot; id: string; shown: FaceIds }): ReactElement {
  // A frame is shown round the picture it would go round, and a picture in the frame it would sit in.
  return <ProfileFace face={{ ...shown, [slot]: id }} size="tile" />;
}

function SlotSection({
  slot,
  heading,
  picked,
  shown,
  busy,
  onPick,
}: {
  slot: Slot;
  heading: string;
  picked: string | null;
  shown: FaceIds;
  busy: boolean;
  onPick: (slot: Slot, id: string) => void;
}): ReactElement {
  const owns = useOwnsAccountCosmetic();
  const owned = OFFERED[slot].filter((cosmetic) => owns(cosmetic.id));
  const locked = OFFERED[slot].filter((cosmetic) => !owns(cosmetic.id));
  return (
    <section className="face-picker__slot" aria-label={heading}>
      <h3 className="face-picker__title">{heading}</h3>
      <ul className="face-picker__items">
        {owned.map((cosmetic) => (
          <li key={cosmetic.id}>
            <button
              type="button"
              className="button-secondary button-toggle face-picker__item"
              data-testid={facePickerTestid.item(cosmetic.id)}
              data-owned="true"
              data-rarity={cosmetic.rarity}
              aria-pressed={picked === cosmetic.id}
              aria-disabled={busy ? true : undefined}
              onClick={() => {
                if (!busy && picked !== cosmetic.id) onPick(slot, cosmetic.id);
              }}
            >
              <Drawn slot={slot} id={cosmetic.id} shown={shown} />
              <span className="face-picker__name">{cosmeticName(cosmetic.id)}</span>
            </button>
          </li>
        ))}
      </ul>
      {COSMETIC_RARITIES.map((rarity) => {
        const items = locked.filter((cosmetic) => cosmetic.rarity === rarity);
        return items.length === 0 ? null : (
          <div key={rarity} className="face-picker__locked" data-rarity={rarity}>
            <h4 className="face-picker__rarity">
              {t("Locked")} · <span className="face-picker__rarity-name">{t(rarity)}</span>
            </h4>
            <p className="face-picker__how" data-testid={facePickerTestid.how(slot, rarity)}>
              {howToGet(rarity)}
            </p>
            <ul className="face-picker__items">
              {items.map((cosmetic) => (
                <li
                  key={cosmetic.id}
                  className="face-picker__item"
                  data-testid={facePickerTestid.item(cosmetic.id)}
                  data-owned="false"
                  data-rarity={rarity}
                >
                  <Drawn slot={slot} id={cosmetic.id} shown={shown} />
                  <span className="face-picker__name">
                    <Icon name="lock" size="sm" /> {cosmeticName(cosmetic.id)}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        );
      })}
    </section>
  );
}

export function FacePicker({
  token,
  picks,
  shown,
  onPicked,
  onClose,
}: {
  token: string;
  picks: FacePicks;
  /** What the header draws now, the unpicked half included. */
  shown: FaceIds;
  onPicked: (face: FacePicks) => void;
  onClose: () => void;
}): ReactElement {
  useLocale();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const pick = (slot: Slot, id: string): void => {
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

  return (
    <Dialog
      role="dialog"
      testid={facePickerTestid.dialog}
      className="face-picker"
      header={
        <span data-testid={facePickerTestid.now}>
          <ProfileFace face={shown} size="header" />
        </span>
      }
      title={t("Your picture and frame")}
      description={t("Other players see them beside your name.")}
      onClose={onClose}
      actions={[]}
      footer={
        <a
          className="button-secondary"
          href={paths.collectionSection("cosmetics")}
          data-testid={facePickerTestid.collection}
          onClick={followInApp(paths.collectionSection("cosmetics"))}
        >
          {t("Spend cosmetic tokens in the Collection")}
        </a>
      }
    >
      {error === null ? null : (
        <p className="notice" role="alert" data-testid={facePickerTestid.error}>
          {t(error)}
        </p>
      )}
      <SlotSection slot="picture" heading={t("Pictures")} picked={picks.picture} shown={shown} busy={busy} onPick={pick} />
      <SlotSection slot="frame" heading={t("Frames")} picked={picks.frame} shown={shown} busy={busy} onPick={pick} />
    </Dialog>
  );
}
