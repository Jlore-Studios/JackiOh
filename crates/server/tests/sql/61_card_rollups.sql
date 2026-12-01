-- The card totals of the versions rolled up (migration 0107, SPEC §9.11, R5368000). Runs after
-- 60_card_tallies.sql. The client's refusal on both tables is 02_rls_as_client.sql's CHECK 3, with the other
-- server-only tables; the roll-up over a fold's rows, and every read before and after it, is the store
-- contract's (`r5368000_a_roll_up_answers_every_read_as_before_and_folds_nothing_twice`).
\set ON_ERROR_STOP on

-- Same rules as 01-60: every check raises on failure and runs inside a rolled-back transaction.
-- Each SPEC §11 row this file proves is named in a `### Rnnn: … ###` heading.

\echo '### R5368000: card_rollups and card_thin_tallies are the server''s alone, and a roll-up''s upserts add every kind of column in place ###'
begin;
do $$
declare
  first   bigint[] := array_fill(0::bigint, array[44]);
  second  bigint[] := array_fill(0::bigint, array[44]);
  r       public.card_rollups;
  h       public.card_thin_tallies;
  t       text;
  n       bigint;
begin
  foreach t in array array['card_rollups', 'card_thin_tallies'] loop
    if not (select c.relrowsecurity from pg_class c where c.oid = ('public.' || t)::regclass) then
      raise exception 'FAIL (R5368000): % has RLS off', t;
    end if;
    if exists (select 1 from pg_policies where schemaname = 'public' and tablename = t) then
      raise exception 'FAIL (R5368000): a policy is on %, so a client could reach it', t;
    end if;
  end loop;
  -- A rolled row is added to by every version of its play version; a thin row is written once.
  if not coalesce((select c.reloptions from pg_class c where c.oid = 'public.card_rollups'::regclass)
                  @> array['fillfactor=80'], false) then
    raise exception 'FAIL (R5368000): card_rollups keeps no room on its pages for a roll-up''s updates (fillfactor)';
  end if;

  first[1] := 2; first[2] := -5; first[44] := 4;
  second[1] := 1; second[2] := 7; second[44] := 1;

  -- Two versions of one play version rolled up, as `stats_totals_roll_up` in db/pg.rs writes them: the
  -- tallies added into the row filed under the play version's first version (one column of each kind here),
  -- then its drills written whole.
  insert into public.card_rollups (patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  values ('v9.9.0', 'live', 'bo1', 'human', 'core-001', 3, first, 1,
          '{"variants": {"one": {"radiant": {"games": 1, "wins": 1, "draws": 0}}}}')
  on conflict (patch, source, mode, pilot, card)
  do update set in_deck_games = public.card_rollups.in_deck_games + excluded.in_deck_games,
                swing_played = app.card_tallies_sums_add(public.card_rollups.swing_played, excluded.swing_played),
                swing_held = public.card_rollups.swing_held + excluded.swing_held,
                choices = app.card_tallies_jsonb_add(public.card_rollups.choices, excluded.choices);
  insert into public.card_rollups (patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  values ('v9.9.0', 'live', 'bo1', 'human', 'core-001', 4, second, 2,
          '{"variants": {"one": {"radiant": {"games": 2, "wins": 0, "draws": 1}}}}')
  on conflict (patch, source, mode, pilot, card)
  do update set in_deck_games = public.card_rollups.in_deck_games + excluded.in_deck_games,
                swing_played = app.card_tallies_sums_add(public.card_rollups.swing_played, excluded.swing_played),
                swing_held = public.card_rollups.swing_held + excluded.swing_held,
                choices = app.card_tallies_jsonb_add(public.card_rollups.choices, excluded.choices);
  insert into public.card_rollups (patch, source, mode, pilot, card, turns, co)
  values ('v9.9.0', 'live', 'bo1', 'human', 'core-001', '{"3": [7, 2]}', '{"core-002": [7, 2, "m-1", 0, 1]}')
  on conflict (patch, source, mode, pilot, card)
  do update set turns = excluded.turns, co = excluded.co;

  select count(*) into n from public.card_rollups where patch = 'v9.9.0';
  if n <> 1 then
    raise exception 'FAIL (R5368000): the two versions left % rolled rows under one key, expected 1', n;
  end if;
  select * into r from public.card_rollups where patch = 'v9.9.0';
  if r.in_deck_games <> 7 or r.swing_held <> 3 then
    raise exception 'FAIL (R5368000): the counts read % and %, expected 3 + 4 and 1 + 2', r.in_deck_games, r.swing_held;
  end if;
  if cardinality(r.swing_played) <> 44 or r.swing_played[1] <> 3 or r.swing_played[2] <> 2 or r.swing_played[44] <> 5 then
    raise exception 'FAIL (R5368000): the sums were not added slot by slot: %', r.swing_played;
  end if;
  if r.choices #>> '{variants,one,radiant,games}' <> '3' or r.choices #>> '{variants,one,radiant,draws}' <> '1' then
    raise exception 'FAIL (R5368000): the choices were not added key by key: %', r.choices;
  end if;
  if r.turns is distinct from '{"3": [7, 2]}'::jsonb or r.co #>> '{core-002,0}' <> '7' then
    raise exception 'FAIL (R5368000): the drills read % and %, expected those written last', r.turns, r.co;
  end if;
  -- A row the drills' write made alone holds no tally and empty drills until written.
  insert into public.card_rollups (patch, source, mode, pilot, card)
  values ('v9.9.0', 'dev', 'random', 'ai', 'core-002');
  if (select turns from public.card_rollups where patch = 'v9.9.0' and card = 'core-002') is distinct from '{}'::jsonb
     or (select in_deck_games from public.card_rollups where patch = 'v9.9.0' and card = 'core-002') <> 0 then
    raise exception 'FAIL (R5368000): a rolled row''s defaults are no tally and no drills';
  end if;

  -- The thin rows, a version each: its breakdowns added with `+`, as a record folded under a rolled version
  -- later is rolled up beside them.
  for i in 1..2 loop
    insert into public.card_thin_tallies (patch, source, mode, pilot, card, in_deck_games, played_wins)
    values ('v9.9.1', 'live', 'bo3', 'ai', 'core-001', 5, i)
    on conflict (patch, source, mode, pilot, card)
    do update set in_deck_games = public.card_thin_tallies.in_deck_games + excluded.in_deck_games,
                  played_wins = public.card_thin_tallies.played_wins + excluded.played_wins;
  end loop;
  select * into h from public.card_thin_tallies where patch = 'v9.9.1';
  if h.in_deck_games <> 10 or h.played_wins <> 3 or h.seen_radiant_draws <> 0 then
    raise exception 'FAIL (R5368000): the thin row reads %, % and %, expected 10, 3 and 0',
      h.in_deck_games, h.played_wins, h.seen_radiant_draws;
  end if;
  if exists (select 1 from information_schema.columns
              where table_schema = 'public' and table_name = 'card_thin_tallies'
                and (column_name like 'swing%' or column_name like 'created_swing%'
                     or column_name in ('choices', 'turns', 'co'))) then
    raise exception 'FAIL (R5368000): card_thin_tallies holds more than the breakdowns';
  end if;

  -- The keys and the sums hold as card_tallies' do.
  begin
    insert into public.card_rollups (patch, source, mode, pilot, card, created_swing_facing)
    values ('v9.9.0', 'dev', 'random', 'ai', 'core-003', array_fill(0::bigint, array[43]));
    raise exception 'FAIL (R5368000): a rolled sums column of 43 slots was kept';
  exception
    when check_violation then null;
  end;
  begin
    insert into public.card_rollups (patch, source, mode, pilot, card)
    values ('v9.9.0', 'practice', 'random', 'ai', 'core-003');
    raise exception 'FAIL (R5368000): a rolled total was filed under the source practice';
  exception
    when check_violation then null;
  end;
  begin
    insert into public.card_thin_tallies (patch, source, mode, pilot, card)
    values ('v9.9.1', 'live', 'bo2', 'human', 'core-003');
    raise exception 'FAIL (R5368000): a thin row was filed under the mode bo2';
  exception
    when check_violation then null;
  end;
  begin
    insert into public.card_thin_tallies (patch, source, mode, pilot, card)
    values ('v9.9.1', 'live', 'bo1', 'robot', 'core-003');
    raise exception 'FAIL (R5368000): a thin row was filed under the pilot robot';
  exception
    when check_violation then null;
  end;
  raise notice 'OK (R5368000): both tables are the server''s alone, and a roll-up adds every kind of column in place';
end $$;
rollback;

\echo '### R5368000: 0107 re-applies over rows of its own and changes none ###'
begin;
insert into public.card_rollups (patch, source, mode, pilot, card, in_deck_games, turns)
values ('v9.9.0', 'live', 'bo1', 'human', 'core-001', 5, '{"3": [5, 2]}');
insert into public.card_thin_tallies (patch, source, mode, pilot, card, played_games)
values ('v9.9.1', 'live', 'bo1', 'human', 'core-001', 4);
-- What run.sh's apply_migration filters, a re-run's "already exists, skipping", is quieted here.
set local client_min_messages = warning;
\i /tmp/0107_card_rollups.sql
set local client_min_messages = notice;
do $$
begin
  if (select count(*) from public.card_rollups) <> 1
     or (select in_deck_games from public.card_rollups where patch = 'v9.9.0') <> 5
     or (select turns from public.card_rollups where patch = 'v9.9.0') is distinct from '{"3": [5, 2]}'::jsonb then
    raise exception 'FAIL (R5368000): re-applying 0107 changed the rolled rows';
  end if;
  if (select count(*) from public.card_thin_tallies) <> 1
     or (select played_games from public.card_thin_tallies where patch = 'v9.9.1') <> 4 then
    raise exception 'FAIL (R5368000): re-applying 0107 changed the thin rows';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public'
                and tablename in ('card_rollups', 'card_thin_tallies')) then
    raise exception 'FAIL (R5368000): re-applying 0107 left a policy on a rolled-up table';
  end if;
  raise notice 'OK (R5368000): 0107 re-applies over its own rows and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
