// #2267: the hand hints' row on one of the viewer's own hand cards. It draws the hints
// handHints.ts lists, in that order, and nothing at all when none applies. Each hint reads the
// card's face: in play that is `Card.tsx`'s own already-computed model, handed in as `face`
// (Hand.tsx hands the row's inputs to `Card`, which feeds its model in, so a hinted card
// crosses the face model once); a bare `<HandHints>` with no face computes its own the way
// `Card.tsx` does (`liveFace`: the view plus the public catalog only, CLAUDE.md rule 7), so a
// hint sees the keywords the card shows.

import type { ReactElement } from "react";

import type { CardView } from "@jackioh/shared";

import { Icon, type FaceModel } from "../cards/index.ts";
import { formatNumber } from "../i18n/i18n.ts";
import { BadgeBubble } from "./badgeBubble.tsx";
import { useCardInfo, useCopiedDef } from "./catalog.ts";
import { useLiveFace } from "./faces.ts";
import { HAND_HINTS, hintsFor, type HandHint, type HintView } from "./handHints.ts";
import "./handHints.css";

export function handHintsTestid(instanceId: string): string {
  return `hand-hints-${instanceId}`;
}

export default function HandHints({
  card,
  view,
  hints = HAND_HINTS,
  face,
}: {
  card: CardView;
  view: HintView;
  hints?: readonly HandHint[] | undefined;
  /** #8624: `Card.tsx`'s own already-computed model for the card; absent, the row crosses on its own. */
  face?: FaceModel | undefined;
}): ReactElement | null {
  if (face !== undefined) return <HintPips card={card} view={view} hints={hints} face={face} />;
  return <LiveHandHints card={card} view={view} hints={hints} />;
}

/**
 * #8624: a bare row with no face from `Card` crosses on its own, exactly the way `Card.tsx`
 * does: the definition from the public catalog (or the match-made defs, or nothing before the
 * catalog loads), with whatever the view says about the card. A language change redraws the
 * labels, as CardFace's does (the hook subscribes to it).
 */
function LiveHandHints({ card, view, hints }: { card: CardView; view: HintView; hints: readonly HandHint[] }): ReactElement | null {
  const info = useCardInfo(card.defId, card.radiant);
  const copied = useCopiedDef(card);
  const face = useLiveFace(info, card, copied === undefined ? {} : { copied });
  return <HintPips card={card} view={view} hints={hints} face={face} />;
}

function HintPips({
  card,
  view,
  hints,
  face,
}: {
  card: CardView;
  view: HintView;
  hints: readonly HandHint[];
  face: FaceModel;
}): ReactElement | null {
  const shown = hintsFor(card, view, face, hints);
  if (shown.length === 0) return null;
  return (
    <span className="hand-hints" data-testid={handHintsTestid(card.instanceId)}>
      {shown.map(({ hint, shown: pip }) => (
        <BadgeBubble
          note={pip.label}
          key={hint.id}
          className="hand-hint"
          data-hint={hint.id}
          data-dimmed={pip.dimmed === true ? "true" : undefined}
          role="img"
          aria-label={pip.label}
          title={pip.label}
        >
          <Icon name={hint.icon} />
          {pip.n === undefined ? null : (
            <span className="hand-hint-n" aria-hidden="true">
              {formatNumber(pip.n)}
            </span>
          )}
        </BadgeBubble>
      ))}
    </span>
  );
}
