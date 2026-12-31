// The Play hub (#3729, R3729000, R9987000, SPEC §9.5): every way to play as a plaque with its name, in one of three
// groups. The one picked is said once, in the panel beside them (`PlayDetail.tsx`): what it is, how long a game takes
// and what it needs. Pressing a plaque picks it, and pressing the picked one again does what the panel's button does;
// on a window with no room for the panel a tap opens the same details over the hub. The words are `playModes.ts`'s; a
// card decides nothing (CLAUDE.md rule 7): the server matches and the engine plays.

import { useEffect, useId, useState, type ReactElement } from "react";

import { DailyBadge } from "../daily/DailyBadge.tsx";
import { t } from "../i18n/i18n.ts";
import { ladderOfMode, type Ladder, type OwnRankResponse, type PopulationResponse, type QueueMode } from "../net/api.ts";
import { SOLO_ANCHOR, navigate, paths } from "../net/navigate.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { ResetTag } from "../plaque/ResetTag.tsx";
import { followInApp } from "./nav.tsx";
import { PlayDetail, useWideHub, type PlayStanding } from "./PlayDetail.tsx";
import { PLAY_GROUPS, groupLabel, type PlayCard, type PlayCardId, type PlayGroup } from "./playModes.ts";
import { playGroupTestid, playTestid } from "./playTestids.ts";

export type PlayHubProps = {
  cards: readonly PlayCard[];
  /** The mode the player used last, which carries a mark; none for a player who has not picked one. */
  lastMode: QueueMode | null;
  /** Both ladders' ranks, as the reads answered; null where one has not (or cannot be read). */
  ranks: Readonly<Record<Ladder, OwnRankResponse | null>>;
  expectedWait: PopulationResponse["expectedWaitSeconds"] | undefined;
  /** #3727: the daily games waiting on the player. */
  dailyWaiting: number;
  /** A wait or a pairing in hand: what would start another game waits. */
  locked: boolean;
  onPick(mode: QueueMode): void;
  onLobby(): void;
  onCasual(): void;
  /** R9987000: a link card pressed with no panel to say what it is: the route opens `PlayDetailSheet` over the hub. */
  onDetails(card: PlayCard): void;
};

const ICON_PROPS = { viewBox: "0 0 32 32", "aria-hidden": true, className: "plaque__icon" } as const;

