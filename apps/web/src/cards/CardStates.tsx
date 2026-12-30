// State badges: Brittle (R385), Temporary's count in a hand (#2437), tuned (R386), enchantments (B5 E39), and Animated (R383). A Created card's badge is never drawn on a face (R2647000).
// The board minion draws Brittle and Animated itself (keywordVisuals.ts, R438); `PileDepth` shows E21.
// Shape plus accessible words, not color, lets faces fit inside buttons (B12).

import { useMemo, useState, type CSSProperties, type ReactElement } from "react";

import type { BackrowView, CardType } from "@jackioh/shared";

import { useCardInfo } from "../game/catalog.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { listSeparator } from "./chinese.ts";
import { STATE_BADGES_SMALL_MAX } from "./constants.ts";
import { Icon } from "./icons.tsx";
import { MARK_PALETTES, TEMPORARY_LAST_COLOR } from "./marks.ts";
import { faceModel } from "./model.ts";
import type { FaceModel, StateBadge, StateBadgeKind } from "./model.ts";
import PileWheel from "./wheel/PileWheel.tsx";
import { STACK_TITLE, STACK_UNKNOWN_NAME } from "./wheel/StackSheet.tsx";

import "./cardstate.css";

export type CardStatesProps = { face: FaceModel; omit?: readonly StateBadgeKind[] };

const NONE: readonly StateBadgeKind[] = [];

/** E21: what a pile's depth badge says, a backrow pile's as a unit pile's (game/Card.tsx). */
export const PILE_WORDS = "Cards buried under this pile";

/** R2647000, R9534001: the states no face draws, rarely relevant in combat; the inspect state notes still list them (StateNotes.tsx). */
const NOT_ON_FACES: readonly StateBadgeKind[] = ["created", "past"];

/** #2437: the Temporary badge's disc, the fuchsia of a last count's aura (marks.ts), for cardstate.css. */
const TEMPORARY_DISC = {
  "--cf-temporary-rim": MARK_PALETTES[TEMPORARY_LAST_COLOR].rim,
  "--cf-temporary-glow": MARK_PALETTES[TEMPORARY_LAST_COLOR].glow,
} as CSSProperties;

function Badge({ badge }: { badge: StateBadge }): ReactElement {
  return (
    <span
      className="cf-state"
      data-state={badge.kind}
      style={badge.kind === "temporary" ? TEMPORARY_DISC : undefined}
      role="img"
      aria-label={badge.words}
      title={badge.words}
      {...badge.data}
    >
      {badge.icon === null ? null : <Icon name={badge.icon} />}
      {badge.text === null ? null : (
        <span className="cf-state-text" aria-hidden="true">
          {badge.text}
        </span>
      )}
    </span>
  );
}

export function CardStates({ face, omit = NONE }: CardStatesProps): ReactElement | null {
  useLocale();
  const badges = face.badges.filter((badge) => !omit.includes(badge.kind) && !NOT_ON_FACES.includes(badge.kind));
  if (badges.length === 0) return null;
  const folded = badges.slice(STATE_BADGES_SMALL_MAX);
  return (
    <span className="cf-states" data-count={badges.length}>
      {badges.map((badge) => (
        <Badge key={`${badge.kind}:${badge.words}`} badge={badge} />
      ))}
      {folded.length > 0 && (
        <span className="cf-states-more" title={folded.map((badge) => badge.words).join(listSeparator())} aria-hidden="true">
          +{formatNumber(folded.length)}
        </span>
      )}
    </span>
  );
}

/**
 * What a backrow pile's wheel builds its top face from (#8073): the pile's identity, so the
 * WebAssembly `faceModel` crossing happens once when the wheel opens, never on every board redraw
 * while it stays closed.
 */
export type PileTopSource = {
  defId: string;
  radiant: boolean;
  /** R1301: a Chinese pile top is drawn in Chinese on the wheel too. */
  chinese: boolean;
  /** B2.7: a face-up backrow card is drawn as the type its view names. */
  type: CardType;
};

/** B5 E21: a backrow pile's buried depth, never naming a face-down top card; a press opens the pile wheel. */
export function PileDepth({
  buried,
  beneath,
  top,
  pile,
  className = "buried-badge backrow-pile",
}: {
  buried: number;
  /** R10178000: what the view lists of those cards, top first; absent on a view that only counts them. */
  beneath?: readonly BackrowView[];
  top?: FaceModel | null;
  pile?: PileTopSource;
  className?: string;
}): ReactElement | null {
  // The reader's language: a switch while the wheel is open rebuilds the face, as the per-render
  // build it replaces did (R711000).
  const locale = useLocale();
  const [open, setOpen] = useState(false);
  // Cheap on every render (a context read plus a catalog lookup, no WebAssembly crossing); only the
  // `faceModel` build below waits for the wheel to open.
  const pileDefId = pile?.defId;
  const pileRadiant = pile?.radiant ?? false;
  const pileChinese = pile?.chinese ?? false;
  const pileType = pile?.type;
  const info = useCardInfo(pileDefId ?? "", pileRadiant);
  const built = useMemo(() => {
    if (!open || pileDefId === undefined || pileType === undefined) return null;
    return {
      ...faceModel({ defId: pileDefId, def: info.def, name: info.name, radiant: pileRadiant, chinese: pileChinese }, locale),
      type: pileType,
    };
  }, [open, pileDefId, pileRadiant, pileChinese, pileType, info.def, info.name, locale]);
  if (buried <= 0) {
    // The pile came down to one card while its wheel was open: a pile stacked here later starts closed.
    if (open) setOpen(false);
    return null;
  }
  // An explicit face still wins: a unit pile passes its card's already-built live face (#3478).
  const face = top !== undefined ? top : built;
  return (
    <>
      <button
        type="button"
        className={className}
        data-buried={buried}
        title={t(PILE_WORDS)}
        aria-label={t("{words}: show pile", { words: t(PILE_WORDS) })}
        onClick={(event) => {
          event.stopPropagation();
          setOpen(true);
        }}
      >
        {formatNumber(buried)}
      </button>
      {open ? (
        <PileWheel title={t(STACK_TITLE)} top={face} topName={face?.name ?? t(STACK_UNKNOWN_NAME)} buried={buried} beneath={beneath} onClose={() => setOpen(false)} />
      ) : null}
    </>
  );
}
