// Detail shows both faces, meta (lines of code last, E36), a shorthand card's long description (R5693000),
// glossary and caller actions (B29); it is
// the sole inspect slot, closed by its ✕ (R3221000), scrim or Escape (B25). Card-text refs are controls and Radiant
// differences are gold (R279, R277). Flavour then History follow the glossary (R660, R388).

import { useLayoutEffect, useRef } from "react";
import type { ReactElement, ReactNode } from "react";
import { createPortal } from "react-dom";
import type { CardDef, CardType } from "@jackioh/shared";
import { CardFace, faceText } from "../CardFace.tsx";
import { classOf } from "../cardClass.ts";
import { ClassMark } from "../ClassMark.tsx";
import { readerName, readerTerms } from "../chinese.ts";
import { textTier } from "../fit.ts";
import { isGlitch } from "../glitch.ts";
import { showsFullArt, useFullArt, useOwnCopy } from "../fullArt.ts";
import { faceModel, flaggedLang, type FaceModel } from "../model.ts";
import { complexityWords } from "./complexityWords.ts";
import { ComplexityRating } from "./ComplexityRating.tsx";
import { locWords } from "./locWords.ts";
import type { Complexity } from "../../wire/generated/Complexity.ts";
import { RulesText } from "../RulesText.tsx";
import { RefsInteractive } from "../refContext.tsx";
import { FullScreenButton } from "../FullScreenArt.tsx";
import { useFullScreenTrigger } from "../fullscreen.ts";
import { watermarkOf } from "../setMark.ts";
import { useCardSettings } from "../settings.ts";
import { CardHistory } from "../../patches/CardHistory.tsx";
import { Flavour } from "./Flavour.tsx";
import { Glossary, mergeGlossary } from "./Glossary.tsx";
import { CardStatsBlock } from "../../stats/CardStatsBlock.tsx";
import { VoicePreview } from "./VoicePreview.tsx";
import { t, useLocale } from "../../i18n/i18n.ts";
import { DialogClose } from "../../game/Dialog.tsx";
import { closeInspect, registerDetail, useModalOverlay } from "./store.ts";
import {
  INSPECT_CLASS,
  INSPECT_CLOSE,
  INSPECT_DETAIL,
  INSPECT_FACE_BASE,
  INSPECT_FACE_RADIANT,
  INSPECT_LONG,
  INSPECT_SCRIM,
} from "./testids.ts";
import "./inspect.css";

export type CardDetailProps = {
  def: CardDef;
  onClose: () => void;
  actions?: ReactNode;
  meta?: ReactNode;
  /** R388: the History section starts open (the Patch notes page). */
  historyOpen?: boolean;
  /** SPEC §9.11, R654: render the compact card statistics block (deckbuilder and almanac). */
  showStats?: boolean;
  /** R711000: a match flagged the card Chinese (R1301): Chinese faces, and a Chinese reader's easter egg line. */
  easter?: boolean;
};

/** A Radiant face with a type of its own (B2.7, Classic+ #22) says so: "Trap (Radiant: Field Trap)". */
export function detailMetaLine(def: CardDef, complexity?: Complexity | null): string {
  const terms = readerTerms();
  const typeWord = (type: CardType): string => terms?.types[type] ?? type;
  const radiantType = def.radiant.type;
  const type =
    radiantType !== undefined && radiantType !== def.type
      ? t("{type} (Radiant: {radiant})", { type: typeWord(def.type), radiant: typeWord(radiantType) })
      : typeWord(def.type);
  const parts = [`#${def.index}`, t(def.set), terms?.rarities[def.rarity] ?? def.rarity, type];
  if (def.tags.length > 0) parts.push(def.tags.map((tag) => terms?.tags[tag] ?? tag).join(t(", ")));
  // R5558000: the level beside the lines of code, live from the face model; an uncounted card shows neither.
  if (def.loc !== undefined) {
    parts.push(locWords(def.loc));
    if (complexity !== undefined && complexity !== null) parts.push(complexityWords(complexity));
  }
  return parts.join(" · ");
}

/** Tiers whose face shrinks enough to want the reading-size copy, as does a face cut short (#1017). */
const LONG_TEXT_TIERS: ReadonlySet<string> = new Set(["xl", "xxl"]);

