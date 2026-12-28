-- ============================================================================
-- Migration 0138: the puzzles generated before version 8 are retired
-- (SPEC §17.8; R9689006; issue #9689)
-- ============================================================================
-- Version 8 of the puzzle generator deals longer puzzles at every tier
-- (R9689000). The pool counts every unretired puzzle against
-- PUZZLE_POOL_TIER_MAX, so the old ones would keep the new ones out and go on
-- being served. Each is retired, as the serve check retires one the rules
-- changed under (reason 'rules_changed'): its row, its attempts and what they
-- counted for all stay. A Daily puzzle keeps its day, and the Hall of Fame's
-- are replaced by the server as it starts (R8366000).
--
-- Apply order: 0001 (profiles) -> ... -> 0137 -> 0138 (this file).
-- Safe to re-apply: it touches only puzzles not retired yet.
-- ============================================================================

update public.puzzles
   set retired_at = (extract(epoch from now()) * 1000)::bigint,
       retired_reason = 'rules_changed'
 where kind = 'generated'
   and generator_version < 8
   and retired_at is null;

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated, service_role: as 0124 left them; this file changes
-- rows alone.
-- ============================================================================
