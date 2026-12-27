-- ============================================================================
-- Migration 0133: Battlegrounds custom lobbies
-- (SPEC §18.12; R9258000, R9258001, R9258003; issue #9258)
-- ============================================================================
-- 1. public.battlegrounds_lobbies: one row per open lobby: its seats' number,
--    its pace and, while a game of it runs, that game. `rev` counts every
--    write, so each is a compare-and-set against the revision it read. It has
--    no host column: the host is the seated person with the lowest
--    `joined_rev`, so the role hands itself on however they went.
-- 2. public.battlegrounds_lobby_seats: one row per filled seat, a person or a
--    bot of a strength; an empty seat has none.
--    battlegrounds_lobby_seats_person_key is one lobby a person.
-- 3. Retention: a lobby goes with its time out (`expires_at`, none while its
--    game runs), its last person or, a seat of it, its person's account.
-- 4. Server-only: RLS on, no policy and no grant.
--
-- Apply order: 0001 (profiles) -> ... -> 0132 (the games) -> 0133 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.battlegrounds_lobbies (
  code       text        primary key,
  seats      smallint    not null constraint battlegrounds_lobbies_seats_check check (seats between 2 and 8),
  pace       text        not null constraint battlegrounds_lobbies_pace_check check (pace in ('slow', 'normal', 'fast')),
  rev        bigint      not null default 0,
  created_at timestamptz not null,
  expires_at timestamptz not null,
  game_id    uuid        references public.battlegrounds_games(id) on delete set null
);

comment on table public.battlegrounds_lobbies is
  $$SPEC §18.12, R9258000: a Battlegrounds custom lobby, before, during and after its games. Server-only: RLS on,
  no policy, no grant.$$;

create unique index if not exists battlegrounds_lobbies_game_key on public.battlegrounds_lobbies (game_id)
  where game_id is not null;
create index if not exists battlegrounds_lobbies_expires_at_idx on public.battlegrounds_lobbies (expires_at)
  where game_id is null;

create table if not exists public.battlegrounds_lobby_seats (
  code       text     not null references public.battlegrounds_lobbies(code) on delete cascade,
  seat       smallint not null constraint battlegrounds_lobby_seats_seat_check check (seat between 0 and 7),
  profile_id uuid     references public.profiles(id) on delete cascade,
  bot        smallint constraint battlegrounds_lobby_seats_bot_check check (bot between 1 and 5),
  ready      boolean  not null default false,
  joined_rev bigint,
  primary key (code, seat),
  constraint battlegrounds_lobby_seats_one_check check ((profile_id is null) <> (bot is null)),
  constraint battlegrounds_lobby_seats_joined_check check ((profile_id is null) = (joined_rev is null)),
  constraint battlegrounds_lobby_seats_ready_check check (not ready or profile_id is not null)
);

comment on table public.battlegrounds_lobby_seats is
  $$SPEC §18.12, R9258000: a filled seat of a custom lobby: a person and whether they are Ready, or a bot's
  strength. Server-only: RLS on, no policy, no grant.$$;

create unique index if not exists battlegrounds_lobby_seats_person_key on public.battlegrounds_lobby_seats (profile_id)
  where profile_id is not null;

alter table public.battlegrounds_lobbies enable row level security;
alter table public.battlegrounds_lobby_seats enable row level security;

revoke all on public.battlegrounds_lobbies from public, anon, authenticated;
revoke all on public.battlegrounds_lobby_seats from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on either table -- no SELECT, INSERT, UPDATE or
--                DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
