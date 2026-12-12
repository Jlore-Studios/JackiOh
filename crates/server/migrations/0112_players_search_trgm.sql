-- ============================================================================
-- Migration 0112: The public players list's search reads through an index,
-- as its unfiltered page does (issue #6466)
-- ============================================================================
-- player_stats_list_public (src/db/pg.rs), GET /api/stats/players (R654,
-- R3911000, R1436), open to anyone, walks 0098's player_stats_public_games_idx
-- in order and stops after its page when no term is typed. A search matched
-- each row by `position()`, which no index serves, so it walked that index
-- row by row until its page filled: a rare name cost a scan of every public
-- row, and every keystroke is its own URL, so no cache saved it.
--
--   * profiles_username_search_trgm_idx serves the search, now an escaped
--     `like '%term%'` (pg.rs's PLAYER_STATS_SEARCH_PUBLIC_SQL), which a GIN
--     trigram index answers. Its key is that statement's searched expression,
--     spelled exactly as the statement spells it (the planner matches the
--     expression tree): an edit of one needs a migration that rebuilds the
--     other. Not partial: the row that drops out (`is_private`) is on
--     player_stats, and banned accounts are few.
--
-- pg_trgm goes in the `extensions` schema, as Supabase keeps its extensions
-- (its linter flags one in `public`); created here when it is missing, as
-- on a plain Postgres. A database that already has pg_trgm elsewhere keeps
-- it, so the operator class is looked up, not named by schema.
--
-- Only an index, no data. Built in this file's transaction, so without
-- `concurrently`, holding writes to profiles while it builds.
--
-- Apply order: 0098 -> ... -> 0111 -> 0112 (this file).
-- Safe to re-apply: every statement is `if not exists`.
-- ============================================================================

create schema if not exists extensions;
create extension if not exists pg_trgm with schema extensions;

do $$
declare
  trgm_schema name;
begin
  select n.nspname into strict trgm_schema
    from pg_extension e
    join pg_namespace n on n.oid = e.extnamespace
   where e.extname = 'pg_trgm';
  execute format(
    'create index if not exists profiles_username_search_trgm_idx
       on public.profiles using gin
          ((username_key || coalesce(''#'' || username_tag::text, '''')) %I.gin_trgm_ops)',
    trgm_schema);
end $$;
