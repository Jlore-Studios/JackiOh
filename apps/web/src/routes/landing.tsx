// Landing's front door (B37-B39): a fan of real cards and one call to action; CSS stays scoped to
// `.landing` so it cannot affect the board layout. R765 shows an active online game: inside the menus'
// shell, Home, it draws the shell's status row under its corner (R3728002), and Friends is the shell's
// navigation's (R3728000).
// R9365000: the fan's card back is the one an active account has equipped and owns.
// R9366000: a fan card an active account has something equipped on wears it (landingFanCopy.tsx).
// R9961000: a visit's hand is Battlegrounds cards as often as the player's finished games were Battlegrounds.

import { Suspense, useCallback, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ReactElement, type ReactNode, type RefObject } from "react";

import { ECONOMY_LIVE, GATE_SLOW_NOTICE_SECONDS } from "@jackioh/server-config";

import type { CardDef } from "@jackioh/shared";

import { landingFanCardTestid, landingTestid } from "../auth/testids.ts";
import type { BgFanCard } from "../battlegrounds/landingFan.ts";
import { CardBack } from "../cards/CardBack.tsx";
import { cardDetailChunk, prefetchCardDetail } from "../cards/inspect/cardDetailChunk.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { useCardPicksAccountSync } from "../cards/cardPicksSync.ts";
import { resolveDeckCosmetic, useCosmetics, useOwnsAccountCosmetic, type CardOwnership } from "../cards/cosmetics.ts";
import { FULL_ART_GATED, useOwnCopy } from "../cards/fullArt.ts";
import { ViewerAccountCosmetics } from "../cards/ownedFullArt.ts";
import { useInspectTrigger } from "../cards/inspect/useInspectTrigger.tsx";
import type { FaceModel } from "../cards/model.ts";
import { useProficiencyAccountSync } from "../cards/proficiencySync.ts";
import { readerName } from "../cards/chinese.ts";
import { useFaceModel } from "../game/faces.ts";
import { useOsReducedMotion } from "../game/useOsReducedMotion.ts";
import { useVisibleNow } from "../game/visibleNow.ts";
import { useCardSettings } from "../cards/settings.ts";
import JlorePill from "../economy/JlorePill.tsx";
import LanguageButton from "../i18n/LanguageButton.tsx";
import { InboxBell } from "../inbox/InboxBell.tsx";
import { Icon } from "../icons/Icon.tsx";
import { formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { useAccount, type Account } from "../net/gate.ts";
import { BackLayer } from "../net/backLayers.ts";
import { battlegroundsOpenNow, useBattlegroundsOpen } from "../net/battlegroundsOpen.ts";
import { useSettingsAccountSync } from "../settings/accountSync.ts";
import { useGuestPlay } from "../net/guestPlay.ts";
import { loginPath, paths } from "../net/navigate.ts";
import { useKeptLinkOpensLobby } from "../net/roomLink.ts";
import { readSession } from "../net/session.ts";
import { EngineFailedNotice } from "../wasm/EngineFailedNotice.tsx";
import { useEngineLoad } from "../wasm/useEngineReady.ts";
import { SettingsButton } from "../settings/index.ts";
import { useMenuShell } from "../shell/context.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { useSetting } from "../settings/store.ts";
import { battlegroundsShare, readBattlegroundsGames } from "../stats/battlegroundsTally.ts";
import { BATTLEGROUNDS_FAN_WAIT_MS, ROTATION_INTERVAL_MS, ROTATION_MIN_GAMES, ROTATION_SWAP_MS } from "../stats/config.ts";
import { PlayerStatsCard } from "../stats/PlayerStatsCard.tsx";
import { readPlayerStats, usePlayerStats } from "../stats/store.ts";
import {
  EVEN,
  corePool,
  dealLandingFan,
  favoringFullArt,
  featureWeight,
  rotateFan,
  shippedPool,
  type FanFace,
  type RandomSource,
} from "./landingFan.ts";
import { FanCopy, fanPrintsWords, useFanOwnership } from "./landingFanCopy.tsx";
import { NewsList, useNews } from "./NewsPanel.tsx";
import { QuestsView, useQuests } from "./QuestsPanel.tsx";
import { followInApp } from "./nav.tsx";
import { SiteFooter } from "./SiteFooter.tsx";

import "../auth/tavern.css";
import "./landing.css";
import "./top-bar.css";

const DEV_ONLY = import.meta.env.MODE !== "production";

/** R639: the card's detail dialog, loaded when a fan card is first opened, so the first screen stays light. */
const CardDetailDialog = cardDetailChunk.Screen;

type LandingMotion = "full" | "reduced";
type LandingAccountState = "loading" | "anonymous" | "signed-in";

/** `data-motion` exposes the media query or setting to tests; CSS also honors both directly. */
function useMotion(): LandingMotion {
  const osReduces = useOsReducedMotion();
  const settingReduces = useSetting("reduceMotion");

  return osReduces || settingReduces ? "reduced" : "full";
}

function accountState(account: Account): LandingAccountState {
  if (account.kind === "loading") return "loading";
  if (account.kind === "ready") return "signed-in";
  // A failed read does not override a local session: offer Account, not Sign in.
  if (account.kind === "error" && readSession() !== null) return "signed-in";
  return "anonymous";
}

// The hand of cards

/**
 * R9365000: the account's equipped card back where it is `active` and owns it (R1833000), else the Standard
 * back. The fan has no deck, so no deck's own back counts.
 */
function EquippedCardBack({ active }: { active: boolean }): ReactElement {
  const picks = useCosmetics();
  const owns = useOwnsAccountCosmetic();
  return <CardBack back={active ? resolveDeckCosmetic("cardBack", null, picks, owns) : undefined} />;
}

/** R9961000: the Battlegrounds hand's code, which arrives only for a visit whose roll asks for it. */
type BgFan = typeof import("../battlegrounds/landingFan.ts");

/** The hand's kind travels with its cards, so a swap draws from the pool it was dealt from (R9961000). */
type Hand =
  | { readonly kind: "cards"; readonly faces: readonly FanFace[] }
  | { readonly kind: "battlegrounds"; readonly faces: readonly BgFanCard[] };

/** What a card of the hand is told about its place and its holds. */
type SlotProps = { index: number; swapped: boolean; onHold: (held: boolean) => void; onSheet: (open: boolean) => void };

/** R374 deals four real faces and a back; R639 makes each face a readable control and holds the fan while it is read. R704 owns its animation. */
function CardFan({
  hand,
  bg,
  onOpen,
  onHold,
  onSheet,
  backToken,
  cosmeticsGated,
  owned,
}: {
  /** Null until it is dealt. */
  hand: Hand | null;
  bg: BgFan | null;
  onOpen: (def: CardDef) => void;
  onHold: (held: boolean) => void;
  onSheet: (open: boolean) => void;
  /** R9365000: the active account's token; null while there is none, which draws the Standard back. */
  backToken: string | null;
  cosmeticsGated: boolean;
  /** R9366000: what the equipped faces are worn behind; null draws every face as a visitor's. */
  owned: CardOwnership | null;
}): ReactElement {
  const count = hand?.faces.length ?? 0;
  const locale = useLocale();
  // R9961000: the mode's faces, built as the hand or the language changes.
  const battlegrounds = useMemo(
    () => (hand?.kind === "battlegrounds" && bg !== null ? hand.faces.map((card) => ({ ...card, face: bg.bgFanFace(card, locale) })) : []),
    [hand, bg, locale],
  );
  return (
    <div
      className="landing-fan"
      data-testid={landingTestid.fan}
      data-kind={hand?.kind}
      style={{ "--fan-swap": `${String(ROTATION_SWAP_MS)}ms` } as CSSProperties}
      onMouseEnter={() => {
        onHold(true);
      }}
      onMouseLeave={() => {
        onHold(false);
      }}
      onFocus={() => {
        onHold(true);
      }}
      onBlur={() => {
        onHold(false);
      }}
    >
      {/* R704: a slot is keyed by its place, not its card, so it stays mounted through a swap and the card going out can fizzle away in it while the new one fades in. */}
      {hand?.kind === "cards"
        ? hand.faces.map((face, index) => (
            <LandingFanSlot
              key={index}
              face={face}
              id={face.def.id}
              card={(swapped) => (
                // R9366000: each card's copy wraps it from above, the preview `LandingFanCard` renders included.
                <FanCopy key={face.def.id} defId={face.def.id} owned={owned}>
                  <ShippedFanCard face={face} index={index} swapped={swapped} onOpen={onOpen} onHold={onHold} onSheet={onSheet} />
                </FanCopy>
              )}
              ghost={(leaving) => (
                <FanCopy key={`leaving-${leaving.def.id}`} defId={leaving.def.id} owned={owned}>
                  <ShippedGhost face={leaving} />
                </FanCopy>
              )}
            />
          ))
        : null}
      {/* R9961000: a Battlegrounds card draws the mode's default looks, so no `FanCopy` wraps it, and its click
          opens the inspect sheet on that face, never the card game's detail view. */}
      {battlegrounds.map((card, index) => (
        <LandingFanSlot
          key={index}
          face={card}
          id={card.id}
          card={(swapped) => (
            <LandingFanCard
              key={card.id}
              id={card.id}
              face={card.face}
              name={card.face.name}
              radiant={card.radiant}
              inspectKey={`landing-fan-battlegrounds-${card.id}`}
              index={index}
              swapped={swapped}
              onHold={onHold}
              onSheet={onSheet}
            />
          )}
          ghost={(leaving) => <LeavingGhost key={`leaving-${leaving.id}`} id={leaving.id} face={leaving.face} radiant={leaving.radiant} />}
        />
      ))}
      <div className="landing-fan-slot" aria-hidden="true">
        <div
          className="landing-fan-card landing-fan-card--back"
          data-testid={landingFanCardTestid(count)}
          data-face="down"
        >
          {/* R9365000: this page stands outside `Gated`, so the back mounts its own ownership, around
              itself alone: the slot stays mounted (no new deal) and the page never waits for the read. */}
          <ViewerAccountCosmetics token={backToken} gated={cosmeticsGated}>
            <EquippedCardBack active={backToken !== null} />
          </ViewerAccountCosmetics>
        </div>
      </div>
    </div>
  );
}

/** R704 keeps the outgoing card as a decorative, inert ghost for `ROTATION_SWAP_MS`. */
function LandingFanSlot<Face>({ face, id, card, ghost }: {
  face: Face;
  id: string;
  card: (swapped: boolean) => ReactNode;
  ghost: (leaving: Face) => ReactNode;
}): ReactElement {
  // Rendering notices a new card so its ghost and replacement first paint together.
  const [shown, setShown] = useState({ face, id });
  const [leaving, setLeaving] = useState<Face | null>(null);
  if (shown.id !== id) {
    setShown({ face, id });
    setLeaving(shown.face);
  }
  useEffect(() => {
    if (leaving === null) return undefined;
    const timer = window.setTimeout(() => {
      setLeaving(null);
    }, ROTATION_SWAP_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [leaving]);
  return (
    <div className="landing-fan-slot">
      {card(leaving !== null)}
      {leaving === null ? null : ghost(leaving)}
    </div>
  );
}

/** A card of the card game's hand: a click opens its detail dialog. */
function ShippedFanCard({ face: { def, radiant }, onOpen, ...slot }: SlotProps & { face: FanFace; onOpen: (def: CardDef) => void }): ReactElement {
  // #4511: built once per card, so hovering or swapping elsewhere never rebuilds it.
  const face = useFaceModel({ defId: def.id, def, radiant });
  const own = useOwnCopy();
  return (
    <LandingFanCard
      {...slot}
      id={def.id}
      face={face}
      name={readerName(def)}
      radiant={radiant}
      worn={own}
      inspectKey={`landing-fan-${def.id}`}
      onIntent={prefetchCardDetail}
      onOpen={() => {
        onOpen(def);
      }}
    />
  );
}

/** A touch hold previews a face and holds the fan; a click, Enter or Space opens the card. */
function LandingFanCard({
  id,
  face,
  name,
  radiant,
  worn = false,
  index,
  swapped,
  inspectKey,
  onOpen,
  onIntent,
  onHold,
  onSheet,
}: SlotProps & {
  id: string;
  face: FaceModel;
  name: string;
  radiant: boolean;
  worn?: boolean;
  inspectKey: string;
  /** Absent: a click opens the inspect sheet on the face. */
  onOpen?: () => void;
  /** The player is about to open it. */
  onIntent?: () => void;
}): ReactElement {
  const inspect = useInspectTrigger({ key: inspectKey, face }, { hover: false, prefer: "above" });
  // R704 fixes this mount's opening-deal or swap apparition.
  const [entry] = useState<"deal" | "swap">(swapped ? "swap" : "deal");
  const held = inspect.open !== null;
  useEffect(() => {
    if (!held) return undefined;
    onHold(true);
    return () => {
      onHold(false);
    };
  }, [held, onHold]);
  // The sheet holds the fan by itself: its scrim and its focus both clear the pointer's and focus's hold, and a
  // swap under it would take the card, and the sheet with it.
  const sheet = inspect.open === "sheet";
  useEffect(() => {
    if (!sheet) return undefined;
    onSheet(true);
    return () => {
      onSheet(false);
    };
  }, [sheet, onSheet]);
  const open = (element: Element): void => {
    if (onOpen === undefined) inspect.openSheet(element);
    else onOpen();
  };
  return (
    <>
      <div
        className="landing-fan-card landing-fan-card--face"
        data-testid={landingFanCardTestid(index)}
        data-face="up"
        data-entry={entry}
        data-def-id={id}
        data-radiant={radiant ? "true" : undefined}
        role="button"
        tabIndex={0}
        aria-label={t("Read {name}", { name })}
        {...inspect.handlers}
        onPointerEnter={(event) => {
          onIntent?.();
          inspect.handlers.onPointerEnter(event);
        }}
        onFocus={onIntent}
        onTouchStart={onIntent}
        onClick={(event) => {
          open(event.currentTarget);
        }}
        onKeyDown={(event) => {
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          open(event.currentTarget);
        }}
      >
        <CardFace face={face} worn={worn} />
      </div>
      {inspect.overlay}
    </>
  );
}

/** R704's outgoing card as a decorative, inert ghost. */
function LeavingGhost({ id, face, radiant, worn = false }: { id: string; face: FaceModel; radiant: boolean; worn?: boolean }): ReactElement {
  return (
    <div
      className="landing-fan-card landing-fan-card--leaving"
      data-testid={landingTestid.fanLeaving}
      data-def-id={id}
      data-radiant={radiant ? "true" : undefined}
      aria-hidden="true"
    >
      <CardFace face={face} worn={worn} />
    </div>
  );
}

/** Its face is built once, as the fan card's is. */
function ShippedGhost({ face: { def, radiant } }: { face: FanFace }): ReactElement {
  const face = useFaceModel({ defId: def.id, def, radiant });
  const own = useOwnCopy();
  return <LeavingGhost id={def.id} face={face} radiant={radiant} worn={own} />;
}

const EMBER_COUNT = 10;

function Backdrop(): ReactElement {
  return (
    <div className="landing-backdrop" aria-hidden="true">
      <div className="landing-hearth" />
      <div className="landing-table" />
      <div className="landing-embers">
        {Array.from({ length: EMBER_COUNT }, (_, index) => (
          <span key={index} className="landing-ember" />
        ))}
      </div>
      <div className="landing-vignette" />
    </div>
  );
}

// The corner slot and the calls to action

/** True once the account has been loading for `GATE_SLOW_NOTICE_SECONDS`. */
function useSlowLoading(account: Account): boolean {
  const loading = account.kind === "loading";
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!loading) return;
    const timer = window.setTimeout(() => {
      setSlow(true);
    }, GATE_SLOW_NOTICE_SECONDS * 1000);
    return () => {
      window.clearTimeout(timer);
      setSlow(false);
    };
  }, [loading]);
  return loading && slow;
}

