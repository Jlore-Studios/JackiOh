-- ============================================================================
-- Migration 0137: ranked Battlegrounds
-- (SPEC §18.13; R9257000, R9257001, R9257003, R9257004; issue #9257)
-- ============================================================================
-- 1. public.battlegrounds_ratings: one row per account that finished a ranked
--    game, a person's or a ladder bot's: its Glicko-2 rating, the season's
--    games and top 4 places, and when its last game ended. The card game's
--    ratings are other columns and no game moves both. `hand_set` keeps a
--    rating set by hand off a strict server's board, as hand_set_ratings
--    (0080) does for the card game's ladders.
-- 2. public.battlegrounds_tickets: who waits in the queue. A row goes when its
--    game starts or its owner leaves, so the table is the queue as it stands.
-- 3. battlegrounds_games.ranked: whether the game's end moves ratings.
-- 4. battlegrounds_seats.bot_profile_id: the ladder bot on a bot's seat, which
--    holds one live seat as a person does; rating_before and rating_after are
--    what the game did to the seat's owner, null when it rated nobody.
-- 5. Server-only: RLS on, no policy and no grant.
--
-- Apply order: 0001 (profiles) -> ... -> 0132 (games, seats) -> 0133 (lobbies) -> 0137 (this
--              file).
-- Safe to re-apply: `if not exists` throughout; each constraint is dropped first.
-- ============================================================================

create table if not exists public.battlegrounds_ratings (
  profile_id   uuid             primary key references public.profiles(id) on delete cascade,
  rating       double precision not null,
  deviation    double precision not null constraint battlegrounds_ratings_deviation_check check (deviation > 0),
  volatility   double precision not null constraint battlegrounds_ratings_volatility_check check (volatility > 0),
  games        integer          not null default 0 constraint battlegrounds_ratings_games_check check (games >= 0),
  top_places   integer          not null default 0,
  hand_set     boolean          not null default false,
  last_game_at timestamptz,
  constraint battlegrounds_ratings_top_places_check check (top_places between 0 and games)
);

comment on table public.battlegrounds_ratings is
  $$SPEC §18.13, R9257001: a person's or ladder bot's Battlegrounds rating, and the season's games and top 4
  places. Server-only: RLS on, no policy, no grant; players read the leaderboard's answer (R9257003).$$;

-- The leaderboard's order.
create index if not exists battlegrounds_ratings_board_idx
  on public.battlegrounds_ratings (rating desc, profile_id);

create table if not exists public.battlegrounds_tickets (
  id          uuid             primary key,
  profile_id  uuid             not null references public.profiles(id) on delete cascade,
  rating      double precision not null,
  enqueued_at timestamptz      not null,
  constraint battlegrounds_tickets_profile_key unique (profile_id)
);

comment on table public.battlegrounds_tickets is
  $$SPEC §18.13, R9257000: who waits for a ranked Battlegrounds game, one ticket an account. Server-only: RLS
  on, no policy, no grant.$$;

alter table public.battlegrounds_games
  add column if not exists ranked boolean not null default false;

alter table public.battlegrounds_seats
  add column if not exists bot_profile_id uuid references public.profiles(id) on delete set null,
  add column if not exists rating_before double precision,
  add column if not exists rating_after double precision;

alter table public.battlegrounds_seats drop constraint if exists battlegrounds_seats_bot_profile_check;
alter table public.battlegrounds_seats
  add constraint battlegrounds_seats_bot_profile_check check (bot or bot_profile_id is null);
alter table public.battlegrounds_seats drop constraint if exists battlegrounds_seats_rated_check;
alter table public.battlegrounds_seats
  add constraint battlegrounds_seats_rated_check check (
    (rating_before is null) = (rating_after is null) and (rating_before is null or place is not null));

create unique index if not exists battlegrounds_seats_live_bot_key on public.battlegrounds_seats (bot_profile_id)
  where not over;
create index if not exists battlegrounds_seats_bot_profile_idx on public.battlegrounds_seats (bot_profile_id)
  where bot_profile_id is not null;

alter table public.battlegrounds_ratings enable row level security;
alter table public.battlegrounds_tickets enable row level security;

revoke all on public.battlegrounds_ratings from public, anon, authenticated;
revoke all on public.battlegrounds_tickets from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on any of the four tables -- no SELECT, INSERT,
--                UPDATE or DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
