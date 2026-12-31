-- ============================================================================
-- Migration 0147: Jlore Jlards, a queue mode with a ladder of its own
-- (SPEC §9.5, §9.12; R10375000, R10375001; issue #10375)
-- ============================================================================
-- Jlore Jlards is a fourth mode of the duel's queue and rooms, `jlards`, and
-- the third ranked ladder, `jlards` (R10375000). As 0076 gave All Random its
-- ladder, this file:
--
--   1. Gives public.profiles the ladder's hidden triple, jlards_rating /
--      jlards_rating_deviation / jlards_rating_volatility. Every player starts
--      it as a new player (1000, 350, 0.06), whatever they hold elsewhere
--      (R2778000), so nothing is copied. No client role reads any of the three
--      (R612): profiles is granted to `authenticated` as a column whitelist
--      (0022), which a new column is not on.
--   2. Admits 'jlards' to every check that names the ladders: season_ranks,
--      bot_ratings, rated_games, hand_set_ratings, rating_grants,
--      bot_people_ratings and bot_people_ranks.
--   3. Gives every ladder bot a rating on it: its All Random rating, at a new
--      player's deviation and volatility and with no game played.
--   4. Admits 'jlards' to the checks that name the modes of a ticket, a room
--      and a rematch. game_records and the card totals keep theirs, which
--      refuse the mode: its games enter no card statistic (R10375002).
--   5. Adds public.matches.jlards_edition: the rules edition a match of the
--      mode was dealt under, null for a match of any other mode, frozen so
--      every fold of it (rebuild, replay, reaper) plays the same game.
--   6. Admits 'valor', the ending the mode adds, to the results' and the rated
--      games' reasons.
--
-- TRUST BOUNDARY: unchanged. No grant and no policy moves.
--
-- Apply order: ... -> 0143 -> 0144 -> 0145 -> 0146 -> 0147 (this file). Safe to re-apply: the
-- columns are added if missing, the checks are dropped and made again, and the
-- copy fills only what is missing.
-- ============================================================================

-- 1. The ladder's hidden rating (R603, R612).
alter table public.profiles
  add column if not exists jlards_rating            double precision not null default 1000,
  add column if not exists jlards_rating_deviation  double precision not null default 350,
  add column if not exists jlards_rating_volatility double precision not null default 0.06;

comment on column public.profiles.jlards_rating is
  'R10375000: the Jlore Jlards ladder''s hidden Glicko-2 rating (RATING_START for a new player). R612 keeps it off every client read, as it does `rating`.';
comment on column public.profiles.jlards_rating_deviation is
  'R10375000: the Jlore Jlards ladder''s Glicko-2 RD (RATING_DEVIATION_START for a new player).';
comment on column public.profiles.jlards_rating_volatility is
  'R10375000: the Jlore Jlards ladder''s Glicko-2 sigma (RATING_VOLATILITY_START for a new player).';

-- 2. The ladders.
alter table public.season_ranks drop constraint if exists season_ranks_format_check;
alter table public.season_ranks
  add constraint season_ranks_format_check check (format in ('constructed', 'random', 'jlards'));

alter table public.bot_ratings drop constraint if exists bot_ratings_format_check;
alter table public.bot_ratings
  add constraint bot_ratings_format_check check (format in ('constructed', 'random', 'jlards'));

alter table public.rated_games drop constraint if exists rated_games_format_check;
alter table public.rated_games
  add constraint rated_games_format_check check (format in ('constructed', 'random', 'jlards'));

alter table public.hand_set_ratings drop constraint if exists hand_set_ratings_format_check;
alter table public.hand_set_ratings
  add constraint hand_set_ratings_format_check check (format in ('constructed', 'random', 'jlards'));

alter table public.rating_grants drop constraint if exists rating_grants_format_check;
alter table public.rating_grants
  add constraint rating_grants_format_check check (format in ('constructed', 'random', 'jlards'));

alter table public.bot_people_ratings drop constraint if exists bot_people_ratings_ladder_check;
alter table public.bot_people_ratings
  add constraint bot_people_ratings_ladder_check check (ladder in ('constructed', 'random', 'jlards'));

alter table public.bot_people_ranks drop constraint if exists bot_people_ranks_ladder_check;
alter table public.bot_people_ranks
  add constraint bot_people_ranks_ladder_check check (ladder in ('constructed', 'random', 'jlards'));

comment on column public.season_ranks.format is
  'R2778000: the ladder the row is on: constructed (the Best of 1 and Conquest queues), random (All Random) or jlards (Jlore Jlards, R10375000). A player holds one row per ladder per season.';

-- 3. The ladder bots' ratings on it (R610).
insert into public.bot_ratings (bot_id, format, rating, deviation, volatility, games, updated_at)
select b.bot_id, 'jlards', b.rating, 350, 0.06, 0, now()
  from public.bot_ratings b
 where b.format = 'random'
on conflict (bot_id, format) do nothing;

-- 4. The modes.
alter table public.tickets drop constraint if exists tickets_mode_check;
alter table public.tickets add constraint tickets_mode_check
  check (mode in ('bo1', 'bo3', 'random', 'jlards'));

alter table public.matches drop constraint if exists matches_room_mode_check;
alter table public.matches add constraint matches_room_mode_check
  check (room_mode is null or room_mode in ('bo1', 'bo3', 'random', 'jlards'));

alter table public.matches drop constraint if exists matches_mode_check;
alter table public.matches add constraint matches_mode_check
  check (mode is null or mode in ('bo1', 'bo3', 'random', 'jlards'));

-- 5. The edition a match of the mode froze.
alter table public.matches add column if not exists jlards_edition integer;

alter table public.matches drop constraint if exists matches_jlards_edition_check;
alter table public.matches add constraint matches_jlards_edition_check
  check (jlards_edition is null or jlards_edition > 0);

comment on column public.matches.jlards_edition is
  $$R10375001: the edition of the Jlore Jlards rules (JLARDS_EDITION) a match
  of that mode was dealt under, frozen when it started so every fold of it
  plays the same game. Null for every other match.$$;

-- 6. The mode's own ending.
alter table public.results drop constraint if exists results_reason_check;
alter table public.results add constraint results_reason_check check (
  -- GameOverReason (crates/engine/src/wire/events.rs) but `voided` (R679) and a puzzle's.
  reason in (
    'hero-death', 'both-heroes-dead', 'concede', 'draw-accepted',
    'turn-cap', 'disconnect', 'match-ceiling', 'alt-win', 'won-by-effect',
    'voted-out', 'both-voted-out', 'fled', 'fled-decisive', 'valor'
  )
);

alter table public.rated_games drop constraint if exists rated_games_reason_check;
alter table public.rated_games add constraint rated_games_reason_check check (
  (kind = 'match' and reason in ('hero-death', 'both-heroes-dead', 'concede',
    'draw-accepted', 'turn-cap', 'disconnect', 'match-ceiling', 'alt-win',
    'won-by-effect', 'voted-out', 'both-voted-out', 'fled', 'fled-decisive', 'valor'))
  or (kind = 'series' and reason in ('decided', 'exhausted', 'forfeit')));
