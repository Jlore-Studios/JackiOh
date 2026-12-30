// A hero: health, armor and the Heroic Power (SPEC §3, BUILD M5-T1).
//
// A click target like any card, `hero-<side>`, for a click or a DragLayer drag; whether it may be attacked is
// `props.highlight.legal` (Taunt lives in the engine). The plate holds the portrait, the seat label and the
// Heroic Powers only, at one fixed size (#2877); the seat's effects live in `HeroTray.tsx`'s tray hung off it:
// modifier badges (`SideView.modifiers`, R169, §10.1, both seats), one `modifiers-<side>` element per seat, of
// which one rebuilt from the event window (§10.8) could appear and never leave. Heroic Powers (R43, R384, R510,
// R752) are each once per turn: the first keeps the `power` testid e2e presses, others `power-<instanceId>`; the
// opponent's are tags; `usedThisTurn` is drawn, never obeyed; the flash plays on `card-<instanceId>`.
// Portrait (R1449): a click, Enter or Space on a non-target toggles the emote menu (R643: the opponent's is a
// one-item mute); a hold opens `emotes/HeroInspect.tsx` (R1330). Owed extra turns are a modifier badge (R846).
// R3976000: a hero with no emote surface (a replay's) draws `portrait`, its seat's, and opens nothing.
// R8190007: a seat that became a Jade Beauty (`jadeBeauty`) wears her art over its portrait, a look only.
// R10040002: a Mythic hero dresses the plate (`emotes/heroes/HeroDressing.tsx`) and answers a hit, a win and a loss; a
// Legendary or Mythic one has an entrance while the opening deal runs. The dressing and the entrance show only with the
// seat's own portrait, and the opponent's only while the viewer shows opponents' cosmetics.
// R1840005: a seat's Credits (spent by R1853003's Marketplace, earned by R2250001's Resource) show as
// `market-credits-<side>`, even at 0; a Resource is a hand card (#2250, R2250000), so the hand draws it.

import { useMemo, type ReactElement } from "react";

import { DEFAULT_PORTRAIT } from "@jackioh/shared";

import { CardArt } from "../cards/art/CardArt.tsx";
import { readerName } from "../cards/chinese.ts";
import { useCardSettings } from "../cards/settings.ts";
import { useInspectTrigger } from "../cards/inspect/index.ts";
import type { FaceModel } from "../cards/model.ts";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { HeroEntrance } from "../emotes/heroes/HeroEntrance.tsx";
import { heroMood } from "../emotes/heroes/mood.ts";
import { HeroInspect } from "../emotes/HeroInspect.tsx";
import { HeroPortrait, usePortraitReaction } from "../emotes/Portrait.tsx";
import { portraitDefs } from "../emotes/portraits.ts";
import { EmoteMenu, EmoteShow as EmoteShowEl, MuteMenu } from "../emotes/ui.tsx";
import { useSetting } from "../settings/store.ts";
import { ACTIVATED_EVENT } from "./ActivateControl.tsx";
import { useCardInfo, useFieldPower } from "./catalog.ts";
import { cx, isLegal, isSelected, legalAttr, PopLayer, type Pops } from "./Card.tsx";
import { AttackOverflowPreview, AttackTargetPreview } from "./AttackOutcome.tsx";
import { BadgeBubble } from "./badgeBubble.tsx";
import { outcomeFor, overflowFor } from "./attackOutcome.ts";
import HeroTray, { RIFT_SPENT_LABEL, RIFT_SPENT_NOTE } from "./HeroTray.tsx";
import {
  sideView,
  testid,
  type AnimatingMap,
  type BoardControl,
  type ClickTarget,
  type HeroEmotes,
  type Highlight,
  type SeatFace,
  type Side,
} from "./contract.ts";
import { faceModelIn, useLiveFace } from "./faces.ts";
import { glowAttr } from "./glow.ts";
import { useOsReducedMotion } from "./useOsReducedMotion.ts";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { JADE_BEAUTY_DEF_ID } from "../wire/engineConfig.ts";
import { heroPlace } from "./placeWords.ts";
import type { CardView, HeroPowerView, PlayerView } from "@jackioh/shared";

export type { HeroEmotes } from "./contract.ts";