/** One emblem a card wears. */
function CardIcon({ id }: { id: PlayCardId }): ReactElement {
  switch (id) {
    case "casual":
      return (
        <svg {...ICON_PROPS}>
          <path d="M5 14c0-5 5-9 11-9s11 4 11 9-5 9-11 9c-1.4 0-2.7-.2-4-.6L6 26l1.2-5.2C5.8 19 5 16.6 5 14z" />
          <path d="M11 14c1.5 3 8.5 3 10 0" className="plaque__pip" />
        </svg>
      );
    case "bo1":
      return (
        <svg {...ICON_PROPS}>
          <path d="M22 4h6v6L14 24l-6-6z" />
          <path d="M9 19l4 4-3 3-1.5-1.5L5 28l-1-1 3.5-3.5L6 22z" />
        </svg>
      );
    case "bo3":
      return (
        <svg {...ICON_PROPS}>
          <path d="M4 7l6-2 6 2v6c0 4-2.6 6.7-6 8-3.4-1.3-6-4-6-8z" />
          <path d="M16 11l6-2 6 2v6c0 4-2.6 6.7-6 8-3.4-1.3-6-4-6-8z" />
          <path d="M10 15l6-2 6 2v6c0 4-2.6 6.7-6 8-3.4-1.3-6-4-6-8z" />
        </svg>
      );
    case "random":
      return (
        <svg {...ICON_PROPS}>
          <rect x="5" y="5" width="22" height="22" rx="5" />
          <circle cx="11" cy="11" r="2" className="plaque__pip" />
          <circle cx="16" cy="16" r="2" className="plaque__pip" />
          <circle cx="21" cy="21" r="2" className="plaque__pip" />
        </svg>
      );
    case "battlegrounds":
      return (
        <svg {...ICON_PROPS}>
          <circle cx="16" cy="16" r="11" />
          <path d="M16 9l2.1 4.6 5 .5-3.8 3.3 1.1 4.9-4.4-2.6-4.4 2.6 1.1-4.9-3.8-3.3 5-.5z" />
        </svg>
      );
    case "jlards":
      return (
        <svg {...ICON_PROPS}>
          <path d="M5 13V8a2 2 0 0 1 2-2h18a2 2 0 0 1 2 2v5a3.6 3.6 0 0 1-7.3 0 3.6 3.6 0 0 1-7.4 0A3.6 3.6 0 0 1 5 13z" />
          <path d="M7 17v10h18V17" />
          <circle cx="16" cy="22" r="2.4" className="plaque__pip" />
        </svg>
      );
    case "daily":
      return (
        <svg {...ICON_PROPS}>
          <rect x="4" y="7" width="24" height="21" rx="3" />
          <path d="M4 13h24M10 4v6M22 4v6" />
          <circle cx="16" cy="20" r="2" className="plaque__pip" />
        </svg>
      );
    case "lobby":
      return (
        <svg {...ICON_PROPS}>
          <path d="M6 28V6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v22z" />
          <path d="M3 28h26" />
          <circle cx="19" cy="17" r="1.6" className="plaque__pip" />
        </svg>
      );
    case "challenge":
      return (
        <svg {...ICON_PROPS}>
          <path d="M6 5l12 12M26 5L14 17" />
          <path d="M16 16l-3 3 6 6 3-3z" />
          <path d="M6 5h5v1.5M26 5h-5v1.5" />
        </svg>
      );
    case "practice":
      return (
        <svg {...ICON_PROPS}>
          <circle cx="16" cy="16" r="11" />
          <circle cx="16" cy="16" r="6" />
          <circle cx="16" cy="16" r="1.8" className="plaque__pip" />
        </svg>
      );
    case "dungeon":
      return (
        <svg {...ICON_PROPS}>
          <path d="M6 28V13a10 10 0 0 1 20 0v15z" />
          <path d="M12 28V16a4 4 0 0 1 8 0v12" />
        </svg>
      );
    case "puzzles":
      return (
        <svg {...ICON_PROPS}>
          <path d="M5 9h7a3.5 3.5 0 1 1 7 0h8v7a3.5 3.5 0 1 0 0 7v5H5v-6a3.5 3.5 0 1 0 0-6z" />
        </svg>
      );
    case "assault":
      return (
        <svg {...ICON_PROPS}>
          <path d="M4 28h24M7 28V13a9 9 0 0 1 18 0v15" />
          <path d="M11 28V16a5 5 0 0 1 10 0v12M16 3v6M12 5l4 4 4-4" />
        </svg>
      );
    case "tutorial":
      return (
        <svg {...ICON_PROPS}>
          <path d="M16 8C13 5.5 8 5 4 6v19c4-1 9-.5 12 2 3-2.5 8-3 12-2V6c-4-1-9-.5-12 2z" />
          <path d="M16 8v19" />
        </svg>
      );
  }
}

function GroupSection({
  group,
  cards,
  children,
}: {
  group: PlayGroup;
  cards: readonly PlayCard[];
  children: (card: PlayCard) => ReactElement;
}): ReactElement {
  const headingId = useId();
  return (
    // #4742: a group's anchor is its name, so `/play#solo` names the Solo group (`navigate.ts`'s `playSoloPath`).
    <section className="play-group" id={group} data-group={group} data-testid={playGroupTestid(group)} aria-labelledby={headingId}>
      <h2 id={headingId} className="play-group__heading">
        {groupLabel(group)}
      </h2>
      <ul className="play-group__cards">
        {cards.map((card) => (
          <li key={card.id}>{children(card)}</li>
        ))}
      </ul>
    </section>
  );
}

