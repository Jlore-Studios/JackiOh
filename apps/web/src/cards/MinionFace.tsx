// The board minion (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface B "MinionFace DOM"): art up to the frame, cost, name plate,
// attack, health, keyword chips, Divine Shield bubble, Taunt frame. The board's tests and e2e read
// `.stats`, `.stat-attack[data-attack]`, `.stat-health[data-health][data-max-health]` (text "health/max",
// BUILD M5-T1), `.stat-armor[data-armor]`, `.keywords .keyword[data-keyword][data-n][title]`, `.shield-icon`.
// The numbers are the view's (UnitView); the tones only compare them with the printed face.
// Keywords: each keeps a `[data-keyword]` badge, but only those not already drawn as a state get a chip,
// nor (R2577000) those with `onField: false` (keywordVisuals.ts), which leave the "+n" too; at most
// KEYWORD_CHIPS_MAX show (cards.css), the hover preview and inspect sheet list all. R438: a keyword that
// acts on the field also gets a shape treatment `data-keyword-fx="<kind>"` (keywordVisuals.ts, KeywordFx.tsx).
// Vanilla (§6.3, R115, R243): a unit a Vanilla took the text of wears a `.cf-vanilla` stamp; its chips are
// the view's. §10.8: Brittle's count and the Animated cog are keyword treatments; the rest ride
// CardStates.tsx's rail over the name plate: tuned mark (R386), enchantments (E39).
// "zzz" (R849000): `.cf-sick[data-sick]` where the view marks the unit `sick` (summoning sick with neither
// Rush nor Charge, `combat::is_asleep`), both seats. Never read `canAct` for it: false for every unit of the
// non-active player, and a summoning-sick unit may still switch (§4.1). A spent unit of the player acting
// wears only game/spent.ts's cue (#258). Whether a unit can attack is `legalActions`' (CLAUDE.md rule 7).
// ME-CN, R1301: a Chinese unit's name plate and keyword titles are chinese.ts's; chips keep their marks.
// R1839000/R1839002: a Dormant card wears `data-dormant` and DormantSeal.tsx's seal, broken on `awakened`
// until the board catches up (game/awakening.ts's `data-awakening`). R2647000: a token unit wears no
// mark and no Created badge (CardStates.tsx); its hover preview says "Token Unit" (R1177001).
// R1295000: the viewer's own unit in a game (`worn`) wears the device's card cosmetics (CardFace.tsx, cosmetics.ts).
// R9235000: it draws every worn look, not full art alone: the look's picture, `data-version`, `data-set-look` and its
// set's accent (`data-set-accent`); `defaultLooks` draws the Default look with no foil, finish or border.
// R3046000: a full-art unit (fullArt.ts `boardLookOf`: the card, its owner's pick and the setting say so, as they do for
// a full face) lays its art across the face, `data-full-art`, still, with the name plate a band below the art, the
// attack and health gems on the art's lower corners and the cost gem, chips, marks and states over it (cards.css).
// #3341: a unit that is not full art draws its art up to the frame as well (the panel's top and sides, down to half a gem
// above its foot), the name plate and the gems laid over its edges, and a rarity ring at its rim, not an oval in a box.
// R3013002: and its card's proficiency stamp, as CardFace does, at the minion's right edge over the name plate.
// R3340000: its art moves while it holds a motion slot, when its card wears an animated or signed level and when it is a Mythic,
// ranked by the pointer, focus and the attack in flight (`useArtMotion`, motionSlots.ts), and answers the pointer, a press and
// `attackDeclared` (artLive.ts, `data-art-hover`, `data-art-attacking`); its art wears a
// glow in its card's colours when buffed and frost when frozen (`wear`, art/ArtWear.tsx), from the view's numbers and keywords alone.
// R3335000: a launched Starship's art wears its seat's Starship look, as CardFace's does.
// R3334000: a Dormant Starship with pieces idles in its shipyard over its picture (ShipyardIdle.tsx).
// R3350000: while it moves, a Mythic's normal picture with a diorama (art/dioramas/) draws every slice of it, each on its
// loop, stacked in its window (CardArt's `diorama` "all") in place of its live layers: the window answers a hover and a
// press as one image does (R3340000), and on an attack its slices over the farthest swing as a subject does (artLive.css).