/**
 * The rules at reading size: the base text, then the Radiant face's whole text with what the base
 * lacks marked (R277); a Radiant text equal to the base one is not printed twice. R2718000: of a
 * full-art card, which prints no rules box on its faces, it wears the set's watermark behind its words.
 */
function DetailRules({ base, radiant }: { base: FaceModel; radiant: FaceModel }): ReactElement | null {
  // R1313000: whether the faces beside it print full art, as they do.
  const fullArtOn = useFullArt(base.defId);
  const { setWatermarks } = useCardSettings();
  const radiantLine = radiant.text.full === base.text.full ? null : radiant.text;
  if (base.text.full === "" && radiantLine === null) return null;
  const long =
    LONG_TEXT_TIERS.has(textTier(base.text.full)) ||
    LONG_TEXT_TIERS.has(textTier(radiant.text.full)) ||
    faceText(base, undefined, fullArtOn).less ||
    faceText(radiant, undefined, fullArtOn).less;
  const watermark = setWatermarks && showsFullArt(base, fullArtOn) && !isGlitch(base.defId) ? watermarkOf(base.set) : null;
  return (
    <div className="inspect-rules" data-long={long ? "true" : "false"} data-watermark={watermark?.kind}>
      {watermark !== null && <img className="inspect-watermark" src={watermark.srcOnDark} alt="" aria-hidden="true" draggable={false} />}
      {base.text.full === "" ? null : (
        <p className="inspect-rules-line">
          <span className="inspect-rules-label">{t("Base")}</span>
          <span className="inspect-rules-text" lang={flaggedLang(base.chinese)}>
            <RulesText rich={base.text} />
          </span>
        </p>
      )}
      {radiantLine === null ? null : (
        <p className="inspect-rules-line inspect-rules-line--radiant">
          <span className="inspect-rules-label">{t("Radiant")}</span>
          <span className="inspect-rules-text" lang={flaggedLang(base.chinese)}>
            <RulesText rich={radiantLine} />
          </span>
        </p>
      )}
    </div>
  );
}

/** R5693000: a card's long description, its rules in whole sentences, under its faces on every screen; its
 * Radiant face's on a line of its own only where it differs. A card without one renders nothing. */
function DetailLong({ base, radiant }: { base: FaceModel; radiant: FaceModel }): ReactElement | null {
  const baseLine = base.long;
  const radiantLine = radiant.long !== undefined && radiant.long.full !== baseLine?.full ? radiant.long : undefined;
  if (baseLine === undefined && radiantLine === undefined) return null;
  return (
    <section className="inspect-long" data-testid={INSPECT_LONG} aria-labelledby={`${INSPECT_LONG}-title`}>
      <h3 className="inspect-long-title" id={`${INSPECT_LONG}-title`}>
        {t("The rules in full")}
      </h3>
      {baseLine === undefined ? null : (
        <p className="inspect-long-line">
          <span className="inspect-rules-label">{t("Base")}</span>
          <span className="inspect-long-text" lang={flaggedLang(base.chinese)}>
            <RulesText rich={baseLine} />
          </span>
        </p>
      )}
      {radiantLine === undefined ? null : (
        <p className="inspect-long-line inspect-long-line--radiant">
          <span className="inspect-rules-label">{t("Radiant")}</span>
          <span className="inspect-long-text" lang={flaggedLang(base.chinese)}>
            <RulesText rich={radiantLine} />
          </span>
        </p>
      )}
    </section>
  );
}