function Corner({ account }: { account: Account }): ReactElement {
  const slow = useSlowLoading(account);
  if (account.kind === "loading" && !slow) {
    // R7482000
    return <Skeleton variant="control" word={t("Account")} label={t("Checking your account…")} testId={landingTestid.accountLoading} />;
  }
  // A slow or failed read with a local session still offers Account.
  const holdsSession = (account.kind === "loading" || account.kind === "error") && readSession() !== null;
  if (account.kind === "ready" || holdsSession) {
    return (
      <a
        className="landing-corner-link top-bar-button top-bar-button--text top-bar-button--compact"
        href={paths.account}
        data-testid={landingTestid.account}
        onClick={followInApp(paths.account)}
      >
        {/* R7362000: under 360 px the account's glyph stands alone and the word is the link's hidden name. */}
        <Icon name="account" className="top-bar-button__glyph" />
        <span className="top-bar-button__word">{t("Account")}</span>
      </a>
    );
  }
  return (
    <a
      className="landing-corner-link top-bar-button top-bar-button--text"
      href={paths.login}
      data-testid={landingTestid.signIn}
      onClick={followInApp(paths.login)}
    >
      {t("Sign in")}
    </a>
  );
}

/** R2035000: the bookmark's glyph, an exclamation on a brass disc like Jlore's coin. */
function QuestGlyph(): ReactElement {
  return (
    <svg
      className="landing-quests-glyph"
      viewBox="0 0 24 24"
      width="18"
      height="18"
      focusable="false"
      aria-hidden="true"
    >
      <circle cx="12" cy="12" r="10" fill="currentColor" opacity="0.28" />
      <circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M12 6.5 V13.5" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" />
      <circle cx="12" cy="17.2" r="1.3" fill="currentColor" />
    </svg>
  );
}

