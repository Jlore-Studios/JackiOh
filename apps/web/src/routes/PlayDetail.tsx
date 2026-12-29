// What a way to play is, said once (#9987, R9987000): the picked card's art, its few words, its facts and one button, in
// a panel beside the cards on a wide window, and in the sheet a tap opens on a narrow one. The words are
// `playModes.ts`'s; nothing here decides anything (CLAUDE.md rule 7).

import { useEffect, useId, useState, useSyncExternalStore, type ReactElement } from "react";

import type { CardType } from "@jackioh/shared";

import { upTo } from "../breakpoints.ts";
import { CardArt } from "../cards/art/CardArt.tsx";
import { loadSceneData, sceneDataReady } from "../cards/art/sceneLoader.ts";
import { friendsOnlineWord } from "../game/countWords.ts";
import { Dialog } from "../game/Dialog.tsx";
import { queryList, subscribeTo } from "../game/mediaQuery.ts";
import { t } from "../i18n/i18n.ts";
import type { OwnRankResponse, QueueMode } from "../net/api.ts";
import { navigate } from "../net/navigate.ts";
import { waitWords } from "../net/queueReadout.ts";
import { cachedFriends, getFriends, type FriendsList } from "../net/social.ts";
import { rankCaption } from "../rank/rank.ts";
import RankCrest from "../rank/RankCrest.tsx";
import { followInApp } from "./nav.tsx";
import type { PlayCard, PlayCardId } from "./playModes.ts";
import { playCardRankTestid, playTestid, playWaitTestid } from "./playTestids.ts";

/** The card whose art stands for a way to play. `playModes.test.ts` holds each to the catalog. */
export const PLAY_ART: Readonly<Record<PlayCardId, { defId: string; name: string; type: CardType }>> = {
  bo1: { defId: "vainglorious-213", name: "Ranked Lobby", type: "Field Spell" },
  bo3: { defId: "vainglorious-091", name: "Coronation", type: "Spell" },
  random: { defId: "stinkyscape-154", name: "Dice of Doom", type: "Spell" },
  battlegrounds: { defId: "vainglorious-069", name: "Yates", type: "Unit" },
  daily: { defId: "classicplus-029", name: "Portal to the Past", type: "Spell" },
  lobby: { defId: "core-098", name: "Heroic Power", type: "Field Spell" },
  challenge: { defId: "meditative-096", name: "Meditative Journey", type: "Spell" },
  practice: { defId: "core-096", name: "My Pawn", type: "Trap" },
  dungeon: { defId: "stinkyscapeplus-082", name: "Endless Expedition", type: "Spell" },
  assault: { defId: "meditative-008", name: "Reach the Summit", type: "Spell" },
  puzzles: { defId: "puzzlebox-016", name: "The Puzzle Box", type: "Unit" },
  tutorial: { defId: "core-099", name: "Craft a Card", type: "Spell" },
};

/** Under this the cards take the whole width, so a tap opens the details; asked as its own query, so a host that answers none is wide. */
const NARROW = upTo("medium");

function isWide(): boolean {
  return queryList(NARROW)?.matches !== true;
}

function subscribeToWidth(onChange: () => void): () => void {
  return subscribeTo(NARROW, onChange);
}

/** R9987000: whether the hub has room for the panel beside its cards. */
export function useWideHub(): boolean {
  return useSyncExternalStore(subscribeToWidth, isWide, () => true);
}

/** The friends a challenge can reach now: online, and not in a game. */
function onlineCount(list: FriendsList): number {
  return list.friends.filter((friend) => friend.status === "online").length;
}

/** Challenge a friend's line: how many are online, read when the panel shows it, and `fallback` until that answers. */
function FriendsOnline({ fallback }: { fallback: string | null }): ReactElement {
  const [count, setCount] = useState<number | null>(() => {
    const kept = cachedFriends();
    return kept === undefined ? null : onlineCount(kept);
  });
  useEffect(() => {
    let shown = true;
    getFriends().then(
      (list) => {
        if (shown) setCount(onlineCount(list));
      },
      () => undefined,
    );
    return () => {
      shown = false;
    };
  }, []);
  return <>{count === null ? fallback : friendsOnlineWord(count)}</>;
}

/** An Online card's rank and wait, as the reads answered; null where one has not. */
export type PlayStanding = { mode: QueueMode; rank: OwnRankResponse | null; wait: number | null } | null;

/**
 * Whether the tables a card's art is drawn from are in (#4222). A visitor's hub stands outside `EngineGate` (R1578000), and
 * art drawn before them throws and takes the whole screen down (#10196). The hub needs no engine, so this waits for the
 * tables alone, not `useEngineReady`; a load that fails leaves the art's window empty.
 */
