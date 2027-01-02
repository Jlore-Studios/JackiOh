// The Yours tab of the Battlegrounds statistics (#9263, R9259004): the player's average place, rates, best heroes and last
// ranked games, each with its place, hero, last warband, augments and rating change.

import { useEffect, useRef, useState, type ReactElement } from "react";

import { EmptyState } from "../empty/EmptyState.tsx";
import { LoadFailed } from "../failed/LoadFailed.tsx";
import { patchGamesWord } from "../game/countWords.ts";
import { rowGroup } from "../game/placeWords.ts";
import { formatDateTime, formatNumber, t, useLocale } from "../i18n/i18n.ts";
import { getMyBattlegroundsStats, type BgHistoryGame, type BgMyStatsView } from "../net/battlegrounds.ts";
import { attempt } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { useRead } from "../puzzles/useRead.ts";
import { Skeleton } from "../skeleton/Skeleton.tsx";
import { RatingMove } from "./RatingMove.tsx";
import { HeroPortrait } from "./HeroPortrait.tsx";
import { AugmentIcon } from "./bgIcons.tsx";
import { WarbandRow, rowsOf } from "./Warband.tsx";
import { BEST_HEROES_SHOWN } from "./config.ts";
import { bgContent } from "./content.ts";
import { entryName } from "./face.ts";
import { bgTestid } from "./testids.ts";
import { placeText, rateText } from "./words.ts";

function heroName(id: string): string {
  const hero = bgContent().heroes[id];
  return hero === undefined ? id : entryName(hero);
}

function Total({ total }: Pick<BgMyStatsView, "total">): ReactElement {
  const figures = [
    [t("Average place"), total.averagePlace === null ? "—" : placeText(total.averagePlace)],
    [t("Top 4 rate"), total.top4Rate === null ? "—" : rateText(total.top4Rate)],
    [t("1st place rate"), total.firstRate === null ? "—" : rateText(total.firstRate)],
    [t("Games"), formatNumber(total.games)],
  ] as const;
  return (
    <dl className="bg-yours__total" data-testid={bgTestid.yoursTotal}>
      {figures.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function Heroes({ heroes }: Pick<BgMyStatsView, "heroes">): ReactElement {
  return (
    <section aria-labelledby="bg-yours-heroes">
      <h2 id="bg-yours-heroes">{t("Your best heroes")}</h2>
      <p>{t("Heroes you've played only a few times come last.")}</p>
      <ol className="bg-yours__heroes" data-testid={bgTestid.yoursHeroes}>
        {heroes.slice(0, BEST_HEROES_SHOWN).map(({ hero, games, averagePlace }) => (
          <li key={hero}>
            <HeroPortrait hero={hero} />
            <span className="bg-stats__name">
              {heroName(hero)}
              <span className="bg-stats__more">
                {[...(averagePlace === null ? [] : [t("Average place {place}", { place: placeText(averagePlace) })]), patchGamesWord(games)].join(" · ")}
              </span>
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

function Game({ game }: { game: BgHistoryGame }): ReactElement {
  const { gameId, place, hero, finish, ratingBefore, ratingAfter } = game;
  const key = bgTestid.yoursGame(gameId);
  const rows = rowsOf(finish);
  const augments = finish.augments.map((id) => {
    const augment = bgContent().augments[id];
    return augment === undefined ? { id, name: id } : { id, name: t(augment.name) };
  });
  return (
    <li className="bg-placed" data-testid={key} tabIndex={-1}>
      <span className="bg-placed__place">
        <span className="bg-heard">{t("Place {place}", { place: formatNumber(place) })}</span>
        <span aria-hidden="true">{formatNumber(place)}</span>
      </span>
      <HeroPortrait hero={hero ?? undefined} />
      <div className="bg-placed__who">
        <h3>{hero === null ? t("No hero") : heroName(hero)}</h3>
        <p>
          {formatDateTime(game.endedAt, { dateStyle: "medium", timeStyle: "short" })} · {game.patch}
        </p>
        {ratingBefore !== null && ratingAfter !== null && <RatingMove before={ratingBefore} after={ratingAfter} />}
      </div>
      <div className="bg-placed__band">
        <WarbandRow name={rowGroup("you", "units")} cards={rows.units} of={`${key}-units`} />
        <WarbandRow name={rowGroup("you", "backrow")} cards={rows.backrow} of={`${key}-backrow`} />
        {finish.units.length + finish.backrow.length === 0 && <EmptyState text={t("No warband")} testId={bgTestid.yoursGameNone(gameId)} />}
      </div>
      {augments.length > 0 && (
        <ul className="bg-placed__augments" aria-label={t("Augments")}>
          {augments.map(({ id, name }) => (
            <li key={id}>
              <AugmentIcon id={id} size="sm" />
              <span>{name}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** The newest games, and the older pages asked for under them. */
function Games({ first }: { first: BgMyStatsView }): ReactElement {
  const [older, setOlder] = useState<readonly BgMyStatsView[]>([]);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<ReadFailure | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  const games = [first, ...older].flatMap((page) => page.history);
  const { nextAfter } = older.at(-1) ?? first;
  /** The first game of the page just added, for the keyboard: the button may have gone. */
  const [added, setAdded] = useState<number | null>(null);
  useEffect(() => {
    if (added === null) return;
    const game = list.current?.children[added];
    if (game instanceof HTMLElement) game.focus();
  }, [added]);

  function more(): void {
    setBusy(true);
    setFailure(null);
    attempt(() => getMyBattlegroundsStats(nextAfter))
      .then(
        (page) => {
          if (!live.current) return;
          setOlder((pages) => [...pages, page]);
          setAdded(games.length);
        },
        (cause: unknown) => {
          if (live.current) setFailure(readFailureOf(cause));
        },
      )
      .finally(() => {
        if (live.current) setBusy(false);
      });
  }

  return (
    <section aria-labelledby="bg-yours-games">
      <h2 id="bg-yours-games">{t("Your last games")}</h2>
      <ol ref={list} className="bg-yours__games" data-testid={bgTestid.yoursGames}>
        {games.map((game) => (
          <Game key={game.gameId} game={game} />
        ))}
      </ol>
      {failure !== null ? (
        <LoadFailed compact alert what={t("Your older games didn't load.")} failure={failure} onRetry={more} />
      ) : nextAfter !== null ? (
        <button type="button" className="button-secondary" data-testid={bgTestid.yoursMore} disabled={busy} aria-busy={busy || undefined} onClick={more}>
          {t("Show older games")}
        </button>
      ) : null}
    </section>
  );
}

export default function YourStatistics(): ReactElement {
  useLocale();
  const read = useRead("yours", () => getMyBattlegroundsStats(null));
  if (read.kind === "loading") return <Skeleton variant="panel" label={t("Loading your statistics…")} testId={bgTestid.statsLoading} />;
  if (read.kind === "failed") return <LoadFailed what={t("Your statistics didn't load.")} failure={read.failure} onRetry={read.retry} testId={bgTestid.statsFailed} />;
  const mine = read.value;
  if (mine.total.games === 0) {
    return (
      <EmptyState
        text={t("You haven't finished a ranked game yet. Your places, heroes and last games will be here.")}
        testId={bgTestid.statsEmpty}
        action={{ label: t("Find a match"), to: paths.battlegrounds }}
      />
    );
  }
  return (
    <div className="bg-yours" data-testid={bgTestid.yours}>
      <Total total={mine.total} />
      <Heroes heroes={mine.heroes} />
      <Games first={mine} />
    </div>
  );
}