/** R2875002: the news bookmark's glyph, a scroll rolled at both ends, drawn as the quests' is. */
function NewsGlyph(): ReactElement {
  return (
    <svg
      className="landing-news-glyph"
      viewBox="0 0 24 24"
      width="18"
      height="18"
      focusable="false"
      aria-hidden="true"
    >
      <rect x="7" y="5.5" width="10" height="13" fill="currentColor" opacity="0.28" />
      <path d="M7 5.5 V18.5 M17 5.5 V18.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <rect x="4.5" y="3.5" width="15" height="3.5" rx="1.75" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <rect x="4.5" y="17" width="15" height="3.5" rx="1.75" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M9.5 10.5 H14.5 M9.5 13.5 H14.5" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

/** R2035000: how long the quests' parchment takes to unroll, and to roll back up; the news' too (R2875002). */
export const QUESTS_UNROLL_MS = 220;

/** The unroll's length, as the sheet reads it. */
const UNROLL_STYLE = { "--quests-unroll": `${String(QUESTS_UNROLL_MS)}ms` } as CSSProperties;

type UnrollPhase = "closed" | "open" | "closing";

/**
 * R2035000, R2875002: a bookmark's parchment, open, closed or rolling up: a second click, Escape (which
 * gives the focus back to the bookmark) or a press outside `root` rolls it up.
 */
function useUnroll(motion: LandingMotion): {
  phase: UnrollPhase;
  open: boolean;
  root: RefObject<HTMLDivElement | null>;
  bookmark: RefObject<HTMLButtonElement | null>;
  /** Rolls the scroll up and hands the focus back to its bookmark, as Back does. */
  rollUp: () => void;
  toggle: () => void;
} {
  const [phase, setPhase] = useState<UnrollPhase>("closed");
  const root = useRef<HTMLDivElement>(null);
  const bookmark = useRef<HTMLButtonElement>(null);
  const close = useCallback((): void => {
    setPhase(motion === "reduced" ? "closed" : "closing");
  }, [motion]);
  const rollUp = useCallback((): void => {
    close();
    bookmark.current?.focus();
  }, [close]);

  useEffect(() => {
    if (phase !== "closing") return undefined;
    const timer = window.setTimeout(() => {
      setPhase("closed");
    }, QUESTS_UNROLL_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [phase]);

  useEffect(() => {
    if (phase !== "open") return undefined;
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      close();
      bookmark.current?.focus();
    };
    const onPress = (event: Event): void => {
      if (event.target instanceof Node && root.current?.contains(event.target) === true) return;
      close();
    };
    document.addEventListener("keydown", onKey);
    document.addEventListener("pointerdown", onPress);
    return () => {
      document.removeEventListener("keydown", onKey);
      document.removeEventListener("pointerdown", onPress);
    };
  }, [phase, close]);

  const open = phase === "open";
  const toggle = (): void => {
    if (open) close();
    else setPhase("open");
  };
  return { phase, open, root, bookmark, rollUp, toggle };
}

/** R2035000: the account's quests behind a bookmark on the doors' box, read once on mount (CLAUDE.md rule 7). */
function QuestsBookmark({ token, motion }: { token: string; motion: LandingMotion }): ReactElement | null {
  const { quests, error, reread, replace } = useQuests(token);
  const { phase, open, root, bookmark, rollUp, toggle } = useUnroll(motion);
  const panelId = useId();

  // Nothing held and nothing due (R1304002): nothing to show, as on `/collection`.
  if (quests !== null && quests.quests.length === 0 && quests.nextDueAt === null) return null;
  const held = quests?.quests.length ?? 0;
  // WCAG 2.5.3 (spec 38's axe check): the name holds the count the bubble shows.
  const questsName = held > 0 ? t("Quests, {count} held", { count: formatNumber(held) }) : t("Quests");
  return (
    <div ref={root} className="landing-quests" style={UNROLL_STYLE}>
      {/* R2127000: Back rolls the scroll up, as Escape does; a layer only while it is open, not while it closes. */}
      {open ? <BackLayer onClose={rollUp} /> : null}
      <button
        ref={bookmark}
        type="button"
        className="landing-quests-bookmark"
        data-testid={landingTestid.questsBookmark}
        aria-label={questsName}
        title={t("Quests")}
        aria-expanded={open}
        aria-controls={panelId}
        onClick={toggle}
      >
        <QuestGlyph />
        {held > 0 ? (
          <span className="landing-quests-count" data-testid={landingTestid.questsCount} aria-hidden="true">
            {formatNumber(held)}
          </span>
        ) : null}
      </button>
      <div
        id={panelId}
        className="landing-quests-panel"
        data-testid={landingTestid.questsPanel}
        data-state={phase}
        data-motion={motion}
        hidden={phase === "closed"}
      >
        {phase === "closed" ? null : (
          <QuestsView quests={quests} error={error} onRetry={reread} onArrived={reread} onReplace={replace} />
        )}
      </div>
    </div>
  );
}

/**
 * R2875002: the account's news behind a bookmark beside the quests', read once on mount, its count the
 * entries the server says are unclaimed (CLAUDE.md rule 7). No live entry or no answer: no bookmark (R2875001).
 */
function NewsBookmark({ token, motion }: { token: string; motion: LandingMotion }): ReactElement | null {
  const { news, claim, claimAll } = useNews(token);
  const { phase, open, root, bookmark, rollUp, toggle } = useUnroll(motion);
  const panelId = useId();

  if (news === null || news.length === 0) return null;
  const unclaimed = news.filter((entry) => !entry.claimed).length;
  // WCAG 2.5.3 (spec 38's axe check): the name holds the count the bubble shows.
  const newsName = unclaimed > 0 ? t("News, {count} to claim", { count: formatNumber(unclaimed) }) : t("News");
  return (
    <div ref={root} className="landing-news" style={UNROLL_STYLE}>
      {/* R2127000: Back rolls the scroll up, as Escape does; a layer only while it is open, not while it closes. */}
      {open ? <BackLayer onClose={rollUp} /> : null}
      <button
        ref={bookmark}
        type="button"
        className="landing-news-bookmark"
        data-testid={landingTestid.newsBookmark}
        aria-label={newsName}
        title={t("News")}
        aria-expanded={open}
        aria-controls={panelId}
        onClick={toggle}
      >
        <NewsGlyph />
        {unclaimed > 0 ? (
          <span className="landing-news-count" data-testid={landingTestid.newsCount} aria-hidden="true">
            {formatNumber(unclaimed)}
          </span>
        ) : null}
      </button>
      <div
        id={panelId}
        className="landing-news-panel"
        data-testid={landingTestid.newsPanel}
        data-state={phase}
        data-motion={motion}
        hidden={phase === "closed"}
      >
        {phase === "closed" ? null : <NewsList news={news} onClaim={claim} onClaimAll={claimAll} />}
      </div>
    </div>
  );
}

/** R10420005: what a visitor may do with no account, and what one is for. */
function VisitorLine(): ReactElement {
  const signUp = loginPath({ mode: "signUp" });
  return (
    <div className="landing-visitor" data-testid={landingTestid.visitor}>
      <p>{t("Play right away, no account needed. Make an account to make progress and earn skins.")}</p>
      <a className="landing-cta landing-cta--secondary" href={signUp} data-testid={landingTestid.makeAccount} onClick={followInApp(signUp)}>
        {t("Make an account")}
      </a>
    </div>
  );
}

function Actions({ economyToken, motion, visitor }: { economyToken: string | null; motion: LandingMotion; visitor: boolean }): ReactElement {
  // #1577, R1578000: the three doors. Play leads to the Play hub, which holds every way to play,
  // online first.
  return (
    <nav className="landing-ctas" aria-label={t("Play")}>
      <a
        className="landing-cta landing-cta--primary"
        href={paths.play}
        data-testid={landingTestid.play}
        onClick={followInApp(paths.play)}
      >
        {t("Play")}
      </a>
      <div className="landing-ctas-secondary">
        <a
          className="landing-cta landing-cta--secondary"
          href={paths.collection}
          data-testid={landingTestid.collection}
          onClick={followInApp(paths.collection)}
        >
          {t("Collection")}
        </a>
        <a
          className="landing-cta landing-cta--secondary"
          href={paths.shop}
          data-testid={landingTestid.shop}
          onClick={followInApp(paths.shop)}
        >
          {t("Shop")}
        </a>
      </div>
      {visitor ? <VisitorLine /> : null}
      {DEV_ONLY ? (
        // Production has no hotseat route; it boots from this full page load's query.
        <a
          className="landing-dev-link"
          href={`${paths.hotseat}?seed=42&a=first20&b=first20`}
          data-testid={landingTestid.hotseat}
        >
          {t("Hotseat: both seats on this device")}
        </a>
      ) : null}
      {economyToken === null ? null : <QuestsBookmark token={economyToken} motion={motion} />}
      {economyToken === null ? null : <NewsBookmark token={economyToken} motion={motion} />}
    </nav>
  );
}

// The page

/**
 * R639: right after the fan turns back on, a change at least this long yet shorter than a full interval is
 * the shared clock's catch-up redraw, not a tick (a real-timer tick lands faster than this). Stepping on
 * the catch-up would rotate the card under the pointer.
 */
const RESUME_CATCHUP_MIN_MS = 100;

export type LandingRouteProps = {
  /** R374: where the fan's deal draws its randomness; a seeded source in tests. */
  random?: RandomSource;
  /** R2035000: whether the economy is live, for the quests bookmark and the news' (R2875002). */
  economyLive?: boolean;
  /** R9365000: whether ownership decides which card back the fan wears (`FULL_ART_GATED`, R1310004). */
  cosmeticsGated?: boolean;
};

export default function LandingRoute({
  random = Math.random,
  economyLive = ECONOMY_LIVE,
  cosmeticsGated = FULL_ART_GATED,
}: LandingRouteProps = {}): ReactElement {
  const account = useAccount();
  // R634: the first screen most visits see keeps an active account's settings level with this device's.
  useSettingsAccountSync(account);
  // R9366000: the fan wears the account's card picks and stamps, which live on the account.
  useCardPicksAccountSync(account);
  useProficiencyAccountSync(account);
  // R767, R3730006: a sign-in lands here, so a link kept through it opens its lobby once the account is active.
  useKeptLinkOpensLobby(account);
  const visitor = accountState(account) === "anonymous";
  const guests = useGuestPlay(visitor);
  const shell = useMenuShell();
  const motion = useMotion();
  const activeToken = account.kind === "ready" && account.me.profile.status === "active" ? account.token : null;
  // R2035000, R2875002: GET /api/quests and GET /api/news answer an active account alone.
  const economyToken = economyLive ? activeToken : null;
  // R9366000: never waited for: unread draws the fan as a visitor's and holds an equipped full-art card to its text.
  const owned = useFanOwnership(activeToken, cosmeticsGated);
  const holdsAccount =
    activeToken !== null || ((account.kind === "loading" || account.kind === "error") && readSession() !== null);
  // R374 deals once per mount; R639 uses all shipped cards after enough games; R704 rotates that pool.
  // R1017002: from the cards that print whole on a fan card, a hero's full-art card favored.
  const fullPool = usePlayerStats().games >= ROTATION_MIN_GAMES;
  const { fullArt } = useCardSettings();
  // The cards' faces are worked out by the module (jackioh-shared), which this engine-free screen need not wait
  // for (#778): the fan is dealt once it is in.
  const engine = useEngineLoad();
  const engineReady = engine.ready;
  // R9961000: one roll a visit, drawn only where the device has finished Battlegrounds games and the mode is not
  // known to be off, so nobody else's deal draws from `random` differently.
  const battlegroundsOpen = useBattlegroundsOpen();
  const [wantsBattlegrounds] = useState(() => {
    const games = readBattlegroundsGames();
    return games > 0 && battlegroundsOpenNow() !== false && random() < battlegroundsShare(games, readPlayerStats().games);
  });
  const [bg, setBg] = useState<BgFan | null>(null);
  const [gaveUp, setGaveUp] = useState(false);
  // "wait" while the roll asked for Battlegrounds and its code or the server's answer is still to come.
  const kind: Hand["kind"] | "wait" =
    !wantsBattlegrounds || battlegroundsOpen === false || gaveUp
      ? "cards"
      : battlegroundsOpen === true && bg !== null
        ? "battlegrounds"
        : "wait";
  // #4511: the deal samples the raw pool, checking only the cards it draws, not every card's faces.
  const deal = (): Hand | null => {
    if (!engineReady || kind === "wait") return null;
    if (kind === "battlegrounds" && bg !== null) return { kind, faces: bg.dealBgFan(random) };
    const printsWords = fanPrintsWords(owned, holdsAccount, fullArt);
    return {
      kind: "cards",
      faces:
        readPlayerStats().games >= ROTATION_MIN_GAMES
          ? dealLandingFan(random, shippedPool(), favoringFullArt(featureWeight, fullArt), fullArt, printsWords)
          : dealLandingFan(random, corePool(), favoringFullArt(EVEN, fullArt), fullArt, printsWords),
    };
  };
  const [hand, setHand] = useState<Hand | null>(deal);
  // The mode closing under a Battlegrounds hand deals the card game's in its place.
  const redeal = hand === null ? engineReady && kind !== "wait" : hand.kind === "battlegrounds" && kind === "cards";
  if (redeal) setHand(deal());
  const fanDealt = hand !== null;
  const [open, setOpen] = useState<CardDef | null>(null);
  const [held, setHeld] = useState(false);
  const [sheetOpen, setSheetOpen] = useState(false);
  const nextSlot = useRef(0);

  // R9961000: the one place Battlegrounds' code is asked for. A signed-out visitor's page has not heard whether the
  // mode is open, so it asks; a failed download or read, or a no, leaves the card game's hand.
  useEffect(() => {
    if (!wantsBattlegrounds) return undefined;
    const request = new AbortController();
    import("../battlegrounds/landingFan.ts")
      .then(async (module) => {
        if (request.signal.aborted) return;
        setBg(module);
        await module.askUnlessKnown(request.signal);
      })
      .catch(() => {
        if (!request.signal.aborted) setGaveUp(true);
      });
    return () => {
      request.abort();
    };
  }, [wantsBattlegrounds]);
  const waiting = kind === "wait";
  useEffect(() => {
    if (!waiting) return undefined;
    const timer = window.setTimeout(() => {
      setGaveUp(true);
    }, BATTLEGROUNDS_FAN_WAIT_MS);
    return () => {
      window.clearTimeout(timer);
    };
  }, [waiting]);

  // R639/R704 rotate left to right on the shared visible-tab clock (R6516000/R3205000), which holds
  // the fan still while read, hidden, or under reduced motion. Turning back on redraws at once, catching up
  // the time the clock stood still; that catch-up is longer than a real-timer tick yet shorter than a full
  // interval, and stepping on it would rotate the card under the pointer, so the first change after turning
  // back on steps nothing in that window (a tab-show redraw while on still steps, per R6516000).
  const on = motion === "full" && open === null && !sheetOpen && !held && fanDealt;
  const now = useVisibleNow(ROTATION_INTERVAL_MS, on);
  const prev = useRef(now);
  const wasOn = useRef(on);
  const resumed = useRef(false);
  useEffect(() => {
    if (!wasOn.current && on) resumed.current = true;
    wasOn.current = on;
    if (prev.current === now) return;
    const elapsed = now - prev.current;
    prev.current = now;
    if (resumed.current) {
      resumed.current = false;
      if (elapsed >= RESUME_CATCHUP_MIN_MS && elapsed < ROTATION_INTERVAL_MS) return;
    }
    const at = nextSlot.current;
    nextSlot.current += 1;
    const printsWords = fanPrintsWords(owned, holdsAccount, fullArt);
    setHand((current) => {
      if (current === null) return current;
      if (current.kind === "battlegrounds") {
        return bg === null ? current : { kind: current.kind, faces: bg.rotateBgFan(current.faces, at, random) };
      }
      return {
        kind: current.kind,
        faces: fullPool
          ? rotateFan(current.faces, at, random, shippedPool(), favoringFullArt(featureWeight, fullArt), fullArt, printsWords)
          : rotateFan(current.faces, at, random, corePool(), favoringFullArt(EVEN, fullArt), fullArt, printsWords),
      };
    });
  }, [now, on, fullPool, fullArt, random, owned, holdsAccount, bg]);

  return (
    <div
      className="landing tavern"
      data-testid={landingTestid.root}
      data-motion={motion}
      data-account={accountState(account)}
    >
      <section className="landing-hero" aria-labelledby="landing-title">
        <Backdrop />

        <header className="landing-topbar">
          {/* The gear beside the account pill, as every other screen keeps it top right: mute,
              volume and reduced motion are reachable from the first screen too. A signed-in
              account's Jlore pill leads the language button and the gear, as in every top bar. */}
          <div className="landing-corner">
            {/* R3156000, R7327000: a dev account's door to the Dev tools: the shell's one. */}
            {shell?.dev}
            <Corner account={account} />
            <JlorePill />
            {/* R3729002: the inbox's bell, for a signed-in account, after the pill. */}
            <InboxBell />
            <LanguageButton placement="nav" />
            <SettingsButton placement="nav" />
          </div>
        </header>

        {/* R3728002: the shell's status row, the live game or the queue search. */}
        {shell === null ? null : <div className="landing-banners">{shell.status}</div>}

        <div className="landing-hero-inner">
          <div className="landing-title-block">
            <h1 id="landing-title" className="landing-wordmark">
              JackiOh
            </h1>
          </div>

          {engine.failed ? (
            <EngineFailedNotice retry={engine.retry} />
          ) : (
            <CardFan
              hand={hand}
              bg={bg}
              onOpen={setOpen}
              onHold={setHeld}
              onSheet={setSheetOpen}
              backToken={activeToken}
              cosmeticsGated={cosmeticsGated}
              owned={owned}
            />
          )}

          <Actions economyToken={economyToken} motion={motion} visitor={visitor && guests} />
        </div>
      </section>

      {/* R1584000: the stats and the footer are one screen below the hero, when there are stats. */}
      <div className="landing-floor">
        <PlayerStatsCard reduced={motion === "reduced"} random={random} />

        {/* R9366000: the detail view wears what its fan card wears. */}
        {open === null ? null : (
          <FanCopy key={open.id} defId={open.id} owned={owned}>
            <Suspense fallback={null}>
              <CardDetailDialog
                def={open}
                onClose={() => {
                  setOpen(null);
                }}
              />
            </Suspense>
          </FanCopy>
        )}

        <SiteFooter />
      </div>
    </div>
  );
}
