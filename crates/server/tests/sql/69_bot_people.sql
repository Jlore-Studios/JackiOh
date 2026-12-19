-- Bots meeting people (migration 0121, SPEC §9.14; R7862003, R7862004, R7862007, R7862009; issue #7862).
-- Runs after 68_bot_arena.sql; profiles 1 and 2 (11111111-…, 22222222-…) are active by then (03 activated
-- them). Each table's checks, keys and cascades. The client's refusal on all six tables is
-- 02_rls_as_client.sql's CHECK 3, with the other server-only tables; their RLS is 01's.
\set ON_ERROR_STOP on

-- Same rules as 01-68: every check raises on failure, every expected refusal is matched on its sqlstate,
-- each check that could pass vacuously carries a guard, and every block that writes is rolled back.

\echo '### R7862009: bot_people_seats names a match or a series, never both or neither, one binding per seat ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7862000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('c', 64), array['play:ranked', 'play:casual'], 1, 9000000000000);
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, started_at, ceiling_at)
values ('e7862000-0000-4000-8000-000000000001', 'live', 'seed-7862',
        '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222',
        '[]', '[]', 'core-1', now(), now() + interval '1 hour');

do $$
begin
  -- Vacuity guard: a binding in range is taken.
  insert into public.bot_people_seats (match_id, profile_id, token_id, kind, created_at)
  values ('e7862000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111',
          'b7862000-0000-4000-8000-000000000001', 'ranked', 10);
  if (select count(*) from public.bot_people_seats
       where match_id = 'e7862000-0000-4000-8000-000000000001') <> 1 then
    raise exception 'FAIL (R7862009): a binding in range was not taken';
  end if;
  begin
    insert into public.bot_people_seats (match_id, profile_id, token_id, kind, created_at)
    values ('e7862000-0000-4000-8000-000000000001', '11111111-1111-1111-1111-111111111111',
            'b7862000-0000-4000-8000-000000000001', 'casual', 11);
    raise exception 'FAIL (R7862009): one seat took a second binding';
  exception when unique_violation then
    raise notice 'OK (R7862009): one binding per seat (%)', sqlstate;
  end;
  begin
    insert into public.bot_people_seats (profile_id, token_id, kind, created_at)
    values ('22222222-2222-2222-2222-222222222222', 'b7862000-0000-4000-8000-000000000001', 'ranked', 12);
    raise exception 'FAIL (R7862009): a binding with neither match nor series was taken';
  exception when check_violation then
    raise notice 'OK (R7862009): a binding names a match or a series (%)', sqlstate;
  end;
  begin
    update public.bot_people_seats set kind = 'arena' where match_id = 'e7862000-0000-4000-8000-000000000001';
    raise exception 'FAIL (R7862009): bot_people_seats took the kind "arena"';
  exception when check_violation then
    raise notice 'OK (R7862009): a kind outside ranked, casual and challenge is refused (%)', sqlstate;
  end;
  -- The match's row going takes the binding with it.
  delete from public.matches where id = 'e7862000-0000-4000-8000-000000000001';
  if exists (select 1 from public.bot_people_seats where match_id = 'e7862000-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R7862009): the binding outlived its match';
  end if;
  raise notice 'OK (R7862009): bot_people_seats checks its game and kind and goes with its match';
end $$;
rollback;

\echo '### R7862004: a token keeps its own rating and season row per ladder, in range, gone with the token ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7862000-0000-4000-8000-000000000002', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('d', 64), array['play:ranked'], 1, 9000000000000);

