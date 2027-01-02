// `/puzzles` (#8360, #8351): the three sub-modes, the difficulty Infinite opens on, and the player's own numbers; and
// where Battlegrounds is open its puzzles beside the card game's (R9974001).

import { useState, type ReactElement } from "react";

import { RUSH_STRIKES } from "@jackioh/server-config";

import { formatNumber, t, together, useLocale } from "../i18n/i18n.ts";
import { navigate, paths } from "../net/navigate.ts";
import { getDailyPuzzles, getOwnPuzzles, type DailyPuzzleState, type Puzzler } from "../net/puzzles.ts";
import { readStoredJson, setStored } from "../net/storage.ts";
import { Plaque } from "../plaque/Plaque.tsx";
import { ResetTag } from "../plaque/ResetTag.tsx";
import { BackLink } from "../routes/nav.tsx";
import { PICKED_TIERS, PUZZLE_GAME_KEY, type PickedTier, type PuzzleGame } from "./config.ts";
import { heldLine, OWN_STAND_IN } from "./held.ts";
import { SignInFirst } from "./SignInFirst.tsx";
import { bgSource, puzzlePath, type OwnNumbers } from "./sources.ts";
import { puzzlesTestid } from "./testids.ts";
import { storedTier, TierPicker } from "./TierPicker.tsx";
import { useRead, type Read } from "./useRead.ts";
import { streakLine } from "./words.ts";

/** `held`: the line's numbers are not here yet, so it keeps its room unseen (R9218000). `mark`: what the line says, for the tests. */
type HubCard = { testid: string; name: string; line: string | null; held?: boolean; mark?: string; resets?: boolean; href: string };

function CardButton({ card }: { card: HubCard }): ReactElement {
  const { href, held = false } = card;
  return (
    <Plaque
      name={card.name}
      className="puzzles-card"
      data-testid={card.testid}
      data-route={href}
      onClick={() => navigate(href)}
      end={card.resets === true ? <ResetTag period="day" /> : null}
    >
      {card.line === null ? null : (
        <span {...heldLine(held, "plaque__line")} data-testid={held ? undefined : card.mark}>
          {card.line}
        </span>
      )}
    </Plaque>
  );
}

function Card({ card }: { card: HubCard }): ReactElement {
  return (
    <li>
      <CardButton card={card} />
    </li>
  );
}

/** R9974001: one game's half of the hub's head, pressed for its modes below. A guest has no numbers, so it names the game alone. */
type Side = { game: PuzzleGame; name: string; own: Read<OwnNumbers>; daily: Read<DailyMarks> };
type DailyMarks = { puzzles: readonly { state: DailyPuzzleState }[] };

/** The day's marks: how many of its puzzles are solved. */
function marksLine(daily: Read<DailyMarks>): string {
  const slots = daily.kind === "ready" ? daily.value.puzzles : null;
  const solved = slots?.filter((slot) => slot.state === "solved").length ?? 0;
  return t("{solved} of {total} solved", { solved: formatNumber(solved), total: formatNumber(slots?.length ?? PICKED_TIERS.length) });
}

function SideButton({ side, who, chosen, onPick }: { side: Side; who: Puzzler; chosen: boolean; onPick: () => void }): ReactElement {
  const { game, name, own, daily } = side;
  const numbers = own.kind === "ready" ? own.value : OWN_STAND_IN;
  return (
    <button type="button" className="button-secondary button-toggle puzzles-side" aria-pressed={chosen} data-testid={puzzlesTestid.side(game)} onClick={onPick}>
      <strong>{name}</strong>
      {who === "guest" ? null : (
        <>
          <span {...heldLine(own.kind !== "ready")}>{t("Rating {rating}", { rating: formatNumber(numbers.rating) })}</span>
          <span {...heldLine(own.kind !== "ready")}>{streakLine(numbers.streak)}</span>
          <span {...heldLine(daily.kind !== "ready")}>{t("Today: {marks}", { marks: marksLine(daily) })}</span>
        </>
      )}
    </button>
  );
}

function storedGame(): PuzzleGame {
  return readStoredJson<PuzzleGame>(PUZZLE_GAME_KEY, (parsed) => (parsed.game === "battlegrounds" ? "battlegrounds" : "cards"), () => "cards");
}

/** `battlegrounds`: the mode is open. Until it is known to be, the hub is the card game's alone. `named`: whose side the
 *  address asks for, the card game's being no ask, so the side last pressed opens. */
