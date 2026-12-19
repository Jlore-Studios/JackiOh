-- ============================================================================
-- Migration 0118: Bot conduct (SPEC §9.14, R7859005, issue #7859)
-- ============================================================================
-- What a bot seat did wrong in one match, counted by the match's actor and
-- written with the result: the moves it refused, sent too fast, let expire or
-- sent malformed. Part 3's standing reads a token's rows newest first.
--
-- 1. public.bot_conduct, one row per (match, home seat, token). The seat is
--    the one the account began in. The match is a foreign key with on delete
--    cascade, as every per-match telemetry table's is (0029, 0042): only an
--    open match or a voided live one with no result is ever deleted, and
--    neither has conduct, which is written with the result. The token is no
--    foreign key: a revoked token's rows stay.
-- 2. Server-only: RLS on, no policy and no grant, so no client reads a row.
--
-- Apply order: 0001 (profiles) -> ... -> 0117 -> 0118 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create table if not exists public.bot_conduct (
  match_id    uuid not null references public.matches(id) on delete cascade,
  seat        text not null constraint bot_conduct_seat_check check (seat in ('p1', 'p2')),
  token_id    uuid not null,
  refused     integer not null default 0 constraint bot_conduct_refused_check check (refused >= 0),
  too_fast    integer not null default 0 constraint bot_conduct_too_fast_check check (too_fast >= 0),
  expired     integer not null default 0 constraint bot_conduct_expired_check check (expired >= 0),
  malformed   integer not null default 0 constraint bot_conduct_malformed_check check (malformed >= 0),
  recorded_at bigint not null,
  primary key (match_id, seat, token_id)
);

comment on table public.bot_conduct is
  $$SPEC §9.14, R7859005: one bot seat's conduct in one match (its home seat, its token), counted by
  the match's actor and written with the result. Server-only: no client reads or writes a row.$$;

create index if not exists bot_conduct_token_idx on public.bot_conduct (token_id, recorded_at desc);

alter table public.bot_conduct enable row level security;

revoke all on public.bot_conduct from public, anon, authenticated;