function useSceneTables(): boolean {
  const [ready, setReady] = useState(sceneDataReady);
  useEffect(() => {
    if (ready) return undefined;
    let shown = true;
    loadSceneData().then(
      () => {
        if (shown) setReady(true);
      },
      () => undefined,
    );
    return () => {
      shown = false;
    };
  }, [ready]);
  return ready;
}

function PlayArt({ id }: { id: PlayCardId }): ReactElement {
  const ready = useSceneTables();
  return (
    <span className="play-detail__art" data-art={PLAY_ART[id].defId}>
      {ready ? <CardArt key={id} {...PLAY_ART[id]} tags={[]} radiant={false} shape="full" /> : null}
    </span>
  );
}

/** The card's words and facts: a list of name and value, never a pill that looks like a button. */
export function PlayAbout({ card, standing }: { card: PlayCard; standing: PlayStanding }): ReactElement {
  const rows: { field: string; label: string; value: ReactElement | string; testid?: string }[] = [];
  if (card.time !== null) rows.push({ field: "time", label: t("Time"), value: card.time });
  if (card.needs !== null) rows.push({ field: "needs", label: t("Bring"), value: card.needs });
  if (standing !== null && standing.rank !== null) {
    rows.push({
      field: "rank",
      label: t("Rank"),
      value: (
        <>
          <RankCrest rank={standing.rank.rank} size="small" /> {rankCaption(standing.rank.rank)}
        </>
      ),
      testid: playCardRankTestid(standing.mode),
    });
  }
  if (standing !== null && standing.wait !== null) {
    rows.push({ field: "wait", label: t("Wait"), value: waitWords(standing.wait), testid: playWaitTestid(standing.mode) });
  }
  return (
    <>
      {card.line === null ? null : (
        <p className="play-detail__line">{card.id === "challenge" ? <FriendsOnline fallback={card.line} /> : card.line}</p>
      )}
      {rows.length === 0 ? null : (
        <dl className="play-detail__facts">
          {rows.map(({ field, label, value, testid }) => (
            <div key={field} className="play-detail__fact" data-field={field}>
              <dt>{label}</dt>
              <dd data-testid={testid}>{value}</dd>
            </div>
          ))}
        </dl>
      )}
    </>
  );
}

/** The panel beside the cards. `onGo` does a queue's or the lobby's action; a link card's button is a link. */
export function PlayDetail({
  id,
  card,
  standing,
  locked,
  onGo,
}: {
  id: string;
  card: PlayCard;
  standing: PlayStanding;
  locked: boolean;
  onGo: () => void;
}): ReactElement {
  const titleId = useId();
  const { action } = card;
  return (
    <section id={id} className="play-detail" data-testid={playTestid.detail} data-card={card.id} aria-labelledby={titleId}>
      <PlayArt id={card.id} />
      <div className="play-detail__body">
        <div className="play-detail__about" aria-live="polite">
          <h2 id={titleId} className="play-detail__name">
            {card.name}
          </h2>
          <PlayAbout card={card} standing={standing} />
        </div>
        {action.kind === "link" ? (
          <a className="button-primary" href={action.href} data-testid={playTestid.detailGo} onClick={followInApp(action.href)}>
            {card.go}
          </a>
        ) : (
          <button type="button" className="button-primary" data-testid={playTestid.detailGo} aria-haspopup="dialog" disabled={locked} onClick={onGo}>
            {card.go}
          </button>
        )}
      </div>
    </section>
  );
}

/**
 * The same on a narrow window, for a card that is a link: an Online card's and the lobby's own dialogs open at once. The
 * route draws it beside the hub's scrolling region, never in it, where the shell's bar would cover its button.
 */
export function PlayDetailSheet({ card, onClose }: { card: PlayCard | null; onClose: () => void }): ReactElement | null {
  const wide = useWideHub();
  if (wide || card === null || card.action.kind !== "link") return null;
  const { href } = card.action;
  return (
    <Dialog
      role="dialog"
      sheet
      title={card.name}
      testid={playTestid.detail}
      className="play-detail-sheet"
      data={{ "data-card": card.id }}
      header={<PlayArt id={card.id} />}
      onClose={onClose}
      actions={[
        {
          label: card.go,
          kind: "primary",
          testid: playTestid.detailGo,
          onClick: () => {
            navigate(href);
          },
        },
      ]}
    >
      <PlayAbout card={card} standing={null} />
    </Dialog>
  );
}
