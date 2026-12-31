-- ============================================================================
-- Migration 0149: Battlegrounds puzzles, their attempts and their rating
-- (SPEC §18.15; R9973000-R9973003; issue #9973)
-- ============================================================================
-- Apart from the card game's (0124), so that neither moves the other's rating.
--
-- 1. public.battlegrounds_puzzles: every Battlegrounds puzzle the server
--    holds, a pooled one or a day's, with its solution beside it, which is
--    never sent before the puzzle is solved or given up. Its two versions are
--    what it was last checked under (R9973001). Never deleted, only retired.
-- 2. public.battlegrounds_puzzle_attempts: one row per stored Submit of an
--    account; at most one rated and one counted row per (account, puzzle).
-- 3. public.battlegrounds_puzzle_profiles: one row per player.
-- 4. Server-only: RLS on, no policy and no grant. Per-player rows go with
--    their profile (on delete cascade).
--
-- Apply order: 0001 (profiles) -> ... -> 0148 -> 0149 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.battlegrounds_puzzles (
  id              uuid    primary key,
  tier            text    not null
                  constraint battlegrounds_puzzles_tier_check check (tier in ('easy', 'medium', 'hard')),
  seed            text    not null
                  constraint battlegrounds_puzzles_seed_check check (length(seed) between 1 and 200),
  catalog_version text    not null
                  constraint battlegrounds_puzzles_catalog_check check (length(catalog_version) between 1 and 64),
  content_version text    not null
                  constraint battlegrounds_puzzles_content_check check (length(content_version) between 1 and 64),
  position        jsonb   not null
                  constraint battlegrounds_puzzles_position_check check (jsonb_typeof(position) = 'object'),
  goal            jsonb   not null
                  constraint battlegrounds_puzzles_goal_check check (jsonb_typeof(goal) = 'object'),
  seeds           jsonb   not null
                  constraint battlegrounds_puzzles_seeds_check check (jsonb_typeof(seeds) = 'array'),
  solution        jsonb   not null
                  constraint battlegrounds_puzzles_solution_check check (jsonb_typeof(solution) = 'array'),
  lessons         jsonb   not null
                  constraint battlegrounds_puzzles_lessons_check check (jsonb_typeof(lessons) = 'array'),
  why             text    not null,
  rating          double precision not null,
  deviation       double precision not null
                  constraint battlegrounds_puzzles_deviation_check check (deviation > 0),
  volatility      double precision not null
                  constraint battlegrounds_puzzles_volatility_check check (volatility > 0),
  attempts        integer not null default 0
                  constraint battlegrounds_puzzles_attempts_check check (attempts >= 0),
  solves          integer not null default 0
                  constraint battlegrounds_puzzles_solves_check check (solves >= 0 and solves <= attempts),
  created_at      bigint  not null,
  retired_at      bigint,
  retired_reason  text
                  constraint battlegrounds_puzzles_retired_reason_check check (retired_reason in ('rules_changed')),
  day             date,
  constraint battlegrounds_puzzles_retired_check check ((retired_at is null) = (retired_reason is null))
);

comment on table public.battlegrounds_puzzles is
  $$SPEC §18.15, R9973000, R9973001: every Battlegrounds puzzle the server holds, pooled or a day's, its
  Glicko-2 rating, its solution and the version it was last checked under. Server-only: the solution leaves
  the server only once its reader has attempted the puzzle.$$;

-- The pool's stock and the pick: unretired pooled puzzles by tier and rating.
create index if not exists battlegrounds_puzzles_pool_idx on public.battlegrounds_puzzles (tier, rating, id)
  where retired_at is null and day is null;
-- One unretired puzzle per day and tier, and a day's rows, retired ones included.
create unique index if not exists battlegrounds_puzzles_day_live_key on public.battlegrounds_puzzles (day, tier)
  where retired_at is null and day is not null;
create index if not exists battlegrounds_puzzles_day_idx on public.battlegrounds_puzzles (day) where day is not null;

alter table public.battlegrounds_puzzles enable row level security;

revoke all on public.battlegrounds_puzzles from public, anon, authenticated;

create table if not exists public.battlegrounds_puzzle_attempts (
  id            uuid    primary key,
  profile_id    uuid    not null references public.profiles(id) on delete cascade,
  puzzle_id     uuid    not null references public.battlegrounds_puzzles(id) on delete cascade,
  rated         boolean not null,
  solved        boolean not null,
  counted       boolean not null,
  solution_seen boolean not null default false,
  log           jsonb   not null
                constraint battlegrounds_puzzle_attempts_log_check check (jsonb_typeof(log) = 'array'),
  client_ms     bigint  not null
                constraint battlegrounds_puzzle_attempts_client_ms_check check (client_ms >= 0),
  at            bigint  not null,
  constraint battlegrounds_puzzle_attempts_counted_check check (not counted or solved)
);

comment on table public.battlegrounds_puzzle_attempts is
  $$SPEC §18.15, R9973002: one account's stored Submit on one Battlegrounds puzzle: its log, whether it was
  rated, solved and counted, and whether the account had seen the solution. Server-only.$$;

create index if not exists battlegrounds_puzzle_attempts_profile_idx
  on public.battlegrounds_puzzle_attempts (profile_id, puzzle_id);
create index if not exists battlegrounds_puzzle_attempts_puzzle_idx
  on public.battlegrounds_puzzle_attempts (puzzle_id);
create unique index if not exists battlegrounds_puzzle_attempts_rated_key
  on public.battlegrounds_puzzle_attempts (profile_id, puzzle_id) where rated;
create unique index if not exists battlegrounds_puzzle_attempts_counted_key
  on public.battlegrounds_puzzle_attempts (profile_id, puzzle_id) where counted;
-- The log retention's (R9094000), whose update repeats the predicate word for word.
create index if not exists battlegrounds_puzzle_attempts_log_idx
  on public.battlegrounds_puzzle_attempts (at) where log <> '[]'::jsonb;

alter table public.battlegrounds_puzzle_attempts enable row level security;

revoke all on public.battlegrounds_puzzle_attempts from public, anon, authenticated;

create table if not exists public.battlegrounds_puzzle_profiles (
  profile_id    uuid    primary key references public.profiles(id) on delete cascade,
  rating        double precision not null,
  deviation     double precision not null
                constraint battlegrounds_puzzle_profiles_deviation_check check (deviation > 0),
  volatility    double precision not null
                constraint battlegrounds_puzzle_profiles_volatility_check check (volatility > 0),
  rated         integer not null default 0
                constraint battlegrounds_puzzle_profiles_rated_check check (rated >= 0),
  solved_easy   integer not null default 0
                constraint battlegrounds_puzzle_profiles_solved_easy_check check (solved_easy >= 0),
  solved_medium integer not null default 0
                constraint battlegrounds_puzzle_profiles_solved_medium_check check (solved_medium >= 0),
  solved_hard   integer not null default 0
                constraint battlegrounds_puzzle_profiles_solved_hard_check check (solved_hard >= 0),
  daily_easy    integer not null default 0
                constraint battlegrounds_puzzle_profiles_daily_easy_check check (daily_easy >= 0),
  daily_medium  integer not null default 0
                constraint battlegrounds_puzzle_profiles_daily_medium_check check (daily_medium >= 0),
  daily_hard    integer not null default 0
                constraint battlegrounds_puzzle_profiles_daily_hard_check check (daily_hard >= 0),
  streak        integer not null default 0
                constraint battlegrounds_puzzle_profiles_streak_check check (streak >= 0),
  streak_day    date,
  updated_at    bigint  not null
);

comment on table public.battlegrounds_puzzle_profiles is
  $$SPEC §18.15, R9973002: one player's rating at Battlegrounds puzzles, apart from the card game's, their
  solved counts and dailies by tier, and their daily streak. Server-only.$$;

alter table public.battlegrounds_puzzle_profiles enable row level security;

revoke all on public.battlegrounds_puzzle_profiles from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated: nothing on the three tables.
-- service_role:        BYPASSRLS covers the server's reads and writes.
-- ============================================================================
