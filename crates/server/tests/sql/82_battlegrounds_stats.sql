-- §18.14, migration 0139 (R9259000, R9259001, R9259004, R9259005, #9259): a game once a history, what a row of the
-- totals may hold, and what the purge and an account's deletion take. The block that writes is rolled back. The
-- client's refusal on the tables is 02_rls_as_client.sql's CHECK 3; their RLS is 01's.
\set ON_ERROR_STOP on

\echo '### R9259000: a game once a history ###'
\echo '### R9259001: a deletion takes the history and leaves the totals ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9259000-0000-4000-8000-000000000001', 'bgs-a@example.test', now()),
       ('b9259000-0000-4000-8000-000000000002', 'bgs-b@example.test', now());
do $$
declare
  a constant uuid := 'b9259000-0000-4000-8000-000000000001';
  b constant uuid := 'b9259000-0000-4000-8000-000000000002';
  game constant uuid := 'd9259000-0000-4000-8000-000000000001';
  bad text;
begin
  insert into public.battlegrounds_games (id, content_version, created_at, saved_at, ended_at, ranked)
  values (game, 'v', now(), now(), now(), true);
  insert into public.battlegrounds_seats (game_id, seat, profile_id, bot, place, over)
  values (game, 0, a, false, 1, true), (game, 1, b, false, 8, true);
  insert into public.battlegrounds_histories
    (profile_id, game_id, ended_at, patch, place, hero, finish, rating_before, rating_after)
  values (a, game, now(), 'v0', 1, 'h', '{}', 1000, 1010), (b, game, now(), 'v0', 8, null, '{}', null, null);
  begin
    insert into public.battlegrounds_histories (profile_id, game_id, ended_at, patch, place, finish)
    values (a, game, now(), 'v0', 2, '{}');
    raise exception 'FAIL (R9259000): a history holds a game twice';
  exception when unique_violation then
    raise notice 'OK (R9259000): a game once a history (%)', sqlstate;
  end;
  insert into public.battlegrounds_player_heroes (profile_id, hero, games, places, top_places, firsts)
  values (a, 'h', 1, 1, 1, 1), (b, '', 1, 8, 0, 0);
  insert into public.battlegrounds_card_totals (patch, kind, id, games, places, top_places, firsts, offers, picks)
  values ('v0', 'hero', 'h', 2, 9, 1, 1, 4, 2);

  foreach bad in array array[
    $q$update public.battlegrounds_card_totals set kind = 'lane'$q$,
    $q$update public.battlegrounds_card_totals set picks = offers + 1$q$,
    $q$update public.battlegrounds_card_totals set top_places = games + 1$q$,
    $q$update public.battlegrounds_card_totals set firsts = top_places + 1$q$,
    $q$update public.battlegrounds_card_totals set places = games - 1$q$,
    $q$insert into public.battlegrounds_published_stats (patch, counted, published) values ('v0', 24, 25)$q$,
    $q$update public.battlegrounds_player_heroes set top_places = games + 1$q$,
    $q$update public.battlegrounds_histories set place = 0$q$,
    $q$update public.battlegrounds_histories set rating_after = null where rating_before is not null$q$
  ] loop
    begin
      execute bad;
      raise exception 'FAIL (R9259001): a row took: %', bad;
    exception when check_violation then
      raise notice 'OK (R9259001): refused: %', bad;
    end;
  end loop;

  -- The purge's delete, then the account's.
  delete from public.battlegrounds_games where id = game;
  if exists (select 1 from public.battlegrounds_seats where game_id = game)
     or (select count(*) from public.battlegrounds_histories where game_id = game) <> 2 then
    raise exception 'FAIL (R9259005): the purge left a seat or took a history';
  end if;
  raise notice 'OK (R9259005): a purged game takes its seats and leaves the histories';
  delete from auth.users where id = a;
  if exists (select 1 from public.battlegrounds_histories where profile_id = a)
     or exists (select 1 from public.battlegrounds_player_heroes where profile_id = a) then
    raise exception 'FAIL (R9259001): a deleted account left its history';
  end if;
  if (select count(*) from public.battlegrounds_histories where profile_id = b) <> 1
     or (select games from public.battlegrounds_card_totals where patch = 'v0' and id = 'h') <> 2 then
    raise exception 'FAIL (R9259001): the deletion moved the totals or another history';
  end if;
  raise notice 'OK (R9259001): a deletion takes the history and leaves the totals';
end $$;
rollback;
