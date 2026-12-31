-- Jlore Jlards, a queue mode with a ladder of its own (migration 0147, SPEC §9.5, §9.12, R10375000, R10375001;
-- issue #10375). Runs after 87_jlore_accounts.sql.
\set ON_ERROR_STOP on

-- Same rules as 01-87: every check raises on failure, every expected refusal is matched on its sqlstate and on
-- the constraint it names, and every block runs inside a transaction that is rolled back.

\echo '### R10375000: 0147 over rows that predate it starts every player anew and gives each ladder bot a rating ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1037500-0000-4000-8000-000000000001', 'jlards1@example.test', now());
update public.profiles set rating = 1700, random_rating = 1600
 where id = 'b1037500-0000-4000-8000-000000000001';
-- A bot as a server from before 0147 left it: a rating on the two older ladders alone.
insert into public.bot_ratings (bot_id, format, rating, deviation, volatility, games, updated_at) values
  ('ai-jlards', 'constructed', 1300, 80, 0.06, 40, now()),
  ('ai-jlards', 'random', 1450, 70, 0.07, 30, now());
\i /tmp/0147_jlore_jlards.sql
-- Applied twice, as a run cut off before it was recorded applies it, it keeps what the bot has earned since.
update public.bot_ratings set rating = 1500, games = 1 where bot_id = 'ai-jlards' and format = 'jlards';
\i /tmp/0147_jlore_jlards.sql
do $$
declare
  held record;
begin
  select jlards_rating, jlards_rating_deviation, jlards_rating_volatility into held
    from public.profiles where id = 'b1037500-0000-4000-8000-000000000001';
  if held is distinct from row(1000::float8, 350::float8, 0.06::float8) then
    raise exception 'FAIL (R10375000): a rated player starts the ladder at %, not as a new player', held;
  end if;
  select rating, deviation, volatility, games into held
    from public.bot_ratings where bot_id = 'ai-jlards' and format = 'jlards';
  if held is distinct from row(1500::float8, 350::float8, 0.06::float8, 1) then
    raise exception 'FAIL (R10375000): the bot holds % on the ladder', held;
  end if;
  raise notice 'OK (R10375000): a player starts anew, and a bot from its All Random rating, once';
end $$;
rollback;

\echo '### R10375000: no client role reads or writes the rating (R612) ###'
do $$
declare
  r text;
  c text;
begin
  foreach r in array array['anon', 'authenticated'] loop
    foreach c in array array['jlards_rating', 'jlards_rating_deviation', 'jlards_rating_volatility'] loop
      if has_column_privilege(r, 'public.profiles', c, 'select')
         or has_column_privilege(r, 'public.profiles', c, 'update') then
        raise exception 'FAIL (R10375000): % can reach profiles.%', r, c;
      end if;
    end loop;
  end loop;
  raise notice 'OK (R10375000): the ladder''s rating is the server''s alone';
end $$;

\echo '### R10375000, R10375001: a ticket, a room and a match of the mode, and nothing past it ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b1037500-0000-4000-8000-000000000002', 'jlards2@example.test', now());
do $$
declare
  refused_by text;
begin
  insert into public.tickets (profile_id, rating, mode, frozen_deck, catalog_version, status)
  values ('b1037500-0000-4000-8000-000000000002', 1000, 'jlards', '[]', 'core-1', 'cancelled');
  insert into public.matches (room_code, room_mode, mode, status, seed, p1_profile_id, p1_deck,
                              catalog_version, ceiling_at, jlards_edition)
  values ('JLARDS', 'jlards', 'jlards', 'open', '', 'b1037500-0000-4000-8000-000000000002', '[]', 'core-1',
          now() + interval '1 hour', 1);
  begin
    insert into public.tickets (profile_id, rating, mode, frozen_deck, catalog_version, status)
    values ('b1037500-0000-4000-8000-000000000002', 1000, 'jlord', '[]', 'core-1', 'cancelled');
    raise exception 'FAIL (R10375000): a ticket took a mode that is none';
  exception
    when check_violation then
      get stacked diagnostics refused_by = constraint_name;
      if refused_by <> 'tickets_mode_check' then
        raise exception 'FAIL (R10375000): the ticket was refused by %, not tickets_mode_check', refused_by;
      end if;
  end;
  begin
    insert into public.matches (room_code, room_mode, status, seed, p1_profile_id, p1_deck, catalog_version,
                                ceiling_at, jlards_edition)
    values ('JLARDZ', 'jlards', 'open', '', 'b1037500-0000-4000-8000-000000000002', '[]', 'core-1',
            now() + interval '1 hour', 0);
    raise exception 'FAIL (R10375001): a match took edition 0';
  exception
    when check_violation then
      get stacked diagnostics refused_by = constraint_name;
      if refused_by <> 'matches_jlards_edition_check' then
        raise exception 'FAIL (R10375001): the match was refused by %, not matches_jlards_edition_check', refused_by;
      end if;
  end;
  raise notice 'OK (R10375000, R10375001): the mode is a mode, and its edition a positive number';
end $$;
rollback;
