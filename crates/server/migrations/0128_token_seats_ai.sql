-- ============================================================================
-- Migration 0128: a bot token's seat is the AI's in the play telemetry
-- (SPEC §9.11; R8803000; issue #8803)
-- ============================================================================
-- Until now a seat a player's bot token drove was filed `human`, since its
-- account is a person's, so the fits read programs as people. The server now
-- writes `ai`; this re-marks the rows already stored.
--
-- 1. public.action_timings, 2. public.emote_events, 3. public.match_signals:
--    `pilot` becomes 'ai' where the match froze the row's own seat (`p1` is
--    loadout 0, `p2` loadout 1) as `automated` (R7859002). `automated` is
--    written only when true and `loadouts` is null before 0061, so neither
--    a person's seat nor an older match is touched.
--
-- Game records and the totals folded from them stay as they are: a condensed
-- total cannot be split after the fact. The old server serves until the new
-- one is healthy, so a token's game that ends in between still reads 'human'.
--
-- Apply order: 0001 -> ... -> 0127 -> 0128 (this file).
-- Safe to re-apply: a row already 'ai' is left alone.
-- ============================================================================

update public.action_timings t
   set pilot = 'ai'
  from public.matches m
 where m.id = t.match_id
   and t.pilot = 'human'
   and m.loadouts -> (case t.seat when 'p1' then 0 else 1 end) -> 'automated' = 'true'::jsonb;

update public.emote_events t
   set pilot = 'ai'
  from public.matches m
 where m.id = t.match_id
   and t.pilot = 'human'
   and m.loadouts -> (case t.seat when 'p1' then 0 else 1 end) -> 'automated' = 'true'::jsonb;

update public.match_signals t
   set pilot = 'ai'
  from public.matches m
 where m.id = t.match_id
   and t.pilot = 'human'
   and m.loadouts -> (case t.seat when 'p1' then 0 else 1 end) -> 'automated' = 'true'::jsonb;
