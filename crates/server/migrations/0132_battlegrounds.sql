-- ============================================================================
-- Migration 0132: Battlegrounds games
-- (SPEC §18; R9256002, R9256003, R9256005; issue #9256)
-- ============================================================================
-- 1. public.battlegrounds_games: one row per game. `state` is the whole lobby,
--    sealed by the server (seal.rs, R5717000) since it holds the seed and
--    every hand, saved as each phase ends; `version` rises with every save,
--    and a save names the version it last held, so two servers never both
--    write a game; `content_version` names the content it was saved under.
--    `state` is there exactly while the game runs (the check below): that is
--    the retention rule, so no purge reads this table.
-- 2. public.battlegrounds_seats: one row per seat: whose it is, whether it
--    was dealt to a bot, its hero, its place, and whether its game is over
--    for it, which it is as soon as it is placed. No name is kept. A live
--    seat has a person or a bot, so an account in a live game cannot be
--    deleted; a finished seat outlives its account, empty.
--    battlegrounds_seats_live_key is one live seat per person.
-- 3. Server-only: RLS on, no policy and no grant.
--
-- Apply order: 0001 (profiles) -> ... -> 0131 -> 0132 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.battlegrounds_games (
  id              uuid        primary key,
  version         bigint      not null default 1 constraint battlegrounds_games_version_check check (version >= 1),
  content_version text        not null,
  state           bytea,
  created_at      timestamptz not null,
  saved_at        timestamptz not null,
  ended_at        timestamptz,
  voided          boolean     not null default false,
  constraint battlegrounds_games_state_check check ((state is null) = (ended_at is not null)),
  constraint battlegrounds_games_sealed_check check (length(state) > 0),
  constraint battlegrounds_games_voided_check check (not voided or ended_at is not null)
);

comment on table public.battlegrounds_games is
  $$SPEC §18, R9256002: one Battlegrounds game. `state` is its sealed lobby, which holds every hand and is
  gone the moment the game ends. Holds hidden information: RLS on, no policy, no grant.$$;

-- The sweep's read: live games, the longest unsaved first.
create index if not exists battlegrounds_games_live_idx on public.battlegrounds_games (saved_at)
  where ended_at is null;

create table if not exists public.battlegrounds_seats (
  game_id    uuid     not null references public.battlegrounds_games(id) on delete cascade,
  seat       smallint not null constraint battlegrounds_seats_seat_check check (seat between 0 and 7),
  profile_id uuid     references public.profiles(id) on delete set null,
  bot        boolean  not null,
  hero       text,
  place      smallint constraint battlegrounds_seats_place_check check (place between 1 and 8),
  over       boolean  not null default false,
  primary key (game_id, seat),
  constraint battlegrounds_seats_bot_check check (not bot or profile_id is null),
  constraint battlegrounds_seats_filled_unless_over_check check (over or bot or profile_id is not null),
  constraint battlegrounds_seats_placed_check check (place is null or over)
);

comment on table public.battlegrounds_seats is
  $$SPEC §18.12, R9256005: one seat of a Battlegrounds game and how it came out. `bot` is never told to a
  player (BG1). Server-only: RLS on, no policy, no grant.$$;

create unique index if not exists battlegrounds_seats_live_key on public.battlegrounds_seats (profile_id)
  where not over;
create index if not exists battlegrounds_seats_profile_idx on public.battlegrounds_seats (profile_id)
  where profile_id is not null;

alter table public.battlegrounds_games enable row level security;
alter table public.battlegrounds_seats enable row level security;

revoke all on public.battlegrounds_games from public, anon, authenticated;
revoke all on public.battlegrounds_seats from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on either table -- no SELECT, INSERT, UPDATE or
--                DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
