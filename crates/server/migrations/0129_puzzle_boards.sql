-- ============================================================================
-- Migration 0129: the puzzle leaderboards' missing indexes
-- (SPEC §17.13; R8362000, R8362001; issue #8362)
-- ============================================================================
-- 0124 indexed puzzle_profiles for the ratings, the solved total and each
-- Rush. The boards also rank the dailies solved, in all and by tier, and the
-- puzzles solved by tier, so each of those gets its index too, in the boards'
-- order: best first, the profile breaking ties.
--
-- Apply order: 0001 (profiles) -> ... -> 0128 -> 0129 (this file).
-- Safe to re-apply: `if not exists` throughout.
-- ============================================================================

create index if not exists puzzle_profiles_daily_idx
  on public.puzzle_profiles ((daily_easy + daily_medium + daily_hard) desc, profile_id);
create index if not exists puzzle_profiles_daily_easy_idx on public.puzzle_profiles (daily_easy desc, profile_id);
create index if not exists puzzle_profiles_daily_medium_idx on public.puzzle_profiles (daily_medium desc, profile_id);
create index if not exists puzzle_profiles_daily_hard_idx on public.puzzle_profiles (daily_hard desc, profile_id);
create index if not exists puzzle_profiles_solved_easy_idx on public.puzzle_profiles (solved_easy desc, profile_id);
create index if not exists puzzle_profiles_solved_medium_idx on public.puzzle_profiles (solved_medium desc, profile_id);
create index if not exists puzzle_profiles_solved_hard_idx on public.puzzle_profiles (solved_hard desc, profile_id);

-- ----------------------------------------------------------------------------
-- Closing summary of what this schema lets each role do.
-- ----------------------------------------------------------------------------
-- anon, authenticated, service_role: as 0124 left them; this file adds only
-- indexes.
-- ============================================================================
