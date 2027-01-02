-- ============================================================================
-- Migration 0155: games left out of the card statistics (SPEC §9.11;
-- R10638000; issue #10638)
-- ============================================================================
-- An unranked game between two players on one network, one that ended too
-- early, and one past its players' counted games of the day leave no game
-- record. The hourly refile (R1596000) files every finished match without one,
-- so this says which were left out on purpose.
--
-- public.uncounted_games, one row per such match and why. It names no account
-- and no network.
--
-- TRUST BOUNDARY: public.uncounted_games is server-only: RLS on, NO policy, no
-- grant to anon or authenticated.
--
-- Apply order: 0001 -> 0004 (matches) -> ... -> 0154 -> 0155 (this file).
-- Safe to re-apply: every statement is `if not exists` or idempotent.
-- ============================================================================

create table if not exists public.uncounted_games (
  match_id uuid primary key references public.matches(id) on delete cascade,
  reason   text not null constraint uncounted_games_reason_check
             check (reason in ('network', 'early', 'visitor', 'pair'))
);

comment on table public.uncounted_games is
  $$R10638000: one row per finished match left out of the card statistics, and why, so that
  R1596000 does not file it later. Server-only.$$;

alter table public.uncounted_games enable row level security;

revoke all on public.uncounted_games from public, anon, authenticated;
