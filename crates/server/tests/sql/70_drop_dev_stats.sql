-- The development lanes' statistics leave the database (migration 0122, R8150005, issue #8150): every
-- `source = 'dev'` row of the seven tables holding both sources, and every batch. Runs after
-- 69_bot_people.sql, with every migration applied.
\set ON_ERROR_STOP on

-- Same rules as 01-69: every check raises on failure (`raise exception 'FAIL (R8150005): …'`), each check
-- that could pass vacuously carries a guard, and every block that writes runs inside a transaction that
-- is rolled back.

\echo '### R8150005: 0122 deletes every development row and batch, keeps every live row whole, and re-applies ###'
begin;
do $$
declare
  t text;
  n int;
begin
  insert into public.card_tallies (patch, source, mode, pilot, card, in_deck_games) values
    ('v9.8.1', 'dev', 'random', 'ai', 'core-001', 5), ('v9.8.1', 'live', 'bo1', 'human', 'core-001', 3);
  insert into public.card_totals (patch, source, mode, pilot, card, turns) values
    ('v9.8.1', 'dev', 'random', 'ai', 'core-001', '{}'), ('v9.8.1', 'live', 'bo1', 'human', 'core-001', '{"3": [7, 2]}');
  insert into public.card_thin_tallies (patch, source, mode, pilot, card) values
    ('v9.8.0', 'dev', 'random', 'ai', 'core-001'), ('v9.8.0', 'live', 'bo1', 'human', 'core-001');
  insert into public.card_rollups (patch, source, mode, pilot, card, in_deck_games) values
    ('v9.8.0', 'dev', 'random', 'ai', 'core-001', 9), ('v9.8.0', 'live', 'bo1', 'human', 'core-001', 4);
  insert into public.game_totals (patch, source, mode, p1_pilot, p2_pilot, total) values
    ('v9.8.1', 'dev', 'random', 'ai', 'ai', '{"games": 5}'),
    ('v9.8.1', 'live', 'bo1', 'human', 'ai', '{"games": 3}');
  insert into public.record_totals (patch, source, mode, p1_pilot, p2_pilot, records) values
    ('v9.8.1', 'dev', 'random', 'ai', 'ai', 5), ('v9.8.1', 'live', 'bo1', 'human', 'ai', 3);
  -- Folded, their detail purged (R1044001), as the records the gather lane left in staging are.
  insert into public.game_records (id, source, mode, patch, record, folded) values
    ('dev:r8150005:1', 'dev', 'random', 'v9.8.1', null, true),
    ('m-r8150005-1', 'live', 'bo1', 'v9.8.1', null, true);
  insert into public.game_record_batches (batch, records) values (repeat('a', 64), 5), (repeat('b', 64), 0);

  foreach t in array array['card_tallies', 'card_totals', 'card_thin_tallies', 'card_rollups', 'game_totals',
                           'record_totals', 'game_records'] loop
    execute format('select count(*) from public.%I where source = %L', t, 'dev') into n;
    if n <> 1 then
      raise exception 'FAIL (R8150005): % holds % development rows for 0122 to delete, not 1; the check proves nothing', t, n;
    end if;
  end loop;
end $$;

\i /tmp/0122_drop_dev_stats.sql

do $$
declare
  t text;
  n int;
begin
  foreach t in array array['card_tallies', 'card_totals', 'card_thin_tallies', 'card_rollups', 'game_totals',
                           'record_totals', 'game_records'] loop
    execute format('select count(*) from public.%I where source = %L', t, 'dev') into n;
    if n <> 0 then
      raise exception 'FAIL (R8150005): 0122 left % development rows in %', n, t;
    end if;
    execute format('select count(*) from public.%I where source = %L', t, 'live') into n;
    if n <> 1 then
      raise exception 'FAIL (R8150005): % holds % live rows after 0122, not the 1 it held', t, n;
    end if;
  end loop;
  if exists (select 1 from public.game_record_batches) then
    raise exception 'FAIL (R8150005): 0122 left a development batch';
  end if;
  if (select in_deck_games from public.card_tallies where source = 'live') <> 3
     or (select turns from public.card_totals where source = 'live') is distinct from '{"3": [7, 2]}'::jsonb
     or (select in_deck_games from public.card_rollups where source = 'live') <> 4
     or (select total from public.game_totals where source = 'live') is distinct from '{"games": 3}'::jsonb
     or (select records from public.record_totals where source = 'live') <> 3
     or (select id from public.game_records where source = 'live') <> 'm-r8150005-1' then
    raise exception 'FAIL (R8150005): a live row came back from 0122 changed';
  end if;
end $$;

-- Safe to re-apply: no development row is left, and the live rows stay.
\i /tmp/0122_drop_dev_stats.sql
do $$
begin
  if (select count(*) from public.card_tallies) <> 1 or (select count(*) from public.game_records) <> 1 then
    raise exception 'FAIL (R8150005): 0122 applied again changed the live rows';
  end if;
  raise notice 'OK (R8150005): 0122 deletes every development row and batch, keeps the live rows whole, and re-applies';
end $$;
rollback;
