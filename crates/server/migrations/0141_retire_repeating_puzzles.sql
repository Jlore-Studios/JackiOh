-- ============================================================================
-- Migration 0141: the puzzles generated before version 9 are retired
-- (SPEC §17.8; R9983016; issue #9983)
-- ============================================================================
-- Version 9 of the puzzle generator deals each puzzle about something and from
-- a shelf of the cards (R9983013), so no card is in more than a third of them.
-- The pool counts every unretired puzzle against PUZZLE_POOL_TIER_MAX, so the
-- old ones would keep the new ones out. Each is retired as 0138 retired those
-- before version 8: its row, its attempts and what they counted for all stay.
-- A Daily puzzle keeps its day, and the Hall of Fame's stay too.
--
-- Apply order: 0001 (profiles) -> ... -> 0140 -> 0141 (this file).
-- Safe to re-apply: it touches only puzzles not retired yet.
-- ============================================================================

update public.puzzles
   set retired_at = (extract(epoch from now()) * 1000)::bigint,
       retired_reason = 'rules_changed'
 where kind = 'generated'
   and generator_version < 9
   and retired_at is null;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated, service_role: as 0124 left them; this file changes
-- rows alone.
-- ============================================================================