export type HeroProps = {
  view: PlayerView;
  side: Side;
  highlight?: Highlight;
  animating?: AnimatingMap;
  onClick?: (target: ClickTarget) => void;
  onControl?: (control: BoardControl) => void;
  pops?: Pops;
  emotes?: HeroEmotes;
  /** R3976000: the seat's portrait where no emote surface gives one (a replay's board); absent, the default. */
  portrait?: SeatFace;
  /** The seat's label, drawn over `You`/`Opponent` (a practice game's `AI · Easy` on the opponent's seat). */
  seatLabel?: string;
  /** R10040002: how long the opening deal runs, while it does: the hero's entrance lasts as long. */
  entranceMs?: number | undefined;
};

/** The portrait's hold has no overlay of its own: it opens the hero's view through Game. */
const NO_OVERLAY = (): null => null;

/** R847's words live with the tray that draws them (`HeroTray.tsx`); re-exported for their tests. */
export { RIFT_SPENT_LABEL, RIFT_SPENT_NOTE };

/** R1449: the keys that open the inspect view from the portrait's button, a hold's keyboard twin. */
function isInspectKey(event: { key: string; shiftKey: boolean }): boolean {
  return event.key === "ContextMenu" || (event.shiftKey && event.key === "F10");
}

export default function Hero(props: HeroProps): ReactElement {
  const { view, side } = props;
  const seat = sideView(view, side);
  const hero = seat.hero;
  const emotes = props.emotes;
  const face = emotes?.portrait ?? props.portrait ?? DEFAULT_PORTRAIT;
  const portrait = typeof face === "string" ? face : DEFAULT_PORTRAIT;
  // R10040002
  const mood = heroMood(portrait, props.animating?.get(testid.hero(side)), view.result, seat.player);
  const { opponentCosmetics } = useCardSettings();
  const dressed = typeof face === "string" && seat.jadeBeauty !== true && (side === "you" || opponentCosmetics);
  const menu = emotes?.menu ?? null;
  const inspect = emotes?.inspect === true;
  const portraitName = readerName(portraitDefs()[portrait].def);

  const testId = testid.hero(side);
  const legal = isLegal(props.highlight, testId);
  const selected = isSelected(props.highlight, testId);
  const target: ClickTarget = { on: "hero", side };
  // R3615000: the hovered attack's marker, while this hero is its target. A hero never strikes back
  // (R3100000), so it wears no taken marker of its own.
  const hovered = props.highlight?.hoveredAttack;
  const targetOutcome = hovered?.target === testId ? outcomeFor(props.highlight, testId) : undefined;
  // R4290000: what the hovered attack on a unit tramples onto this hero.
  const overflow = overflowFor(props.highlight, testId);

  // R1331: the portrait reacts as its menu or its view opens, and not at all under either Reduce
  // Motion switch.
  const panelReduces = useSetting("reduceMotion");
  const osReduces = useOsReducedMotion();
  const reacting = usePortraitReaction(menu !== null, panelReduces || osReduces);
  // R1449: a touch or mouse held on the portrait opens the view, unless the hero is a target (a hold there
  // is aiming); no hover. The trigger's capture swallows the click a lift sends, which would toggle the menu;
  // menus stop their own pointerdowns. A right-click, the context-menu key and Shift+F10 are the hold's twins;
  // Game ignores all three while anything is targeted (the drag layer takes the right-click to cancel).
  const press = useInspectTrigger(
    emotes === undefined ? null : { key: `hero-portrait-${side}`, render: NO_OVERLAY },
    {
      hover: false,
      longPress: !legal,
      holdAnyPointer: true,
      onLongPress: () => emotes?.onPortraitHold(),
      onContextMenu: () => emotes?.onPortraitHold(),
    },
  );

  return (
    <div
      className={cx("hero", `hero-${side}`)}
      data-testid={testId}
      data-side={side}
      data-legal={legalAttr(legal)}
      data-selected={selected ? "true" : undefined}
      data-animating={props.animating?.get(testId)}
      data-glow={glowAttr(props.highlight, testId)}
      // No aria-disabled while the hero is not a target, as a card carries: the hero holds controls
      // of its own (the portrait's button, its menu, the Heroic Power), and a disabled ancestor would
      // have assistive tech read every one of them as disabled (R1449). Not being a tab stop says it.
      aria-label={heroPlace(side)}
      tabIndex={legal ? 0 : undefined}
      onClick={() => {
        // Issue §2: targeting always wins. A legal hero is a target, so the click lands on it; a
        // non-legal one toggles its menu on the portrait instead (R1449).
        if (legal) {
          props.onClick?.(target);
        } else {
          emotes?.onPortrait();
        }
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter" && event.key !== " ") return;
        // A key on a control inside the hero is that control's: the portrait's open button and the
        // Heroic Power's must keep their own Enter and Space.
        if (event.target !== event.currentTarget) return;
        event.preventDefault();
        if (!legal) return;
        props.onClick?.(target);
      }}
    >
      {dressed && <HeroDressing portrait={portrait} mood={mood} />}
      {/* Issue §1: the portrait is the hero's art, with health and armor badged on it. The badges
          are the same `hero-health`/`hero-armor` elements, moved inside the oval. */}
      <HeroPortrait
        portrait={portrait}
        {...(typeof face === "string" ? {} : face)}
        health={hero.health}
        armor={hero.armor}
        reacting={reacting}
        mood={mood}
        press={emotes === undefined ? undefined : press.handlers}
      >
        {emotes !== undefined && (
          <button
            type="button"
            className="hero-portrait-open"
            aria-label={
              side === "you"
                ? t("Emotes for {name}, your hero; hold, or Shift+F10, to inspect", { name: portraitName })
                : t("Mute emotes for {name}, the opponent's hero; hold, or Shift+F10, to inspect", { name: portraitName })
            }
            aria-haspopup="menu"
            aria-expanded={menu !== null}
            title={
              side === "you"
                ? t("{name}: tap for emotes, hold to inspect", { name: portraitName })
                : t("{name}: tap for the mute, hold to inspect", { name: portraitName })
            }
            // A legal hero is the one tab stop (its own tabIndex), the button reached only by a pointer.
            tabIndex={legal ? -1 : undefined}
            onKeyDown={(event) => {
              if (!isInspectKey(event)) return;
              event.preventDefault();
              if (!legal) emotes.onPortraitHold();
            }}
          />
        )}
        {emotes?.show !== null && emotes?.show !== undefined && (
          <EmoteShowEl key={emotes.show.key} show={emotes.show} />
        )}
        {dressed && props.entranceMs !== undefined && <HeroEntrance portrait={portrait} durationMs={props.entranceMs} />}
        {/* R8190007: a seat that became a Jade Beauty wears her portrait over its own. */}
        {seat.jadeBeauty === true && <JadeBeautyPortrait side={side} />}
        {/* #2877: the Jade Counter (R961) and the Credits (R1840005) ride on the portrait as
            health and armor do, so gaining one never moves the plate. The same elements —
            classes, testids and attributes — only their parent moved. */}
        {(seat.jade ?? 0) > 0 && (
          <BadgeBubble note={t("Jade Counter")} className="hero-jade" data-jade={seat.jade} title={t("Jade Counter")}>
            {formatNumber(seat.jade ?? 0)}
          </BadgeBubble>
        )}
        {/* #4251: R3540000's Burn and Toxic and R3548000's Woozy ride the tray now
            (`HeroTray.tsx`), as labelled chips beside the plate, so no portrait badge covers
            them; R987's Luck went with them. */}
        {/* R1840005: the Credits, 0 included, once the view carries them. */}
        {seat.marketCredits !== undefined && (
          <BadgeBubble
            note={t("Credits")}
            className="hero-credits"
            data-testid={`market-credits-${side}`}
            data-credits={seat.marketCredits}
            title={t("Credits")}
          >
            {formatNumber(seat.marketCredits)}
          </BadgeBubble>
        )}
        {/* R1449: the click's menu, hung off the portrait as it was before R1330. A hold puts the
            same menu in the inspect view below instead. */}
        {emotes !== undefined && menu === "emotes" && !inspect && (
          <EmoteMenu
            side={side}
            hand={emotes.hand}
            gate={emotes.gate}
            disabled={emotes.canSend === false}
            onPick={emotes.onPick}
            onClose={emotes.onCloseMenu}
          />
        )}
        {emotes !== undefined && menu === "mute" && !inspect && (
          <MuteMenu muted={emotes.muted} onMute={emotes.onMute} onClose={emotes.onCloseMenu} />
        )}
      </HeroPortrait>
      <span className="hero-seat">{props.seatLabel ?? (side === "you" ? t("You") : t("Opponent"))}</span>

      {hero.power !== null &&
        (side === "you" ? (
          // The one `power` testid in the DOM.
          <PowerButton power={hero.power} testId={testid.power} props={props} heroLegal={legal} />
        ) : (
          <PowerTag view={view} power={hero.power} heroLegal={legal} />
        ))}

      {/* Any further power this player controls (R43), each its own control on your side. */}
      {(hero.powers ?? [])
        .filter((power) => power.instanceId !== hero.power?.instanceId)
        .map((power) =>
          side === "you" ? (
            <PowerButton key={power.instanceId} power={power} testId={testid.powerOf(power.instanceId)} extra props={props} heroLegal={legal} />
          ) : (
            <PowerTag key={power.instanceId} view={view} power={power} extra heroLegal={legal} />
          ),
        )}

      {/* #2877: the seat's effects live in the tray hung off the plate, out of flow, so the
          plate keeps one size however many the seat carries. */}
      <HeroTray side={side} seat={seat} animating={props.animating} />

      <PopLayer pops={props.pops} />
      {targetOutcome !== undefined && <AttackTargetPreview outcome={targetOutcome} target={testId} />}
      {overflow !== undefined && <AttackOverflowPreview overflow={overflow} hero={testId} />}

      {emotes !== undefined && menu !== null && inspect && (
        <HeroInspect
          side={side}
          portrait={portrait}
          health={hero.health}
          armor={hero.armor}
          luck={seat.luck}
          jade={seat.jade}
          burn={hero.burn}
          toxic={hero.toxic}
          woozy={seat.tipsy}
          marketCredits={seat.marketCredits}
          menu={menu}
          hand={emotes.hand}
          gate={emotes.gate}
          canSend={emotes.canSend}
          muted={emotes.muted}
          onPick={emotes.onPick}
          onMute={emotes.onMute}
          onClose={emotes.onCloseMenu}
        />
      )}
    </div>
  );
}

