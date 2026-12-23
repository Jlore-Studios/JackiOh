-- ============================================================================
-- Migration 0127: Rush battles
-- (SPEC §17.11; R8359000-R8359004; issue #8359)
-- ============================================================================
-- 1. public.rush_battles: one row per battle: its kind, the seed and the
--    puzzles both sides play in order, its start and deadline, its two sides,
--    and, once settled, who won and how each side's battle rating moved. Side
--    a is always a player; side b is a player (b_kind 'player') or a simulated
--    opponent (b_kind 'ghost', with its rating, name and timeline). A deleted
--    player leaves a null, so the other's battle stands.
-- 2. public.rush_battle_challenges: the open challenges to a friend, one per
--    challenger and friend. Answered, canceled or purged, a row is deleted.
-- 3. public.rush_runs: battle, a bare uuid since 0126, now references its
--    battle; last_solve_at is when the run last scored, a battle's last
--    tie-break; rush_runs_open_battle_key is one open battle per account.
-- 4. Server-only: RLS on, no policy and no grant.
--
-- Apply order: 0001 (profiles) -> ... -> 0126 -> 0127 (this file).
-- Safe to re-apply: `if not exists` and `if exists` throughout.
-- ============================================================================

create table if not exists public.rush_battles (
  id           uuid    primary key,
  kind         text    not null constraint rush_battles_kind_check check (kind in ('friend', 'rated')),
  seed         text    not null constraint rush_battles_seed_check check (length(seed) between 1 and 200),
  puzzles      jsonb   not null
               constraint rush_battles_puzzles_check
               check (case when jsonb_typeof(puzzles) = 'array' then jsonb_array_length(puzzles) > 0 else false end),
  starts_at    bigint  not null,
  deadline     bigint  not null constraint rush_battles_deadline_check check (deadline > starts_at),
  a_profile    uuid    references public.profiles(id) on delete set null,
  b_kind       text    not null constraint rush_battles_b_kind_check check (b_kind in ('player', 'ghost')),
  b_profile    uuid    references public.profiles(id) on delete set null,
  ghost_name     text,
  ghost_rating   double precision,
  ghost_timeline jsonb,
  settled_at   bigint,
  winner       text    constraint rush_battles_winner_check check (winner in ('a', 'b', 'draw')),
  a_before     double precision,
  a_after      double precision,
  b_before     double precision,
  b_after      double precision,
  constraint rush_battles_sides_check check (a_profile <> b_profile),
  constraint rush_battles_ghost_check check (
    case b_kind
      when 'ghost' then kind = 'rated' and b_profile is null and ghost_name is not null
                        and ghost_rating is not null and ghost_timeline is not null
      else ghost_name is null and ghost_rating is null and ghost_timeline is null
    end),
  constraint rush_battles_settled_check check ((settled_at is null) = (winner is null)),
  constraint rush_battles_moves_check check (
    (a_before is null) = (a_after is null) and (b_before is null) = (b_after is null)
    and (a_before is null or (kind = 'rated' and settled_at is not null))
    and (b_before is null or (kind = 'rated' and settled_at is not null and b_kind = 'player')))
);

comment on table public.rush_battles is
  $$SPEC §17.11, R8359001: one Rush battle, two sides playing the same puzzles at the same time, and how it
  ended. Server-only: a side reads it through the server's answers, which never say which side is simulated
  (R8359003).$$;

create index if not exists rush_battles_a_profile_idx on public.rush_battles (a_profile);
create index if not exists rush_battles_b_profile_idx on public.rush_battles (b_profile);
-- The sweep's read: battles not settled, the longest past their deadline first.
create index if not exists rush_battles_due_idx on public.rush_battles (deadline) where settled_at is null;

alter table public.rush_battles enable row level security;

revoke all on public.rush_battles from public, anon, authenticated;

create table if not exists public.rush_battle_challenges (
  id           uuid    primary key,
  from_profile uuid    not null references public.profiles(id) on delete cascade,
  to_profile   uuid    not null references public.profiles(id) on delete cascade,
  created_at   bigint  not null,
  expires_at   bigint  not null,
  constraint rush_battle_challenges_pair_key unique (from_profile, to_profile),
  constraint rush_battle_challenges_pair_check check (from_profile <> to_profile),
  constraint rush_battle_challenges_expires_check check (expires_at > created_at)
);

comment on table public.rush_battle_challenges is
  $$SPEC §17.11, R8359002: an open challenge of a friend to a Rush battle, deleted once it is answered,
  canceled or lapsed. Server-only: its two accounts read it through GET /api/social.$$;

create index if not exists rush_battle_challenges_to_idx on public.rush_battle_challenges (to_profile);
create index if not exists rush_battle_challenges_expires_idx on public.rush_battle_challenges (expires_at);

alter table public.rush_battle_challenges enable row level security;

revoke all on public.rush_battle_challenges from public, anon, authenticated;

alter table public.rush_runs add column if not exists last_solve_at bigint;

alter table public.rush_runs drop constraint if exists rush_runs_battle_fkey;
alter table public.rush_runs add constraint rush_runs_battle_fkey
  foreign key (battle) references public.rush_battles(id) on delete set null;

create index if not exists rush_runs_battle_idx on public.rush_runs (battle) where battle is not null;
create unique index if not exists rush_runs_open_battle_key on public.rush_runs (profile_id)
  where finished_at is null and battle is not null;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on either table -- no SELECT, INSERT, UPDATE or
--                DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