do $$
begin
  -- Vacuity guard: a row in range on each ladder is taken.
  insert into public.bot_people_ratings (token_id, ladder, profile_id, rating, deviation, volatility, games,
                                         updated_at)
  values ('b7862000-0000-4000-8000-000000000002', 'constructed', '11111111-1111-1111-1111-111111111111',
          1000, 350, 0.06, 0, 10),
         ('b7862000-0000-4000-8000-000000000002', 'random', '11111111-1111-1111-1111-111111111111',
          1000, 350, 0.06, 0, 10);
  insert into public.bot_people_ranks (season_id, ladder, token_id, profile_id, rank, updated_at)
  values ('s-1', 'constructed', 'b7862000-0000-4000-8000-000000000002', '11111111-1111-1111-1111-111111111111',
          '{}'::jsonb, 10);
  if (select count(*) from public.bot_people_ratings
       where token_id = 'b7862000-0000-4000-8000-000000000002') <> 2 then
    raise exception 'FAIL (R7862004): the two ladders'' rows were not taken';
  end if;
  begin
    insert into public.bot_people_ratings (token_id, ladder, profile_id, rating, deviation, volatility,
                                           games, updated_at)
    values ('b7862000-0000-4000-8000-000000000002', 'arena', '11111111-1111-1111-1111-111111111111',
            1000, 350, 0.06, 0, 10);
    raise exception 'FAIL (R7862004): bot_people_ratings took the ladder "arena"';
  exception when check_violation then
    raise notice 'OK (R7862004): a ladder outside constructed and random is refused (%)', sqlstate;
  end;
  begin
    update public.bot_people_ratings set deviation = 0
     where token_id = 'b7862000-0000-4000-8000-000000000002' and ladder = 'random';
    raise exception 'FAIL (R7862004): bot_people_ratings took a deviation of 0';
  exception when check_violation then
    raise notice 'OK (R7862004): a deviation of 0 is refused (%)', sqlstate;
  end;
  begin
    insert into public.bot_people_ranks (season_id, ladder, token_id, profile_id, rank, updated_at)
    values ('s-1', 'constructed', 'b7862000-0000-4000-8000-000000000002',
            '11111111-1111-1111-1111-111111111111', '{}'::jsonb, 11);
    raise exception 'FAIL (R7862004): a token took two season rows on one ladder';
  exception when unique_violation then
    raise notice 'OK (R7862004): one season row per token and ladder (%)', sqlstate;
  end;
  delete from public.bot_tokens where id = 'b7862000-0000-4000-8000-000000000002';
  if exists (select 1 from public.bot_people_ratings where token_id = 'b7862000-0000-4000-8000-000000000002')
     or exists (select 1 from public.bot_people_ranks where token_id = 'b7862000-0000-4000-8000-000000000002') then
    raise exception 'FAIL (R7862004): a token''s ladder rows outlived it';
  end if;
  raise notice 'OK (R7862004): a token''s ladder rows are in range and go with it';
end $$;
rollback;

\echo '### R7862003, R7862007: a ticket''s terms go with it, and one Report bot per match and reporter ###'
begin;
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
values ('b7862000-0000-4000-8000-000000000003', '11111111-1111-1111-1111-111111111111', 'runner',
        repeat('e', 64), array['play:casual'], 1, 9000000000000);
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, started_at, ceiling_at)
values ('e7862000-0000-4000-8000-000000000002', 'live', 'seed-7862-b',
        '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222',
        '[]', '[]', 'core-1', now(), now() + interval '1 hour');
insert into public.tickets (profile_id, slot, rating, frozen_deck, catalog_version)
values ('11111111-1111-1111-1111-111111111111', 1, 1000, '[]'::jsonb, 'core-1')
returning id as people_ticket \gset
select set_config('people.ticket', :'people_ticket', false) as ticket \gset

do $$
declare
  ticket uuid := current_setting('people.ticket')::uuid;
begin
  -- Vacuity guard: the terms and a report are taken.
  insert into public.queue_ticket_terms (ticket_id, ranked, token_id, ip_hash)
  values (ticket, false, 'b7862000-0000-4000-8000-000000000003', 'ip-1');
  insert into public.bot_reports (match_id, reporter_id, token_id, created_at)
  values ('e7862000-0000-4000-8000-000000000002', '22222222-2222-2222-2222-222222222222',
          'b7862000-0000-4000-8000-000000000003', 10);
  if not exists (select 1 from public.queue_ticket_terms where ticket_id = ticket)
     or not exists (select 1 from public.bot_reports where match_id = 'e7862000-0000-4000-8000-000000000002') then
    raise exception 'FAIL (R7862003, R7862007): the rows in range were not taken';
  end if;
  begin
    insert into public.bot_reports (match_id, reporter_id, token_id, created_at)
    values ('e7862000-0000-4000-8000-000000000002', '22222222-2222-2222-2222-222222222222',
            'b7862000-0000-4000-8000-000000000003', 11);
    raise exception 'FAIL (R7862007): a second report of one match by one person was stored';
  exception when unique_violation then
    raise notice 'OK (R7862007): one Report bot per match and reporter (%)', sqlstate;
  end;
  delete from public.tickets where id = ticket;
  if exists (select 1 from public.queue_ticket_terms where ticket_id = ticket) then
    raise exception 'FAIL (R7862003): a ticket''s terms outlived it';
  end if;
  raise notice 'OK (R7862003): a ticket''s terms go with it';
end $$;
rollback;