export function CardDetail({
  def,
  onClose,
  actions,
  meta,
  historyOpen = false,
  showStats = false,
  easter = false,
}: CardDetailProps): ReactElement {
  useLocale();
  const closeButton = useRef<HTMLButtonElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const modal = useModalOverlay(onClose, closeButton);
  const onCloseRef = useRef(onClose);
  // R1655000: the viewer's own card's detail view wears its cosmetics, as it prints its full art.
  const own = useOwnCopy();

  useLayoutEffect(() => {
    onCloseRef.current = onClose;
  });

  // R9231000: another card opens at its top. Only then: late statistics must not move a reader.
  useLayoutEffect(() => {
    if (body.current !== null) body.current.scrollTop = 0;
  }, [def.id]);

  // Take the inspect slot: close what is open, then let closeInspect() reach this dialog.
  useLayoutEffect(() => {
    closeInspect();
    return registerDetail(`inspect-detail:${def.id}`, () => onCloseRef.current());
  }, [def.id]);

  const base = faceModel({ defId: def.id, def, radiant: false, chinese: easter });
  // R5558000: the level beside the lines of code carries the LocLine tooltip; an uncounted card shows neither.
  const showComplexity = def.loc !== undefined && base.complexity !== undefined && base.complexity !== null;
  const radiant = faceModel({ defId: def.id, def, radiant: true, chinese: easter });
  const cardClass = classOf(def.id);
  const glossary = mergeGlossary(base.glossary, radiant.glossary);

  const fsBase = useFullScreenTrigger(base, { worn: own });
  const fsRadiant = useFullScreenTrigger(radiant, { worn: own });

  return createPortal(
    <div className="inspect-layer inspect-layer--detail" {...modal.layerProps}>
      <div className="inspect-scrim" data-testid={INSPECT_SCRIM} aria-hidden="true" {...modal.dismissProps} />
      <div
        className="inspect-detail"
        data-testid={INSPECT_DETAIL}
        data-card={def.id}
        role="dialog"
        aria-modal="true"
        aria-label={readerName(def)}
      >
        {/* The faces and everything about them scroll; the actions row is pinned under them, so
            Add is on screen as the dialog opens, whatever the card's length. */}
        <div ref={body} className="inspect-detail-body">
          <RefsInteractive>
            <div className="inspect-detail-faces">
              <figure className="inspect-detail-face">
                <div className="inspect-face inspect-face--detail" data-testid={INSPECT_FACE_BASE} {...fsBase.handlers}>
                  <CardFace face={base} layout="full" worn={own} />
                </div>
                <figcaption className="inspect-detail-caption">{t("Base")}</figcaption>
              </figure>
              <figure className="inspect-detail-face inspect-detail-face--radiant">
                <div className="inspect-face inspect-face--detail" data-testid={INSPECT_FACE_RADIANT} {...fsRadiant.handlers}>
                  <CardFace face={radiant} layout="full" worn={own} />
                </div>
                <figcaption className="inspect-detail-caption">{t("Radiant")}</figcaption>
              </figure>
            </div>
            {/* Everything but the faces, as one column: under the faces on a tall screen, beside
                them on a wide, short one such as a 1280x720 desktop (inspect.css). */}
            <div className="inspect-detail-info">
              <p className="inspect-meta" data-loc={def.loc}>
                {showComplexity ? (
                  <>
                    {detailMetaLine(def, null)}
                    {" · "}
                    <ComplexityRating complexity={base.complexity as Complexity} />
                  </>
                ) : (
                  detailMetaLine(def, base.complexity)
                )}
              </p>
              {/* R10929000: nothing for a card with no class: a token, a mode's own card. */}
              {cardClass === null ? null : (
                <p className="inspect-meta" data-testid={INSPECT_CLASS}>
                  <ClassMark cardClass={cardClass} />
                </p>
              )}
              <FullScreenButton card={base} worn={own} />
              <DetailRules base={base} radiant={radiant} />
              <DetailLong base={base} radiant={radiant} />
              <Glossary entries={glossary} chinese={easter} />
              <Flavour defId={def.id} easter={easter} />
              {showStats ? <CardStatsBlock key={`stats-${def.id}`} cardId={def.id} /> : null}
              {meta === undefined || meta === null ? null : <div className="inspect-detail-meta">{meta}</div>}
              <CardHistory key={def.id} cardId={def.id} initiallyOpen={historyOpen} />
            </div>
          </RefsInteractive>
        </div>
        <div className="inspect-actions">
          {actions}
          <VoicePreview defId={def.id} />
        </div>
        {/* R3221000: the one ✕ every dialog closes by, at the top right. */}
        <DialogClose buttonRef={closeButton} testid={INSPECT_CLOSE} {...modal.dismissProps} />
      </div>
    </div>,
    document.body,
  );
}
