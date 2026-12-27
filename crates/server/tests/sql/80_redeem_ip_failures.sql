-- §9.4 step 3, migration 0134 (R9578000, #9578): a redemption that worked does not count against its address, and
-- 21 that failed still block the next. Every attempt goes through app.redeem_invite_code, so the function writes
-- `succeeded`, not this file. Run after every migration and rolled back.
\set ON_ERROR_STOP on

\echo '### R9578000: only failed attempts count against an address ###'
begin;
insert into public.invite_codes (code_hash, label, max_uses) values ('hash-r9578000', 'r9578000', 99);
insert into auth.users (id, email, email_confirmed_at)
select ('e9578000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'r9578000-' || n || '@example.test', now()
  from generate_series(1, 47) as n;
do $$
declare
  answered text;
  n int;
begin
  for i in 1..25 loop
    answered := app.redeem_invite_code(
      ('e9578000-0000-4000-8000-' || lpad(i::text, 12, '0'))::uuid, 'hash-r9578000', 'ip-r9578000');
    if answered is distinct from 'ok' then
      raise exception 'FAIL (R9578000): good redemption % from one address answered "%", expected ok', i, answered;
    end if;
  end loop;
  -- Vacuity guard: all 25 are on record against the address, inside the hour.
  select count(*) into n from public.code_attempts
   where ip_hash = 'ip-r9578000' and succeeded and at > now() - interval '1 hour';
  if n <> 25 then
    raise exception 'FAIL (R9578000): % successful attempts on record, expected 25', n;
  end if;
  raise notice 'OK (R9578000): 25 good redemptions from one address';

  for i in 26..46 loop
    answered := app.redeem_invite_code(
      ('e9578000-0000-4000-8000-' || lpad(i::text, 12, '0'))::uuid, 'hash-r9578000-missing', 'ip-r9578000');
    if answered is distinct from 'invalid_code' then
      raise exception 'FAIL (R9578000): failure % from one address answered "%", expected invalid_code', i - 25, answered;
    end if;
  end loop;
  answered := app.redeem_invite_code('e9578000-0000-4000-8000-000000000047', 'hash-r9578000', 'ip-r9578000');
  if answered is distinct from 'rate_limited_ip' then
    raise exception 'FAIL (R9578000): after 21 failures the address answered "%", expected rate_limited_ip', answered;
  end if;
  raise notice 'OK (R9578000): 21 failures block the next';
end $$;
rollback;