/** R8190007: Jade Beauty's art in the portrait's oval, over the seat's own portrait; a look only. */
function JadeBeautyPortrait({ side }: { side: Side }): ReactElement {
  const info = useCardInfo(JADE_BEAUTY_DEF_ID, true);
  return (
    <span className="hero-jade-beauty" data-testid={testid.jadeBeauty(side)} aria-hidden="true">
      <CardArt
        defId={JADE_BEAUTY_DEF_ID}
        radiant
        tags={info.def?.tags ?? []}
        type={info.def?.type ?? "Unit"}
        shape="oval"
        name={info.name}
      />
    </span>
  );
}

/**
 * R1639000: the mark a used Heroic Power wears, first in its chip so the chip's clip never takes it. The
 * space keeps the name "Used Ranching" (a flex box draws none; Board.tsx's Pile).
 */
function UsedMark({ power }: { power: HeroPowerView }): ReactElement | null {
  if (!power.usedThisTurn) return null;
  return (
    <>
      <span className="power-used">{t("Used")}</span>{" "}
    </>
  );
}

function usedTitle(power: HeroPowerView): string {
  return t("{power}: used this turn", { power: t(power.title) });
}

/**
 * The face-up backrow card a Heroic Power is (view_for builds each `HeroPowerView` from one, `instanceId` the same):
 * the view's own word on whether it is Radiant, and its numbers.
 */