export function Hub({ who, battlegrounds, named = "cards" }: { who: Puzzler; battlegrounds: boolean; named?: PuzzleGame }): ReactElement {
  useLocale();
  const [tier, setTier] = useState<PickedTier>(storedTier);
  const [picked, setPicked] = useState<PuzzleGame>(() => (named === "cards" ? storedGame() : named));
  const game = battlegrounds ? picked : "cards";
  const own = useRead(who === "account" ? "own" : null, getOwnPuzzles);
  const daily = useRead(`daily ${who}`, () => getDailyPuzzles(who, null));
  const ownBg = useRead(battlegrounds && who === "account" ? "own" : null, bgSource.own);
  const dailyBg = useRead(battlegrounds && who === "account" ? "daily" : null, () => bgSource.daily(who, null));
  const sides: Side[] = [
    { game: "cards", name: t("Card game"), own, daily },
    { game: "battlegrounds", name: t("Battlegrounds"), own: ownBg, daily: dailyBg },
  ];
  const shown = game === "cards" ? { own, daily } : { own: ownBg, daily: dailyBg };
  // R9218000: an account's lines are drawn before their numbers are. A guest has none, and a guest's `own` is never read.
  const numbers = own.kind === "ready" ? own.value : OWN_STAND_IN;
  const ownHeld = own.kind !== "ready";
  const rating = shown.own.kind === "ready" ? shown.own.value.rating : OWN_STAND_IN.rating;
  const infinite: HubCard = {
    testid: puzzlesTestid.infinite,
    name: t("Infinite"),
    line: who === "guest" ? null : t("Your rating: {rating}", { rating: formatNumber(rating) }),
    held: shown.own.kind !== "ready",
    mark: puzzlesTestid.rating,
    href: puzzlePath(paths.puzzlesInfinite, game, { tier }),
  };
  const today: HubCard = {
    testid: puzzlesTestid.daily,
    name: t("Daily puzzle"),
    line: who === "guest" ? null : marksLine(shown.daily),
    held: shown.daily.kind !== "ready",
    resets: true,
    href: puzzlePath(paths.puzzlesDaily, game, {}),
  };
  const rush: HubCard = {
    testid: puzzlesTestid.rush,
    name: t("Puzzle Rush"),
    line: t("{strikes} strikes and it ends", { strikes: formatNumber(RUSH_STRIKES) }),
    href: paths.puzzlesRush,
  };
  const modes = game === "cards" ? [infinite, rush, today] : [infinite, today];
  const hallSolved = shown.own.kind === "ready" ? shown.own.value.hallSolved : OWN_STAND_IN.hallSolved;
  const hall: HubCard = {
    testid: puzzlesTestid.hall,
    name: t("Puzzle hall of fame"),
    line: who === "guest" ? null : t("Solved: {score}", { score: formatNumber(hallSolved) }),
    held: shown.own.kind !== "ready",
    href: puzzlePath(paths.puzzlesHall, game, {}),
  };
  const leaderboards: HubCard = { testid: puzzlesTestid.leaderboards, name: t("Leaderboards"), line: null, href: paths.puzzlesLeaderboards };
  const more = game === "cards" ? [hall, leaderboards] : [hall];
  return (
    <div className="app-shell tavern puzzles-screen one-screen" data-testid={puzzlesTestid.hub}>
      <BackLink to={paths.play} title={t("Puzzles")} />
      <section className="panel puzzles-panel one-screen__frame">
        <div className="one-screen__body one-screen__stack">
          {who === "guest" ? <SignInFirst why={together("{signIn} to keep a puzzle rating.", "Sign in")} /> : null}
          {battlegrounds ? (
            <div className="puzzles-sides" role="group" aria-label={t("Mode")}>
              {sides.map((side) => (
                <SideButton
                  key={side.game}
                  side={side}
                  who={who}
                  chosen={side.game === game}
                  onPick={() => {
                    setStored(PUZZLE_GAME_KEY, JSON.stringify({ game: side.game }));
                    setPicked(side.game);
                    // The address asked for one side only, or Back from a puzzle would bring that one again.
                    if (named !== "cards") navigate(paths.puzzles, { replace: true });
                  }}
                />
              ))}
            </div>
          ) : who === "guest" ? null : (
            <p {...heldLine(ownHeld, "puzzles-own")}>
              <span data-testid={ownHeld ? undefined : puzzlesTestid.streak}>{streakLine(numbers.streak)}</span>
            </p>
          )}
          <ul className="puzzles-cards puzzles-cards--hub">
            {modes.map((card) =>
              card.testid === puzzlesTestid.infinite ? (
                <li key={card.testid} className="puzzles-tier-item">
                  <CardButton card={card} />
                  <TierPicker tier={tier} onPick={setTier} />
                </li>
              ) : (
                <Card key={card.testid} card={card} />
              ),
            )}
          </ul>
          <ul className="puzzles-cards">
            {more.map((card) => (
              <Card key={card.testid} card={card} />
            ))}
          </ul>
        </div>
      </section>
    </div>
  );
}
