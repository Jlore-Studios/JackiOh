-- §9.4, migration 0145 (R10222001, R10222002, #10222): what the Jlore Studios login says of a player is the
-- server's alone, and goes with the account.
\set ON_ERROR_STOP on

\echo '### R10222001: jlore_accounts and profiles.away are server-only, and go with the account ###'
begin;
insert into auth.users (id, email) values ('b1022200-0000-4000-8000-000000000001', null);
insert into public.jlore_accounts (user_id, jlore_id)
values ('b1022200-0000-4000-8000-000000000001', 'abcdefghijklmnopqrstuvwx27');
do $$
declare
  r text;
  p text;
begin
  foreach r in array array['anon', 'authenticated'] loop
    foreach p in array array['select', 'insert', 'update', 'delete'] loop
      if has_table_privilege(r, 'public.jlore_accounts', p) then
        raise exception 'FAIL (R10222001): % may % public.jlore_accounts', r, p;
      end if;
    end loop;
    foreach p in array array['select', 'update'] loop
      if has_column_privilege(r, 'public.profiles', 'away', p) then
        raise exception 'FAIL (R10222002): % may % profiles.away', r, p;
      end if;
    end loop;
  end loop;
  if not (select relrowsecurity from pg_class where oid = 'public.jlore_accounts'::regclass) then
    raise exception 'FAIL (R10222001): row-level security is off';
  end if;
  if (select away from public.profiles where id = 'b1022200-0000-4000-8000-000000000001') then
    raise exception 'FAIL (R10222002): a new account is hidden';
  end if;
  begin
    update public.jlore_accounts set jlore_id = 'Max';
    raise exception 'FAIL (R10222001): a name passed for a Jlore ID';
  exception when check_violation then null;
  end;
  delete from public.profiles where id = 'b1022200-0000-4000-8000-000000000001';
  if not exists (select 1 from public.jlore_accounts) then
    raise exception 'FAIL (R10222002): a deletion that stopped halfway lost whose account it was';
  end if;
  delete from auth.users where id = 'b1022200-0000-4000-8000-000000000001';
  if exists (select 1 from public.jlore_accounts) then
    raise exception 'FAIL (R10222001): the row outlived the account';
  end if;
  raise notice 'OK (R10222001): server-only, and gone with the account';
end $$;
rollback;
