-- ============================================================================
-- Migration 0130: the index a puzzle attempt's log retention reads
-- (SPEC §17.8; R9094000; issue #9094)
-- ============================================================================
-- The retention loop empties the log of each puzzle_attempts row older than
-- PUZZLE_LOG_RETENTION_DAYS and keeps the row. This index holds only the rows
-- whose log is not empty yet, by age, so a pass that finds nothing reads
-- almost nothing. The loop's update repeats the predicate word for word
-- (puzzles/store.rs, PUZZLE_LOGS_PURGE_SQL): written another way, Postgres
-- cannot use the index and scans the table.
--
-- Apply order: 0001 (profiles) -> ... -> 0129 -> 0130 (this file).
-- Safe to re-apply: `if not exists`.
-- ============================================================================

create index if not exists puzzle_attempts_log_idx on public.puzzle_attempts (at)
  where log <> '[]'::jsonb;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated, service_role: as 0124 left them; this file adds only
-- an index.
-- ============================================================================
