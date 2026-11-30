-- ============================================================================
-- Migration 0104: the cards table keeps no tag list (SPEC §5, §9.4, issue #5435)
-- ============================================================================
-- Serves SPEC.md §5 (tags) and §9.4 (the catalog), issue #5435 (R5435000).
--
-- Why this exists: `cards_tags_check` (0002) copied the engine's `Tag` union
-- and was put back with each new tag by fifteen migrations, 0010 to 0103, so
-- a new tag without one failed the release's `seed-catalog`. `seed-catalog`,
-- the table's only writer, now checks every tag against the engine's
-- `Tag::ALL` before it connects and refuses an unknown one, naming the card
-- and the tag. No check replaces this one.
--
-- The column stays: 0003's deck rule and 0084's variant rule still read it.
-- No row is rewritten.
--
-- Apply order: 0002 (`public.cards`) -> ... -> 0103 -> 0104 (this file). Safe
-- to re-apply: drop-constraint-if-exists.
-- ============================================================================

alter table public.cards drop constraint if exists cards_tags_check;

-- ----------------------------------------------------------------------------
-- Grants: nothing changes. public.cards keeps 0002's grants and policies.
-- ============================================================================
