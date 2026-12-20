-- ============================================================================
-- Migration 0122: the development lanes' statistics leave the database
-- (SPEC §11 R8150005; issue #8150)
-- ============================================================================
-- Each site's development games are in its statistics files now: seeded from
-- this database once (R8150001), folded into by the gather filing (R8150002)
-- and read by the server and every command through DEV_TOTALS_URL, which reads
-- only live rows from here (R8150003). The development rows are almost all of
-- each database and nothing reads them, so they go.
--
--   * Every row with `source = 'dev'` in the seven tables that hold live and
--     development games: card_tallies, card_totals, card_thin_tallies,
--     card_rollups, game_totals, record_totals and game_records.
--   * Every row of game_record_batches: each is a development batch
--     stats-import folded (R1976000); the files keep their own.
--
-- A table with development rows keeps its live rows aside, is truncated and
-- takes them back, so its disk is returned at once rather than at a vacuum: a
-- delete of millions of rows would leave the tables their size. No trigger,
-- generated column or foreign key touches these tables, so the live rows come
-- back as they were. A table with none is left alone.
--
-- It loses data, so a person merges it, and only once both sites read their
-- files: a server with no DEV_TOTALS_URL reads its development games from
-- here, and after this finds none.
--
-- Apply order: ... -> 0121 -> 0122 (this file).
-- This file only deletes. Safe to re-apply: a table with no development row
-- is left alone, and the batches are emptied again.
-- ============================================================================

do $$
declare
  tables constant text[] := array['card_tallies', 'card_totals', 'card_thin_tallies', 'card_rollups',
                                   'game_totals', 'record_totals', 'game_records'];
  t text;
  held boolean;
begin
  foreach t in array tables loop
    execute format('select exists (select 1 from public.%I where source = %L)', t, 'dev') into held;
    if held then
      execute format('create temp table r8150005_live on commit drop as select * from public.%I where source = %L',
                     t, 'live');
      execute format('truncate public.%I', t);
      execute format('insert into public.%I select * from r8150005_live', t);
      drop table r8150005_live;
    end if;
  end loop;
end $$;

truncate public.game_record_batches;