import { memo, useRef, type ReactElement } from "react";

import { hasKeyword, keywordKey, type Keyword, type UnitView } from "@jackioh/shared";

import { CardArt } from "./art/index.ts";
import { shownDioramaOf } from "./art/dioramas/index.ts";
import { shipArtOf } from "./art/stinkySubject.ts";
import { CardStates } from "./CardStates.tsx";
import { costDigits, hasCrest } from "./CardFace.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { useArtLive } from "./artLive.ts";
import { cosmeticAttributes, useArtMotion, useCosmeticAppearance, useStarshipLook } from "./cosmetics.ts";
import { slotRarityOf } from "./motionSlots.ts";
import { useFitText } from "./fit.ts";
import { artMotionOf, boardLookOf, boardNameOf, useCardLook, wornBoardLook } from "./fullArt.ts";
import { isGlitch } from "./glitch.ts";
import { lookIdOf } from "./lookOf.ts";
import { setAccentOf } from "./setMark.ts";
import { showcaseFamilyOf } from "./art/pictures.ts";
import { KEYWORD_MARK } from "./keywordMarks.ts";
import { Icon } from "./icons.tsx";
import FoldedKeywords from "../game/FoldedKeywords.tsx";
import { useWoozyBlur } from "../game/woozy.tsx";
import { CardName } from "./CardName.tsx";
import { DormantSeal, dormantAttr } from "./DormantSeal.tsx";
import { StarshipHull } from "./StarshipHull.tsx";
import { BoardMarks, DeathMark, boardMarksOf } from "./BoardMarks.tsx";
import { KeywordFx } from "./KeywordFx.tsx";
import { KEYWORD_VISUALS, keywordFxAttributes, keywordFxPlan, planWantsMotion, type KeywordFxPlan } from "./keywordVisuals.ts";
import { foilFor, frameRarity } from "./frame.ts";
import { flaggedLang, type FaceModel, type StateBadgeKind } from "./model.ts";
import { ProficiencyStamp } from "./ProficiencyStamp.tsx";
import { useCardSettings } from "./settings.ts";
import { ShipyardIdle } from "./ShipyardIdle.tsx";
import { VERSION_SET_SHOWCASE_ID, artPictureOf } from "./versions.ts";
import { useCardStamp } from "./stamps.ts";

import "./cards.css";
import "./setmark.css";
import "./keywords.css";
import "./cosmetics.css";

export type MinionFaceProps = {
  face: FaceModel;
  unit: UnitView;
  className?: string;
  /** R1295000: the viewer's own unit in a game wears the device's cosmetics (cosmetics.ts). */
  worn?: boolean;
  /** R9235000: "Default looks on the board" is on: draw the card's Default look with no foil, finish or border. */
  defaultLooks?: boolean;
  /**
   * #2932: the keyword marks and Durability are drawn elsewhere (`game/FieldBadges.tsx`, hanging off a phone's field
   * card, or `battlegrounds/TableBadges.tsx`), so the face keeps its whole width for the name, art, cost, attack and health.
   */
  keywordsOffFace?: boolean;
  /** The "+n" fold opens a bubble on a press (#6896). Only the board's card (game/Card.tsx) sets it: the bubble's style is board.css's, and a preview's face sits under aria-hidden. */
  foldOpens?: boolean;
  /** R3340000: this unit's `attackDeclared` is playing (Card.tsx): its art swings toward its target and it ranks first for a motion slot. */
  attacking?: boolean;
  /**
   * #7458: a unit in play loads its delivered file with the board (CardArt `eagerArt`) instead of as the
   * window scrolls near. Off by default, so every other face keeps today's `loading="lazy"`.
   */
  eagerArt?: boolean;
  /** #7458: the delivered file's fetch priority (CardArt `fetchPriority`); absent by default. */
  fetchPriority?: "high" | "low" | "auto";
};

/** The states the minion's keyword treatments already draw (Brittle's cracks, the Animated cog). */
const DRAWN_BY_TREATMENTS: readonly StateBadgeKind[] = ["brittle", "animated"];

