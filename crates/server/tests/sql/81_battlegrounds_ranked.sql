-- §18.13, migrations 0137 and 0152 (R9257000, R9257001, #9257): one ticket an account, a ladder bot's one live seat, what
-- a rating row may hold, and what an account's deletion takes. The block that writes is rolled back. The client's
-- refusal on the tables is 02_rls_as_client.sql's CHECK 3; their RLS is 01's.
\set ON_ERROR_STOP on

\echo '### R9257000: one ticket an account, one live seat a ladder bot ###'
\echo '### R9257001: a rating row, and what a game did to a seat ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9257000-0000-4000-8000-000000000001', 'bgr-a@example.test', now());
insert into public.profiles (id, kind, status)
values ('b9257000-0000-4000-8000-0000000000b0', 'bot', 'active');
do $$
declare
  a constant uuid := 'b9257000-0000-4000-8000-000000000001';
  bot constant uuid := 'b9257000-0000-4000-8000-0000000000b0';
  first constant uuid := 'd9257000-0000-4000-8000-000000000001';
  next constant uuid := 'd9257000-0000-4000-8000-000000000002';
  bad text;
begin
  insert into public.battlegrounds_tickets (id, profile_id, rating, enqueued_at)
  values (gen_random_uuid(), a, 1000, now());
  if exists (select 1 from public.battlegrounds_tickets where profile_id = a and not ranked) then
    raise exception 'FAIL (R10421000): a ticket is unranked by default';
  end if;
  begin
    insert into public.battlegrounds_tickets (id, profile_id, rating, enqueued_at)
    values (gen_random_uuid(), a, 1000, now());
    raise exception 'FAIL (R9257000): an account holds two tickets';
  exception when unique_violation then
    raise notice 'OK (R9257000): one ticket an account (%)', sqlstate;
  end;

  -- Vacuity guard: a game of a person and a ladder bot is taken, unranked unless it says so.
  insert into public.battlegrounds_games (id, content_version, state, created_at, saved_at)
  values (first, 'v', '\x01', now(), now()), (next, 'v', '\x01', now(), now());
  insert into public.battlegrounds_seats (game_id, seat, profile_id, bot, bot_profile_id)
  values (first, 0, a, false, null), (first, 1, null, true, bot);
  if exists (select 1 from public.battlegrounds_games where id = first and ranked) then
    raise exception 'FAIL (R9257001): a game is ranked by default';
  end if;
  begin
    insert into public.battlegrounds_seats (game_id, seat, bot, bot_profile_id) values (next, 0, true, bot);
    raise exception 'FAIL (R9257000): a ladder bot took a second live seat';
  exception when unique_violation then
    raise notice 'OK (R9257000): one live seat a ladder bot (%)', sqlstate;
  end;

  insert into public.battlegrounds_ratings (profile_id, rating, deviation, volatility, games, top_places)
  values (a, 1200.5, 90, 0.06, 6, 4), (bot, 1000, 350, 0.06, 0, 0);
  foreach bad in array array[
    $q$update public.battlegrounds_seats set bot_profile_id = $2 where game_id = $1 and seat = 0$q$,
    $q$update public.battlegrounds_seats set rating_before = 1000 where game_id = $1 and seat = 1$q$,
    $q$update public.battlegrounds_seats set rating_before = 1000, rating_after = 1010 where game_id = $1 and seat = 1$q$,
    $q$update public.battlegrounds_ratings set top_places = games + 1 where $1 is not null and profile_id = $2$q$,
    $q$update public.battlegrounds_ratings set games = -1 where $1 is not null and profile_id = $2$q$,
    $q$update public.battlegrounds_ratings set deviation = 0 where $1 is not null and profile_id = $2$q$,
    $q$update public.battlegrounds_ratings set volatility = 0 where $1 is not null and profile_id = $2$q$
  ] loop
    begin
      execute bad using first, bot;
      raise exception 'FAIL (R9257001): a row took: %', bad;
    exception when check_violation then
      raise notice 'OK (R9257001): refused: %', bad;
    end;
  end loop;

  -- A rated end, and the deletion that then takes the ticket and the rating and leaves the seat.
  update public.battlegrounds_seats set over = true, place = seat + 1, rating_before = 1000, rating_after = 1010
   where game_id = first;
  delete from auth.users where id = a;
  if exists (select 1 from public.battlegrounds_tickets where profile_id = a)
     or exists (select 1 from public.battlegrounds_ratings where profile_id = a) then
    raise exception 'FAIL (R9257001): a deleted account left a ticket or a rating';
  end if;
  if (select count(*) from public.battlegrounds_seats where game_id = first and rating_after = 1010) <> 2 then
    raise exception 'FAIL (R9257001): the finished seats changed with the deletion';
  end if;
  raise notice 'OK (R9257001): a deletion takes the ticket and the rating, and leaves the seat';
end $$;
rollback;
