-- An account becomes active without a code (migration 0151, SPEC §9.4; #10423): app.activate_account's answers, its
-- grant, the limit on one address and the operator's pause. Runs after every migration.
\set ON_ERROR_STOP on

-- Same rules as 01-89: every check raises on failure, and every block runs inside a transaction that is rolled back.

\echo '### R10423000: an activation grants once, and only a pending account with a confirmed email has one ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('e0423000-0000-4000-8000-000000000001', 'r10423000-good@example.test', now()),
       ('e0423000-0000-4000-8000-000000000002', 'r10423000-unconfirmed@example.test', null),
       ('e0423000-0000-4000-8000-000000000003', 'r10423000-banned@example.test', now());
insert into public.profiles (id, kind, status) values ('e0423000-0000-4000-8000-000000000004', 'device', 'pending');
do $$
declare
  good  constant uuid := 'e0423000-0000-4000-8000-000000000001';
  cases text[][] := array[
    ['e0423000-0000-4000-8000-000000000001', 'ok'],
    ['e0423000-0000-4000-8000-000000000001', 'not_pending'],
    ['e0423000-0000-4000-8000-000000000002', 'email_unverified'],
    ['e0423000-0000-4000-8000-000000000003', 'not_pending'],
    -- A device account, which has no sign-in, and nobody.
    ['e0423000-0000-4000-8000-000000000004', 'not_pending'],
    ['e0423000-0000-4000-8000-000000000005', 'not_pending']];
  answered text;
  grants   bigint;
  n        bigint;
begin
  update public.profiles set status = 'banned' where id = 'e0423000-0000-4000-8000-000000000003';
  for i in 1 .. array_length(cases, 1) loop
    answered := app.activate_account(cases[i][1]::uuid, 'ip-r10423000', 100, 200);
    if answered is distinct from cases[i][2] then
      raise exception 'FAIL (R10423000): case % answered "%", expected %', i, answered, cases[i][2];
    end if;
  end loop;

  if not exists (select 1 from public.profiles where id = good and status = 'active' and activated_at is not null) then
    raise exception 'FAIL (R10423000): the good account is not active';
  end if;
  select count(*) into grants from public.collection_grants where profile_id = good and reason = 'launch';
  select count(*) into n from public.collection where profile_id = good;
  if grants = 0 or grants <> n then
    raise exception 'FAIL (R10423000): % launch grants for % cards owned', grants, n;
  end if;
  if (select count(*) from public.account_activations where ip_hash = 'ip-r10423000') <> 1 then
    raise exception 'FAIL (R10423000): a refused activation is on record';
  end if;
  if exists (select 1 from public.profiles where id::text like 'e0423000-%' and id <> good and status = 'active') then
    raise exception 'FAIL (R10423000): a refused account became active';
  end if;
  raise notice 'OK (R10423000): one activation, % starter cards once, 5 refusals', grants;
end $$;
rollback;

\echo '### R10423002: an address makes its hour''s accounts and no more, and another address its own ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
select ('e0423002-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'r10423002-' || n || '@example.test', now()
  from generate_series(1, 5) as n;
do $$
declare
  ids      uuid[] := array(select id from auth.users where email like 'r10423002-%' order by id);
  answered text;
begin
  -- Not counted: another address's, and this one's of more than an hour ago.
  insert into public.account_activations (ip_hash, at)
  select 'ip-r10423002-spray-' || n, now() from generate_series(1, 1000) as n;
  insert into public.account_activations (ip_hash, at) values ('ip-r10423002', now() - interval '61 minutes');

  for i in 1..3 loop
    answered := app.activate_account(ids[i], 'ip-r10423002', 3, 100);
    if answered is distinct from 'ok' then
      raise exception 'FAIL (R10423002): activation % of 3 answered "%", expected ok', i, answered;
    end if;
  end loop;
  answered := app.activate_account(ids[4], 'ip-r10423002', 3, 100);
  if answered is distinct from 'rate_limited_ip' then
    raise exception 'FAIL (R10423002): the one past the limit answered "%", expected rate_limited_ip', answered;
  end if;
  if (select status from public.profiles where id = ids[4]) <> 'pending' then
    raise exception 'FAIL (R10423002): the refused account is not pending';
  end if;
  answered := app.activate_account(ids[4], 'ip-r10423002-other', 3, 100);
  if answered is distinct from 'ok' then
    raise exception 'FAIL (R10423002): another address answered "%", expected ok', answered;
  end if;
  raise notice 'OK (R10423002): 3 from one address, the 4th refused there and let in from another';
end $$;
rollback;

\echo '### R10423002: and its day''s accounts and no more, until the day has passed ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
select ('e0423002-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'r10423002-' || n || '@example.test', now()
  from generate_series(1, 2) as n;
do $$
declare
  ids      uuid[] := array(select id from auth.users where email like 'r10423002-%' order by id);
  answered text;
begin
  -- Two of the day's three places are spent, outside the hour; the last row is a day old and not counted.
  insert into public.account_activations (ip_hash, at)
  values ('ip-r10423002-day', now() - interval '2 hours'),
         ('ip-r10423002-day', now() - interval '23 hours 59 minutes'),
         ('ip-r10423002-day', now() - interval '24 hours 1 minute');

  answered := app.activate_account(ids[1], 'ip-r10423002-day', 100, 3);
  if answered is distinct from 'ok' then
    raise exception 'FAIL (R10423002): the day''s last place answered "%", expected ok', answered;
  end if;
  answered := app.activate_account(ids[2], 'ip-r10423002-day', 100, 3);
  if answered is distinct from 'rate_limited_ip_day' then
    raise exception 'FAIL (R10423002): the one past the day''s limit answered "%", expected rate_limited_ip_day', answered;
  end if;
  answered := app.activate_account(ids[2], 'ip-r10423002-day', 1, 3);
  if answered is distinct from 'rate_limited_ip_day' then
    raise exception 'FAIL (R10423002): with the hour spent too it answered "%", expected the day''s refusal', answered;
  end if;
  if (select status from public.profiles where id = ids[2]) <> 'pending' then
    raise exception 'FAIL (R10423002): the account the day refused is not pending';
  end if;

  update public.account_activations set at = at - interval '1 day' where ip_hash = 'ip-r10423002-day';
  answered := app.activate_account(ids[2], 'ip-r10423002-day', 100, 3);
  if answered is distinct from 'ok' then
    raise exception 'FAIL (R10423002): the next day answered "%", expected ok', answered;
  end if;
  raise notice 'OK (R10423002): the day''s last place taken, the next refused, and let in the next day';
end $$;
rollback;

\echo '### R10423003: only the operator pauses new accounts, and the pause touches nothing ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('e0423003-0000-4000-8000-000000000001', 'r10423003@example.test', now());
do $$
declare
  who      constant uuid := 'e0423003-0000-4000-8000-000000000001';
  answered text;
begin
  if (app.setting('new_accounts_enabled') #>> '{}') is distinct from 'true' then
    raise exception 'FAIL (R10423003): new accounts are not on to begin with';
  end if;
  update app.settings set value = 'false'::jsonb where key = 'new_accounts_enabled';
  answered := app.activate_account(who, 'ip-r10423003', 100, 200);
  if answered is distinct from 'paused' then
    raise exception 'FAIL (R10423003): with new accounts paused it answered "%"', answered;
  end if;
  if (select status from public.profiles where id = who) <> 'pending'
     or exists (select 1 from public.account_activations where ip_hash = 'ip-r10423003') then
    raise exception 'FAIL (R10423003): the paused activation left something behind';
  end if;
  update app.settings set value = 'true'::jsonb where key = 'new_accounts_enabled';
  answered := app.activate_account(who, 'ip-r10423003', 100, 200);
  if answered is distinct from 'ok' then
    raise exception 'FAIL (R10423003): with new accounts on again it answered "%"', answered;
  end if;
  raise notice 'OK (R10423003): paused, then on again';
end $$;
rollback;
