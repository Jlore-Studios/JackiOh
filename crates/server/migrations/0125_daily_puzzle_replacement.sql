-- ============================================================================
-- Migration 0125: A retired Daily puzzle can be replaced
-- (SPEC §17.10; R8357000; issue #8357)
-- ============================================================================
-- 0124's `puzzles_day_tier_key` held one row per (day, daily_tier), retired
-- ones included, so the replacement of a retired Daily puzzle had nowhere to
-- go. A slot now holds one *unretired* puzzle, its retired ones beside it, so
-- their solves stand.
--
-- 1. Drops `puzzles_day_tier_key`.
-- 2. puzzles_day_tier_live_key: one unretired puzzle per day and tier.
-- 3. puzzles_day_idx: a day's rows, retired ones included.
--
-- Apply order: 0001 -> ... -> 0124 -> 0125 (this file).
-- Safe to re-apply: `if exists` and `if not exists` throughout.
-- ============================================================================

alter table public.puzzles drop constraint if exists puzzles_day_tier_key;

create unique index if not exists puzzles_day_tier_live_key on public.puzzles (day, daily_tier)
  where retired_at is null;

create index if not exists puzzles_day_idx on public.puzzles (day) where day is not null;