function powerCard(view: PlayerView, power: HeroPowerView): CardView | null {
  for (const seat of [view.you, view.opponent]) {
    for (const slot of seat.backrow) {
      if (slot !== null && !slot.faceDown && slot.instanceId === power.instanceId) return slot;
    }
  }
  return null;
}

/**
 * #7027: the face a Heroic Power opens, from the view alone (CLAUDE.md rule 7): #98's definition printing only the
 * rolled power (R752), drawn as the board draws the power's backrow card (`Card.tsx`: `useLiveFace`, the rolled
 * power, the type the view names), so a Radiant power and its in-play numbers come from the view. A view that holds
 * no such card (a test's fixture) opens the printed card with the rolled power. Memoized, so a re-render of the
 * board does not cross into the WebAssembly again.
 */
function usePowerFace(view: PlayerView, power: HeroPowerView): FaceModel {
  const locale = useLocale();
  const card = powerCard(view, power);
  const info = useCardInfo(power.defId, card?.radiant ?? false);
  const fieldPower = useFieldPower(power.instanceId) ?? { name: power.name };
  const live = useLiveFace(info, card, { ...(card === null ? {} : { type: card.type }), fieldPower });
  const { def, name } = info;
  const printed = useMemo(
    () =>
      card !== null
        ? null
        : faceModelIn({ defId: power.defId, def, name, radiant: false, chinese: false, inPlay: { power: { name: power.name } } }, locale),
    [card, def, name, power.defId, power.name, locale],
  );
  return printed ?? live;
}

