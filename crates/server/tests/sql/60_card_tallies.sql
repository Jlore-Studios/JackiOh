-- The card totals' tallies as integer columns a fold adds to (migration 0106, SPEC §9.11, R5366000). Runs
-- after 59_stats_answers.sql. The client's refusal on the table is 02_rls_as_client.sql's CHECK 3, with the
-- other server-only tables; the back-fill over a fold's rows is the store contract's
-- (`r5366000_the_back_fill_moves_every_total_the_records_folded_before_it`).
\set ON_ERROR_STOP on

-- Same rules as 01-59: every check raises on failure and runs inside a rolled-back transaction.
-- Each SPEC §11 row this file proves is named in a `### Rnnn: … ###` heading.

\echo '### R5366000: card_tallies is the server''s alone, keeps room on its pages, and a fold''s upsert adds every kind of column in place ###'
begin;
do $$
declare
  big     constant bigint := 9223372036854775807;
  first   bigint[] := array_fill(0::bigint, array[44]);
  second  bigint[] := array_fill(0::bigint, array[44]);
  r       public.card_tallies;
  n       bigint;
begin
  if not (select c.relrowsecurity from pg_class c where c.oid = 'public.card_tallies'::regclass) then
    raise exception 'FAIL (R5366000): card_tallies has RLS off';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'card_tallies') then
    raise exception 'FAIL (R5366000): a policy is on card_tallies, so a client could reach it';
  end if;
  if not coalesce((select c.reloptions from pg_class c where c.oid = 'public.card_tallies'::regclass)
                  @> array['fillfactor=80'], false) then
    raise exception 'FAIL (R5366000): card_tallies keeps no room on its pages for a fold''s updates (fillfactor)';
  end if;
  if exists (select 1 from pg_attribute
              where attrelid = 'public.card_totals'::regclass and attname = 'stats' and not attisdropped) then
    raise exception 'FAIL (R5366000): card_totals still holds stats, a copy of the tallies nothing adds to';
  end if;

  -- Bucket -10's pair, bucket 10's pair, the first moment and the cluster.
  first[1] := 2; first[2] := -5; first[39] := 1; first[40] := 3; first[41] := big - 1; first[44] := 4;
  second[1] := 1; second[2] := 7; second[41] := 5; second[44] := 1;

  -- The fold's upsert (`card_tallies_upsert_sql` in db/pg.rs), word for word on one column of each kind: a
  -- breakdown's count, a swing tally's sums, its held-acting turns and the choices. The first makes the row,
  -- the second adds to it.
  insert into public.card_tallies (patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  select k.patch, k.source, k.mode, k.pilot, k.card, k.in_deck_games, k.swing_played::int8[], k.swing_held,
         k.choices::jsonb
    from unnest(array['v9.9.9'], array['live'], array['bo1'], array['human'], array['core-001'],
                array[3]::int4[], array[first::text]::text[], array[1]::int8[],
                array['{"variants": {"one": {"radiant": {"games": 1, "wins": 1, "draws": 0}}},
                        "rolled": {"g": {"outcomes": {"1": {"rolled": {"normal": 1}, "label": "Gain 1"}}}}}']::text[])
      as k(patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  on conflict (patch, source, mode, pilot, card)
  do update set in_deck_games = public.card_tallies.in_deck_games + excluded.in_deck_games,
                swing_played = app.card_tallies_sums_add(public.card_tallies.swing_played, excluded.swing_played),
                swing_held = public.card_tallies.swing_held + excluded.swing_held,
                choices = app.card_tallies_jsonb_add(public.card_tallies.choices, excluded.choices);
  insert into public.card_tallies (patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  select k.patch, k.source, k.mode, k.pilot, k.card, k.in_deck_games, k.swing_played::int8[], k.swing_held,
         k.choices::jsonb
    from unnest(array['v9.9.9'], array['live'], array['bo1'], array['human'], array['core-001'],
                array[4]::int4[], array[second::text]::text[], array[2]::int8[],
                array['{"variants": {"one": {"radiant": {"games": 2, "wins": 0, "draws": 1}},
                                     "two": {"normal": {"games": 1, "wins": 0, "draws": 0}}},
                        "rolled": {"g": {"rolls": {"normal": 2},
                                         "outcomes": {"1": {"rolled": {"normal": 2}, "label": "Gain 2"}}}}}']::text[])
      as k(patch, source, mode, pilot, card, in_deck_games, swing_played, swing_held, choices)
  on conflict (patch, source, mode, pilot, card)
  do update set in_deck_games = public.card_tallies.in_deck_games + excluded.in_deck_games,
                swing_played = app.card_tallies_sums_add(public.card_tallies.swing_played, excluded.swing_played),
                swing_held = public.card_tallies.swing_held + excluded.swing_held,
                choices = app.card_tallies_jsonb_add(public.card_tallies.choices, excluded.choices);

  select count(*) into n from public.card_tallies where patch = 'v9.9.9';
  if n <> 1 then
    raise exception 'FAIL (R5366000): the two folds left % rows under one key, expected 1', n;
  end if;
  select * into r from public.card_tallies where patch = 'v9.9.9';
  if r.in_deck_games <> 7 or r.swing_held <> 3 then
    raise exception 'FAIL (R5366000): the counts read % and %, expected 3 + 4 and 1 + 2', r.in_deck_games, r.swing_held;
  end if;
  if r.in_deck_wins <> 0 or r.swing_acting is not null or r.created_swing_made is not null then
    raise exception 'FAIL (R5366000): a column neither fold named reads %, %, %',
      r.in_deck_wins, r.swing_acting, r.created_swing_made;
  end if;
  if cardinality(r.swing_played) <> 44 or r.swing_played[1] <> 3 or r.swing_played[2] <> 2
     or r.swing_played[39] <> 1 or r.swing_played[40] <> 3 or r.swing_played[44] <> 5 then
    raise exception 'FAIL (R5366000): the sums were not added slot by slot: %', r.swing_played;
  end if;
  if r.swing_played[41] <> big then
    raise exception 'FAIL (R5366000): a moment past the bigint bound reads %, expected it held at the bound',
      r.swing_played[41];
  end if;
  if r.choices #>> '{variants,one,radiant,games}' <> '3' or r.choices #>> '{variants,one,radiant,wins}' <> '1'
     or r.choices #>> '{variants,one,radiant,draws}' <> '1' or r.choices #>> '{variants,two,normal,games}' <> '1' then
    raise exception 'FAIL (R5366000): the choices were not added key by key: %', r.choices;
  end if;
  if r.choices #>> '{rolled,g,outcomes,1,rolled,normal}' <> '3' or r.choices #>> '{rolled,g,rolls,normal}' <> '2' then
    raise exception 'FAIL (R5366000): a rolled outcome''s counts were not added: %', r.choices;
  end if;
  if r.choices #>> '{rolled,g,outcomes,1,label}' <> 'Gain 2' then
    raise exception 'FAIL (R5366000): a rolled outcome reads "%", expected the newest fold''s words (R4707001)',
      r.choices #>> '{rolled,g,outcomes,1,label}';
  end if;
  -- Either side null is no sums and no choices: the other stands.
  if app.card_tallies_sums_add(null, second) is distinct from second
     or app.card_tallies_sums_add(first, null) is distinct from first
     or app.card_tallies_sums_add(null, null) is not null
     or app.card_tallies_jsonb_add(null, '{"a": 1}') is distinct from '{"a": 1}'::jsonb
     or app.card_tallies_jsonb_add('{"a": 1}', null) is distinct from '{"a": 1}'::jsonb then
    raise exception 'FAIL (R5366000): a null side of an addition did not leave the other';
  end if;
  -- The update changed no key column and the page had room, so it stayed on its page.
  if pg_stat_get_xact_tuples_hot_updated('public.card_tallies'::regclass) < 1 then
    raise exception 'FAIL (R5366000): the fold''s update left its page (no HOT update)';
  end if;

  -- A sums column holds every slot or none.
  begin
    insert into public.card_tallies (patch, source, mode, pilot, card, created_swing_facing)
    values ('v9.9.9', 'dev', 'random', 'ai', 'core-002', array_fill(0::bigint, array[43]));
    raise exception 'FAIL (R5366000): a sums column of 43 slots was kept';
  exception
    when check_violation then null;
  end;
  begin
    insert into public.card_tallies (patch, source, mode, pilot, card)
    values ('v9.9.9', 'practice', 'random', 'ai', 'core-002');
    raise exception 'FAIL (R5366000): a card tally was filed under the source practice';
  exception
    when check_violation then null;
  end;
  raise notice 'OK (R5366000): card_tallies is the server''s alone with room on its pages, and a fold adds every kind of column in place';
end $$;
rollback;

\echo '### R5366000: 0106 re-applies over rows of its own and changes none ###'
begin;
insert into public.card_tallies (patch, source, mode, pilot, card, in_deck_games, choices)
values ('v9.9.9', 'live', 'bo1', 'human', 'core-001', 5, '{"variants": {"one": {"normal": {"games": 5, "wins": 2, "draws": 0}}}}');
insert into public.card_totals (patch, source, mode, pilot, card, turns)
values ('v9.9.9', 'live', 'bo1', 'human', 'core-001', '{"3": [5, 2]}');
-- What run.sh's apply_migration filters, a re-run's "already exists, skipping", is quieted here.
set local client_min_messages = warning;
\i /tmp/0106_card_tallies.sql
set local client_min_messages = notice;
do $$
begin
  if (select count(*) from public.card_tallies) <> 1
     or (select in_deck_games from public.card_tallies where patch = 'v9.9.9') <> 5
     or (select choices #>> '{variants,one,normal,games}' from public.card_tallies where patch = 'v9.9.9') <> '5' then
    raise exception 'FAIL (R5366000): re-applying 0106 changed the tallies';
  end if;
  if (select turns from public.card_totals where patch = 'v9.9.9') is distinct from '{"3": [5, 2]}'::jsonb then
    raise exception 'FAIL (R5366000): re-applying 0106 changed the drills';
  end if;
  if exists (select 1 from pg_policies where schemaname = 'public' and tablename = 'card_tallies') then
    raise exception 'FAIL (R5366000): re-applying 0106 left a policy on card_tallies';
  end if;
  raise notice 'OK (R5366000): 0106 re-applies over its own rows and changes none';
end $$;
rollback;

\echo '=== ALL CHECKS RAN ==='
