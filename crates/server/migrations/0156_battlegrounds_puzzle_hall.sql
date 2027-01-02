-- ============================================================================
-- Migration 0156: the solves of Battlegrounds' Puzzle Hall of Fame
-- (SPEC §18.15; R9975001; issue #9975)
-- ============================================================================
-- Its puzzles are the server build's own and no rows, so this names one by its
-- id in the build. One row per account and puzzle solved, kept for good.
--
-- TRUST BOUNDARY: public.battlegrounds_puzzle_hall_solves is server-only: RLS
-- on, NO policy, no grant to anon or authenticated.
--
-- Apply order: 0001 (profiles) -> ... -> 0155 -> 0156 (this file).
-- Safe to re-apply: every statement is `if not exists` or idempotent.
-- ============================================================================

create table if not exists public.battlegrounds_puzzle_hall_solves (
  profile_id uuid   not null references public.profiles(id) on delete cascade,
  puzzle_id  text   not null
             constraint battlegrounds_puzzle_hall_solves_puzzle_check check (length(puzzle_id) between 1 and 64),
  solved_at  bigint not null,
  primary key (profile_id, puzzle_id)
);

comment on table public.battlegrounds_puzzle_hall_solves is
  $$SPEC §18.15, R9975001: which puzzles of Battlegrounds' Puzzle Hall of Fame an account has solved, and when.
  Server-only.$$;

alter table public.battlegrounds_puzzle_hall_solves enable row level security;

revoke all on public.battlegrounds_puzzle_hall_solves from public, anon, authenticated;