/** How many keyword chips a minion shows before the last becomes a "+n" count. */
export const KEYWORD_CHIPS_MAX = 3;

/** R849000: the zzz's words. */
export const SICK_WORDS = "Summoning sick: it can't attack this turn";

/** Keywords drawn as a state, not a chip: Taunt's frame, Divine Shield's bubble, the Armor plate, and (R8394000) Durability's icon. */
export function drawnAsState(keyword: Keyword, armor: number): boolean {
  if (keyword.kind === "Taunt" || keyword.kind === "Divine Shield" || keyword.kind === "Durability") return true;
  return keyword.kind === "Armor" && armor > 0;
}

/** The keywords that get a visible chip, and the ones folded into the "+n" count; a keyword that does nothing on the field (R2577000) is neither. */
export function keywordChips(keywords: readonly Keyword[], armor: number): { shown: Keyword[]; folded: Keyword[] } {
  // R3546004: a kind with no visual draws nothing, not a throw: every `KeywordKind` has one since R3572000, the guard stays.
  const chips = keywords.filter((keyword) => KEYWORD_VISUALS[keyword.kind]?.onField === true && !drawnAsState(keyword, armor));
  const room = chips.length <= KEYWORD_CHIPS_MAX ? chips.length : KEYWORD_CHIPS_MAX - 1;
  return { shown: chips.slice(0, room), folded: chips.slice(room) };
}

/** The keyword marks of a unit (`.keywords > .keyword-icon`, with their "+n" fold); #2932: a phone draws them off the face (`game/FieldBadges.tsx`). */
export function KeywordIcons({
  keywords,
  words,
  join,
  armor,
  foldOpens = false,
  most,
  namedOnly = false,
}: {
  keywords: readonly Keyword[];
  /** Each keyword in the face's words, in `keywords`' order (`FaceModel.keywordWords`; R1301: a Chinese unit's are the table's). */
  words: readonly string[];
  /** What joins a list of them (`FaceModel.keywordJoin`). */
  join: string;
  armor: number;
  /** The "+n" is a button opening the folded list (game/FoldedKeywords.tsx); off, a plain mark with its hover text. */
  foldOpens?: boolean;
  /** The most it names where there is less room than on a face (#10444); the "+n" counts the rest. */
  most?: number;
  /** Draw no mark past that: the duel's off-face stack, whose measure and tests read every mark it holds. */
  namedOnly?: boolean;
}): ReactElement | null {
  // R3548001: the keyword the stamp blurs draws blurred.
  const blur = useWoozyBlur();
  if (keywords.length === 0) return null;
  const chips = keywordChips(keywords, armor);
  const shown = chips.shown.slice(0, most);
  const folded = [...chips.shown.slice(shown.length), ...chips.folded];
  const wordsOf = (keyword: Keyword): string => words[keywords.indexOf(keyword)] ?? keywordKey(keyword);
  return (
    <span className="keywords">
      {(namedOnly ? shown : keywords).map((keyword, index) => (
        <span
          key={`${keywordKey(keyword)}-${index}`}
          className="keyword keyword-icon"
          role="img"
          aria-label={wordsOf(keyword)}
          data-keyword={keyword.kind}
          data-n={"n" in keyword ? keyword.n : undefined}
          data-chip={shown.includes(keyword) ? undefined : "hidden"}
          data-woozy-blur={blur?.kind === "keyword" && blur.keyword === keyword.kind ? "true" : undefined}
          title={wordsOf(keyword)}
        >
          {KEYWORD_MARK[keyword.kind]}
          {"n" in keyword && keyword.n !== undefined ? ` ${formatNumber(keyword.n)}` : ""}
        </span>
      ))}
      {folded.length > 0 &&
        (foldOpens ? (
          <FoldedKeywords words={folded.map(wordsOf)} join={join} />
        ) : (
          <span className="cf-kw-more" role="img" aria-label={folded.map(wordsOf).join(join)} title={folded.map(wordsOf).join(join)}>
            +{formatNumber(folded.length)}
          </span>
        ))}
    </span>
  );
}

