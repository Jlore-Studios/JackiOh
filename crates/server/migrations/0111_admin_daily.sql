-- ============================================================================
-- Migration 0111: admin_daily (issue #6026) -- the dashboard's figures by day
-- ============================================================================
-- Serves R6026000: the dev dashboard's Statistics tab (apps/admin) shows how
-- the game is doing day by day: games, players, times, practice, runs and the
-- economy. Each figure is an aggregate over tables that already exist, so
-- each day is computed once and kept here (src/admin/daily.rs):
--
--   * public.admin_daily -- one row per UTC day: its figures, a JSON object
--     of groups, and when they were last built. The server rebuilds today's
--     and yesterday's rows at boot and then hourly; an older row is final. A
--     rebuild merges its groups into the stored object (`||`), so a group
--     another build writes (#6081's peaks) is kept.
--
-- The indexes: the day's reads seek a time column, and four tables had none
-- leading with it. The three ledgers' are partial on `not dev`, as the reads
-- are (a dev tool's rows are no player's, SPEC §14.11), so no read of one
-- account's rows (game_jlore_totals, 0098) takes them for its own:
--
--   * jlore_grants_at_idx -- Jlore granted and spent that day;
--   * inventory_grants_pack_open_at_idx -- packs opened that day;
--   * cosmetic_grants_at_idx -- cosmetics granted that day;
--   * profiles_human_created_at_idx -- new accounts, and the cohorts created
--     1, 7 and 30 days before.
--
-- TRUST BOUNDARY: counts alone, no account, and no foreign key. RLS on, no
-- policy and no grant: only service_role (BYPASSRLS) reads or writes it.
--
-- One row a day, a few hundred bytes, so nothing purges it.
--
-- Apply order: ... -> 0108 (run daily) -> ... -> 0110 -> 0111 (this file).
-- Safe to re-apply: create-if-not-exists, comment-on, revoke.
-- ============================================================================

create table if not exists public.admin_daily (
  day      date        primary key,
  figures  jsonb       not null constraint admin_daily_figures_check check (jsonb_typeof(figures) = 'object'),
  built_at timestamptz not null
);

comment on table public.admin_daily is
  $$#6026, R6026000: the dev dashboard's figures of each UTC day (games,
  players, times, practice, runs, the economy), counts alone, naming no
  player. Today's and yesterday's rows are rebuilt hourly while the server is
  awake; an older row is final. Written by the server alone: RLS on, no
  policy, no grant.$$;

alter table public.admin_daily enable row level security;

revoke all on public.admin_daily from public, anon, authenticated;

create index if not exists jlore_grants_at_idx on public.jlore_grants (at) where not dev;
create index if not exists inventory_grants_pack_open_at_idx
  on public.inventory_grants (at) where reason = 'pack_open' and not dev;
create index if not exists cosmetic_grants_at_idx on public.cosmetic_grants (at) where not dev;
create index if not exists profiles_human_created_at_idx
  on public.profiles (created_at) where kind = 'human';

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon:          nothing.
-- authenticated: nothing on public.admin_daily -- no SELECT, INSERT, UPDATE
--                or DELETE, and no policy.
-- service_role:  BYPASSRLS covers the server's builds and the dashboard's read.
-- ============================================================================
