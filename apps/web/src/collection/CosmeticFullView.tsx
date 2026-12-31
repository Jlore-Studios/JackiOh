// An account cosmetic looked at whole (R2730000): the preview every tab of the wardrobe opens (R10043002), with how a locked
// one is got, the way to the Shop and the held token that covers it (R1953001). Looking at a new one clears its mark.

import { useEffect, useState, type ReactElement } from "react";

import { cosmeticName } from "../cards/cosmeticNames.ts";
import type { Cosmetic } from "../cards/cosmetics.ts";
import GrantReveal, { type GrantItem } from "../economy/GrantReveal.tsx";
import ItemPreview from "./ItemPreview.tsx";
import TokenOffer, { offerTier, useHeldTokens } from "./TokenOffer.tsx";
import { HowToGet } from "./WardrobeTile.tsx";
import { useNewMark } from "./wardrobeWear.ts";

export function CosmeticFullView({
  cosmetic,
  owned,
  token,
  picture,
  controls = null,
  onClose,
}: {
  cosmetic: Cosmetic;
  owned: boolean;
  token: string | null;
  picture: ReactElement;
  controls?: ReactElement | null;
  onClose: () => void;
}): ReactElement {
  const [held, setHeld] = useHeldTokens(owned ? null : token);
  // R3349000: a bought one reveals its look before the preview closes.
  const [grant, setGrant] = useState<GrantItem | null>(null);
  const { seen } = useNewMark();
  const { id } = cosmetic;
  useEffect(() => {
    if (owned) seen(id);
  }, [owned, seen, id]);
  const tier = owned ? null : offerTier(cosmetic, held);
  return (
    <>
      <ItemPreview
        id={id}
        name={cosmeticName(id)}
        rarity={cosmetic.rarity}
        owned={owned}
        picture={picture}
        controls={controls}
        offer={
          owned ? null : (
            <>
              <HowToGet cosmetic={cosmetic} />
              {token === null || held === null || tier === null ? null : (
                <TokenOffer
                  key={id}
                  token={token}
                  spend={{ kind: "cosmetic", tier, cosmeticId: id }}
                  held={held}
                  name={cosmeticName(id)}
                  onRedeemed={setHeld}
                  onReveal={setGrant}
                />
              )}
            </>
          )
        }
        onClose={onClose}
      />
      {grant === null ? null : (
        <GrantReveal
          items={[grant]}
          onDone={() => {
            setGrant(null);
            onClose();
          }}
        />
      )}
    </>
  );
}