export function PlayHub({
  cards,
  lastMode,
  ranks,
  expectedWait,
  dailyWaiting,
  locked,
  onPick,
  onLobby,
  onCasual,
  onDetails,
}: PlayHubProps): ReactElement {
  const wide = useWideHub();
  const detailId = useId();
  // The address is read once, on arrival: practice's Menu names the Solo group, so Practice is the one picked.
  const [picked, setPicked] = useState<PlayCardId | null>(() => (window.location.hash === `#${SOLO_ANCHOR}` ? "practice" : null));

  // #4742, R4742000: arriving at `/play#solo` (practice's and the tutorial's Menu) puts the Solo group in view and
  // the Practice card in focus; a plain `/play` is left as it is.
  useEffect(() => {
    if (window.location.hash !== `#${SOLO_ANCHOR}`) return;
    const solo = document.getElementById(SOLO_ANCHOR);
    if (solo === null) return;
    if (typeof solo.scrollIntoView === "function") solo.scrollIntoView({ block: "start" });
    solo.querySelector<HTMLElement>('[data-card="practice"]')?.focus({ preventScroll: true });
  }, []);

  /** The one the panel shows: the one picked here, else the mode played last, else the first. */
  const shown =
    cards.find((card) => card.id === picked) ??
    cards.find((card) => card.action.kind === "queue" && card.action.mode === lastMode) ??
    cards[0];

  const standingOf = (card: PlayCard): PlayStanding => {
    if (card.action.kind !== "queue") return null;
    const { mode } = card.action;
    return { mode, rank: ranks[ladderOfMode(mode)], wait: expectedWait?.[mode] ?? null };
  };

  const act = (card: PlayCard): void => {
    const { action } = card;
    if (action.kind === "queue") onPick(action.mode);
    else if (action.kind === "lobby") onLobby();
    else if (action.kind === "casual") onCasual();
    else if (wide) navigate(action.href);
    else onDetails(card);
  };

  const press = (card: PlayCard): void => {
    if (wide && card.id !== shown?.id) setPicked(card.id);
    else act(card);
  };

  const draw = (card: PlayCard): ReactElement => {
    const mode = card.action.kind === "queue" ? card.action.mode : null;
    const last = mode !== null && mode === lastMode;
    const current = wide && card.id === shown?.id;
    return (
      <Plaque
        name={card.name}
        icon={<CardIcon id={card.id} />}
        end={
          <>
            {last ? (
              <span className="play-card__last" data-testid={playTestid.lastUsed}>
                {t("Last used")}
              </span>
            ) : null}
            {card.id === "daily" && card.needsAccount !== true ? <DailyBadge count={dailyWaiting} testid={playTestid.dailyBadge} /> : null}
            {card.resets === null ? null : <ResetTag period={card.resets} />}
          </>
        }
        className="play-card"
        data-testid={card.testid}
        data-card={card.id}
        data-mode={mode ?? undefined}
        data-last={last ? "true" : undefined}
        aria-current={current ? "true" : undefined}
        aria-controls={wide ? detailId : undefined}
        aria-haspopup={wide ? undefined : "dialog"}
        disabled={locked && card.action.kind !== "link"}
        onClick={() => {
          press(card);
        }}
      >
        {card.needsAccount === true ? <span className="plaque__line">{t("Needs an account")}</span> : null}
      </Plaque>
    );
  };

  return (
    <div className="play-cards" data-testid={playTestid.hub}>
      <div className="play-list">
        {PLAY_GROUPS.map((group) => {
          const inGroup = cards.filter((card) => card.group === group);
          return inGroup.length === 0 ? null : (
            <GroupSection key={group} group={group} cards={inGroup}>
              {draw}
            </GroupSection>
          );
        })}
        <nav className="play-more" data-testid={playTestid.more} aria-label={t("More ways to play")}>
          <a href={paths.replays} data-testid={playTestid.replays} onClick={followInApp(paths.replays)}>
            {t("Replays")}
          </a>
          <a href={paths.together} data-testid={playTestid.together} onClick={followInApp(paths.together)}>
            {t("Friends")}
          </a>
        </nav>
      </div>
      {wide && shown !== undefined ? (
        <PlayDetail
          id={detailId}
          card={shown}
          standing={standingOf(shown)}
          locked={locked}
          onGo={() => {
            act(shown);
          }}
        />
      ) : null}
    </div>
  );
}
