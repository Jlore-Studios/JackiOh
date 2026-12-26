-- ============================================================================
-- Migration 0131: the Hard puzzles generated before version 6 are retired
-- (SPEC §17.8; R9269005; issue #9269)
-- ============================================================================
-- Version 6 of the puzzle generator deals Hard puzzles another way (R9269000):
-- no Mirror, no Reach health. The pool counts every unretired puzzle against
-- PUZZLE_POOL_TIER_MAX, so the old ones would keep the new ones out and go on
-- being served. Each is retired, as the serve check retires one the rules
-- changed under (reason 'rules_changed'): its row, its attempts and what they
-- counted for all stay. A Daily puzzle keeps its day, and the Hall of Fame's
-- are replaced by the server as it starts (R8366000).
--
-- Apply order: 0001 (profiles) -> ... -> 0130 -> 0131 (this file).
-- Safe to re-apply: it touches only puzzles not retired yet.
-- ============================================================================

update public.puzzles
   set retired_at = (extract(epoch from now()) * 1000)::bigint,
       retired_reason = 'rules_changed'
 where kind = 'generated'
   and tier = 'hard'
   and generator_version < 6
   and retired_at is null;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated, service_role: as 0124 left them; this file changes
-- rows alone.
-- ============================================================================
