-- ============================================================================
-- Migration 0126: Puzzle Rush runs
-- (SPEC §17.11; R8358000-R8358002; issue #8358)
-- ============================================================================
-- 1. public.rush_runs: one row per Puzzle Rush: whose it is, which Rush, the
--    seed its puzzles are drawn with, the server's start and deadline, the
--    puzzles dealt in order, when the last was dealt, the score, the strikes
--    and when it ended. `battle` is null for a solo Rush (part 8 fills it).
--    Its score plus its strikes is how many of its puzzles are answered.
-- 2. rush_runs_open_solo_key: one open solo run per account.
-- 3. public.puzzle_attempts.rush_run, a bare uuid since 0124, now references
--    its run, indexed for the settling's read.
-- 4. Server-only: RLS on, no policy and no grant. Runs go with their profile
--    (on delete cascade).
--
-- Apply order: 0001 (profiles) -> ... -> 0125 -> 0126 (this file).
-- Safe to re-apply: `if not exists` and `if exists` throughout.
-- ============================================================================

create table if not exists public.rush_runs (
  id          uuid    primary key,
  profile_id  uuid    not null references public.profiles(id) on delete cascade,
  rush        text    not null constraint rush_runs_rush_check check (rush in ('easy', 'medium', 'hard', 'mixed')),
  battle      uuid,
  seed        text    not null constraint rush_runs_seed_check check (length(seed) between 1 and 200),
  started_at  bigint  not null,
  deadline    bigint  not null constraint rush_runs_deadline_check check (deadline > started_at),
  puzzles     jsonb   not null default '[]' constraint rush_runs_puzzles_check check (jsonb_typeof(puzzles) = 'array'),
  served_at   bigint  not null,
  score       integer not null default 0 constraint rush_runs_score_check check (score >= 0),
  strikes     integer not null default 0 constraint rush_runs_strikes_check check (strikes >= 0),
  finished_at bigint  constraint rush_runs_finished_check check (finished_at >= started_at),
  constraint rush_runs_answered_check check (score + strikes <= jsonb_array_length(puzzles))
);

comment on table public.rush_runs is
  $$SPEC §17.11, R8358000, R8358001: one Puzzle Rush, its clock, the puzzles dealt in order, its score
  and its strikes. Server-only: a player reads their own run through the server's answers.$$;

create index if not exists rush_runs_profile_idx on public.rush_runs (profile_id);
create unique index if not exists rush_runs_open_solo_key on public.rush_runs (profile_id)
  where finished_at is null and battle is null;
-- The sweep's read: runs still open, the longest past their deadline first.
create index if not exists rush_runs_due_idx on public.rush_runs (deadline) where finished_at is null;

alter table public.rush_runs enable row level security;

revoke all on public.rush_runs from public, anon, authenticated;

alter table public.puzzle_attempts drop constraint if exists puzzle_attempts_rush_run_fkey;
alter table public.puzzle_attempts add constraint puzzle_attempts_rush_run_fkey
  foreign key (rush_run) references public.rush_runs(id) on delete cascade;

create index if not exists puzzle_attempts_rush_run_idx on public.puzzle_attempts (rush_run)
  where rush_run is not null;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on rush_runs -- no SELECT, INSERT, UPDATE or DELETE,
--                and no policy.
-- service_role:  BYPASSRLS covers the server's reads and writes.
-- ============================================================================