/** The attributes of `kind`'s treatment, when the plan draws one. */
function fxAttributesOf(plan: readonly KeywordFxPlan[], kind: Keyword["kind"]): Record<string, string> {
  const entry = plan.find((candidate) => candidate.kind === kind);
  return entry === undefined ? {} : keywordFxAttributes(entry);
}

function MinionFace({ face, unit, className, worn = false, defaultLooks = false, keywordsOffFace = false, foldOpens = false, attacking = false, eagerArt = false, fetchPriority }: MinionFaceProps): ReactElement {
  const locale = useLocale();
  const settings = useCardSettings();
  const stamp = useCardStamp(face, worn);
  // R3335000: a launched Starship wears the viewer's own Starship picks, or its seat's below a `TheirCopy`.
  const starshipLook = useStarshipLook(worn, defaultLooks);
  const rawPlan = keywordFxPlan(unit);
  // R3046000, R3339000: the look a full-art unit wears, still (null: the art up to the frame).
  const cardLook = useCardLook(face.defId, worn, defaultLooks);
  const look = boardLookOf(face, cardLook);
  // R9235000: the version it draws, full art or not.
  const { version } = wornBoardLook(face, cardLook);
  const showcase = version === VERSION_SET_SHOWCASE_ID ? showcaseFamilyOf(face.set) : null;
  const { artFirst, staticName } = boardNameOf(face, cardLook, settings.boardNames);
  const dormant = dormantAttr(face.dormant);
  const nameRef = useRef<HTMLSpanElement>(null);
  // The hover plate is fitted as the static plate is: the name it shows is whole, or ends in an ellipsis at the floor.
  useFitText(nameRef, staticName ? face.name : `hover ${face.name}`, { lang: flaggedLang(face.chinese) ?? locale });

  const attackTone = face.stats?.attackTone ?? "base";
  const healthTone = face.stats?.healthTone ?? "base";

  // R3340000: its art moves for an animated or signed level and for a Mythic, in a slot ranked by the pointer, focus or an
  // attack in flight first, then its rarity (motionSlots.ts); a hovered or attacking unit claims one to answer in.
  const faceRef = useRef<HTMLSpanElement>(null);
  const rarity = frameRarity(face);
  const cosmeticAppearance = useCosmeticAppearance(face, worn, defaultLooks);
  const artMoves = cardLook.animated || rarity === "Mythic";
  const live = useArtLive(faceRef, true);
  const engaged = live.hovered || attacking;
  // R3334000, R3340000: the shipyard idle is another use of this face's one ranked, visible motion decision, not a
  // second unranked claim of its own. A populated Dormant Starship is Legendary, so it remains eligible at Fx Low.
  const shipyardIdle = face.starship !== null && !face.starship.launched && face.starship.list.length > 0;
  const artWanted =
    (artMoves || engaged || shipyardIdle || cosmeticAppearance.animates) && settings.animatedFoil && live.onScreen;
  // R3607000: a face whose plan loops wants a slot for its keyword loops too, stilling foils alone (`animatedFoil`
  // off) never stills a keyword mark; `useArtMotion` stills the claim under every motion setting, a hidden tab and
  // the shed ladder, and a face past the budget shows every looping treatment's still frame.
  const kwWanted = planWantsMotion(rawPlan) && live.onScreen;
  const faceMotion = useArtMotion(artWanted || kwWanted, { hovered: engaged, rarity: slotRarityOf(rarity) });
  const plan = faceMotion.moving
    ? rawPlan
    : rawPlan.map((entry) => (entry.motion === "on" ? { ...entry, motion: "off" as const } : entry));
  // R3607000: the slot is shared, the outputs are not: art, foil, the diorama, the pointer response and the
  // shipyard idle still move only when the face wanted them for art (`artWanted`, which carries the
  // `animatedFoil` gate), while the keyword plan above moves on the shared `faceMotion.moving` alone.
  const artActive = faceMotion.moving && artWanted;
  const artEnabled = faceMotion.enabled && artWanted;
  const motion = artActive && (artMoves || engaged) ? artMotionOf(lookIdOf(face.defId)) : null;
  const picture = artPictureOf(version, face.set);
  const ship = shipArtOf(face.defId, unit);
  // R3350000: a moving Mythic with a diorama draws its slices, each on its own loop (and its art's motion where it has one, a
  // token printed Mythic having none), in place of its live layers.
  const diorama = artActive && (artMoves || engaged) && picture === "normal" && ship === null && shownDioramaOf(lookIdOf(face.defId), face.radiant) !== null;
  const cosmetics = cosmeticAttributes(cosmeticAppearance, artActive);
  // R3340000, R3776000: what its art wears: a glow when buffed, frost when frozen (the view's own); missing health leaves no mark.
  const buffed = attackTone === "buffed" || healthTone === "buffed";
  const frozen = unit.frozen === true;
  const wear = buffed || frozen ? { buffed, frozen } : null;

  return (
    <span
      ref={faceRef}
      className={className === undefined ? "cf cf--minion" : `cf cf--minion ${className}`}
      lang={flaggedLang(face.chinese)}
      data-layout="minion"
      data-card-type={face.type}
      data-rarity={frameRarity(face) ?? undefined}
      data-foil={foilFor(face, settings.animatedFoil, settings.rarityFoil)}
      data-radiant-face={face.radiant ? "true" : undefined}
      data-full-art={look === null ? undefined : "true"}
      data-art-first={artFirst ? "true" : undefined}
      data-version={version ?? undefined}
      data-set-look={showcase ?? undefined}
      data-set-accent={isGlitch(face.defId) ? undefined : setAccentOf(face.set)}
      data-art-motion={artMoves || engaged ? (artActive ? "animated" : "static") : undefined}
      data-art-hover={live.hovered ? "true" : "false"}
      data-art-response={artEnabled ? "true" : undefined}
      data-art-attacking={attacking ? "true" : undefined}
      data-taunt={hasKeyword(unit.keywords, "Taunt") ? "true" : undefined}
      data-flying={hasKeyword(unit.keywords, "Flying") && unit.position !== "DEF" ? "true" : undefined}
      data-vanilla={unit.vanilla === true ? "true" : undefined}
      data-tuned={face.tuning?.verdict}
      data-dormant={dormant}
      // R9491000: the face, and the card around it (Card.tsx), let the Death skull hang past the bottom edge. "armor"
      // where an Armor plate stands under the name plate too, which then rises clear of it (cards.css).
      data-death-mark={unit.hasDeath !== true ? undefined : unit.armor > 0 ? "armor" : "true"}
      // R3536005: an Evolved unit glows green (cardstate.css).
      data-evolved={unit.evolved === true ? "true" : undefined}
      {...cosmetics}
    >
      <span className="cf-scale">
        <span className="cf-portrait">
          <CardArt
            defId={face.defId}
            name={face.englishName ?? face.name}
            radiant={face.radiant}
            tags={face.tags}
            type={face.type}
            shape={artFirst || look !== null ? "full" : "frame"}
            eagerArt={eagerArt}
            fetchPriority={fetchPriority}
            starship={face.starship}
            look={starshipLook}
            ship={ship}
            picture={picture}
            motion={motion}
            live={motion !== null && !diorama}
            diorama={diorama ? { slice: "all", moving: true } : null}
            wear={wear}
          />
          {/* R3334000, R3340000: the Dormant Starship's shipyard uses this face's one ranked, on-screen motion slot. */}
          {face.starship != null && !face.starship.launched ? <ShipyardIdle list={face.starship.list} moving={artActive} /> : null}
        </span>

        <KeywordFx plan={plan} />

        {hasCrest(face) && (
          <span className="cf-crest">
            <Icon name="crest" />
          </span>
        )}

        <span className="cost-gem" data-cost={face.cost.value} data-tone={face.cost.tone} data-digits={costDigits(face.cost.text)}>
          {face.cost.text}
        </span>

        {face.element != null && (
          <span className="cf-element" data-testid="card-element" title={t("Element {element}", { element: t(face.element) })}>
            {t(face.element)}
          </span>
        )}

        {/* R7771000: the card's rank while a ranked Field Spell stands, a badge under the element chip's place. */}
        {face.rank != null && (
          <span className="cf-element cf-rank" data-testid="card-rank" title={t("Rank {rank}", { rank: formatNumber(face.rank) })}>
            {formatNumber(face.rank)}
          </span>
        )}

        {/* R3339000: the name is a plate that stays (smaller and translucent over an oval window's foot), or the hover plate:
            transparent until hover or focus, in the accessibility tree all the while, so the name is read as it was. */}
        {staticName ? (
          <span className={look === null ? "card-name card-name-compact-translucent" : "card-name"} ref={nameRef}>
            <CardName face={face} />
          </span>
        ) : (
          <span className="card-name card-name-hover" ref={nameRef}>
            <CardName face={face} />
          </span>
        )}

        {unit.vanilla === true && (
          <span className="cf-vanilla" title={t("Vanilla: its text is gone")}>
            <span className="cf-vanilla-word">{t("Vanilla")}</span>
            <span className="cf-vanilla-mark" aria-hidden="true">
              V
            </span>
          </span>
        )}

        {/* R849000: summoning sick with neither Rush nor Charge (`UnitView.sick`), Hearthstone's zzz. */}
        {unit.sick === true && (
          <span className="cf-sick" data-sick="true" role="img" aria-label={t(SICK_WORDS)} title={t(SICK_WORDS)}>
            <span aria-hidden="true">zzz</span>
          </span>
        )}

        {/* R10014000: a Field Spell lying on a unit zone has no Attack or Health to draw. */}
        {face.stats === null ? null : (
          <span className="stats">
            <span className="stat stat-attack" data-attack={unit.attack} data-tone={attackTone} data-tuned={face.tuning?.attack}>
              {unit.attack}
            </span>
            <span
              className="stat stat-health"
              data-health={unit.health}
              data-max-health={unit.maxHealth}
              data-tone={healthTone}
              data-tuned={face.tuning?.health}
            >
              {unit.health}
              <span className="cf-max">/{unit.maxHealth}</span>
            </span>
            {unit.armor > 0 && (
              <span className="stat stat-armor" data-armor={unit.armor} {...fxAttributesOf(plan, "Armor")}>
                {unit.armor}
              </span>
            )}
          </span>
        )}

        {/* R4747000: the icons run in the face's sorted order, with the face's words (`keywordWords` follows `face.keywords`). */}
        {keywordsOffFace ? null : <KeywordIcons keywords={face.keywords} words={face.keywordWords} join={face.keywordJoin} armor={unit.armor} foldOpens={foldOpens} />}

        {/* R8394000, R9659001 */}
        {keywordsOffFace ? null : <BoardMarks {...boardMarksOf(face.keywords, face.keywordWords, unit.attacks)} />}

        {/* #2435, R1839000: a Dormant card greyed and bound, under the state rail (DormantSeal.tsx). */}
        {dormant === undefined ? null : <DormantSeal />}

        {/* R2801000: a Dormant Starship's hull, a plate bolted on for each piece fused into it; R3333002: its module's icon. */}
        {face.starship != null && !face.starship.launched ? <StarshipHull list={face.starship.list} /> : null}

        <CardStates face={face} omit={DRAWN_BY_TREATMENTS} />

        {stamp !== null && <ProficiencyStamp level={stamp} />}

        {/* The `divineShieldLost` animation removes this by the keyword leaving the view. */}
        {hasKeyword(unit.keywords, "Divine Shield") && (
          <span className="shield-icon" data-icon="shield" role="img" aria-label={t("Divine Shield")} {...fxAttributesOf(plan, "Divine Shield")} />
        )}

      </span>
      {/* R9491000: on every layout, a phone's too, since only here does it turn with a Defense Position card. */}
      {unit.hasDeath === true ? <DeathMark /> : null}
    </span>
  );
}

/**
 * #3633: a card drawn again with the face it had (its hint row, its highlight or a queue step changed
 * around it) does not draw the face again: the art, the text and the marks are most of a card's work.
 */
const MemoMinionFace = memo(MinionFace);
export { MemoMinionFace as MinionFace };
