-- ============================================================================
-- Migration 0108: run_daily (issue #6027) -- finished runs counted per day
-- ============================================================================
-- Serves R6027000: the Dungeon run and the Infinite Assault play wholly in the
-- browser, so the server knew nothing of them. A signed-in tab whose social
-- socket is open tells the server once that a run finished (`POST
-- /api/runs/finished`, src/runs.rs), and the server adds one here.
--
--   * public.run_daily -- one row per (UTC day, mode, floor reached, won or
--     lost, catalog version): how many runs finished so. The mode is
--     `dungeon` or `assault`; the floor is the map row a Dungeon run ended on
--     (0 before its first step) or the level an Assault attempt ended on.
--     The catalog version is the server's own at the time (a request naming
--     another is refused), so the counts of one patch can be held against
--     the next.
--
-- A floor: a run finished offline, signed out, or while the server slept is
-- never sent, by design (a count must not wake a container), so the dashboard
-- reads these as at least this many.
--
-- TRUST BOUNDARY: aggregates alone, no account, deck, seed or time, and no
-- foreign key. Like public.practice_claim_counts (0078) it has RLS on, no
-- policy and no grant: only service_role (BYPASSRLS) reads or writes it.
--
-- A few dozen rows a day at most, so nothing purges it.
--
-- Apply order: ... -> 0078 (practice claim counts) -> ... -> 0107 (card
-- rollups) -> 0108 (this file).
-- Safe to re-apply: create-if-not-exists, comment-on, revoke.
-- ============================================================================

create table if not exists public.run_daily (
  day     date     not null,
  mode    text     not null constraint run_daily_mode_check check (mode in ('dungeon', 'assault')),
  floor   smallint not null constraint run_daily_floor_check check (floor >= 0),
  won     boolean  not null,
  catalog text     not null constraint run_daily_catalog_check check (length(catalog) between 1 and 64),
  count   bigint   not null constraint run_daily_count_check check (count > 0),
  primary key (day, mode, floor, won, catalog)
);

comment on table public.run_daily is
  $$#6027, R6027000: how many Dungeon runs and Infinite Assault attempts
  finished each UTC day, by mode, floor reached, won or lost and catalog
  version, as signed-in tabs with an open social socket reported them: a
  floor, not a census. Aggregates alone, no account. Written by the server
  alone: RLS on, no policy, no grant.$$;

alter table public.run_daily enable row level security;

revoke all on public.run_daily from public, anon, authenticated;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on public.run_daily -- no SELECT, INSERT, UPDATE or
--                DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's counts and the dashboard's read.
-- ============================================================================