/**
 * #7027: one Heroic Power's inspect trigger, a card's (`Card.tsx`): a hover preview, and a hold of any pointer that
 * opens the sheet, keyed by the power's instance so it never meets a card's key. While its hero is a legal target a
 * hold opens nothing and a tap is the hero's (R1449, "targeting always wins": the chip covers part of the hero). The click that lifts a hold is
 * swallowed by the trigger's `onClickCapture`, so a hold never activates and a tap still does. No `keyHint`: no key
 * opens a power's rules (R2126000 adds none), so the preview promises none.
 */
function usePowerInspect(view: PlayerView, power: HeroPowerView, heroLegal: boolean): ReturnType<typeof useInspectTrigger> {
  const face = usePowerFace(view, power);
  return useInspectTrigger(
    { key: `power-${power.instanceId}`, face },
    { prefer: "beside", showLoc: false, holdAnyPointer: true, touchSheet: true, longPress: !heroLegal },
  );
}

/** The opponent's Heroic Power: a tag that opens its rules on a tap, a hold or a hover. */
function PowerTag({
  view,
  power,
  extra = false,
  heroLegal,
}: {
  view: PlayerView;
  power: HeroPowerView;
  extra?: boolean;
  heroLegal: boolean;
}): ReactElement {
  const inspect = usePowerInspect(view, power, heroLegal);
  return (
    <>
      <span
        className={cx("power-tag", extra && "power-extra")}
        data-instance-id={extra ? power.instanceId : undefined}
        data-used={power.usedThisTurn ? "true" : "false"}
        data-x={power.x}
        title={power.usedThisTurn ? usedTitle(power) : undefined}
        {...inspect.handlers}
        onClick={(event) => {
          // A legal hero takes the click as its target: it bubbles to the hero (R1449).
          if (heroLegal) return;
          event.stopPropagation();
          inspect.openSheet(event.currentTarget);
        }}
      >
        <UsedMark power={power} />
        {t(power.title)}
        <span className="power-x">{formatNumber(power.x)}</span>
      </span>
      {inspect.overlay}
    </>
  );
}

/**
 * One of the viewer's Heroic Powers. A press reports its instance as an activation, never the `power` board
 * control; `data-instance-id` is also what a drag from it reads (game/drag/targets.ts).
 */
function PowerButton({
  power,
  testId,
  extra = false,
  props,
  heroLegal,
}: {
  power: HeroPowerView;
  testId: string;
  extra?: boolean;
  props: HeroProps;
  heroLegal: boolean;
}): ReactElement {
  const live = isLegal(props.highlight, testId);
  const flashing = props.animating?.get(testid.card(power.instanceId)) === ACTIVATED_EVENT;
  const inspect = usePowerInspect(props.view, power, heroLegal);
  const title = power.usedThisTurn
    ? usedTitle(power)
    : t("{power}: Activate, spend ({x})", { power: t(power.title), x: formatNumber(power.x) });
  // #7027: the trigger sits on a wrapper, because a disabled button takes no pointer event (board.css lets the touch
  // through it): a tap on a power that cannot fire opens its rules, a live one's tap reaches the button and activates
  // (its click stops there), and a hold's lift is swallowed by the trigger's capture before it gets there. The
  // overlay is the wrapper's sibling, never inside it, so a click on the sheet cannot reach the activation.
  return (
    <>
      <span
        className="power-wrap"
        title={live ? undefined : title}
        {...inspect.handlers}
        onClick={(event) => {
          // A legal hero takes the click as its target: it bubbles to the hero (R1449).
          if (heroLegal) return;
          event.stopPropagation();
          inspect.openSheet(event.currentTarget);
        }}
      >
        <button
          type="button"
          className={cx("power-button", "button-secondary", extra && "power-extra")}
          data-testid={testId}
          data-instance-id={power.instanceId}
          data-legal={legalAttr(live)}
          data-selected={isSelected(props.highlight, testId) ? "true" : undefined}
          data-animating={props.animating?.get(testId)}
          data-glow={glowAttr(props.highlight, testId)}
          data-used={power.usedThisTurn ? "true" : "false"}
          data-x={power.x}
          data-flash={flashing ? ACTIVATED_EVENT : undefined}
          aria-disabled={live ? undefined : "true"}
          disabled={!live}
          title={title}
          onClick={(event) => {
            event.stopPropagation();
            if (!live) return;
            props.onClick?.({ on: "activate", instanceId: power.instanceId });
          }}
        >
          <UsedMark power={power} />
          {t(power.title)}
          <span className="power-x">{formatNumber(power.x)}</span>
        </button>
      </span>
      {inspect.overlay}
    </>
  );
}
