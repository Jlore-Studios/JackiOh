-- §14.10, migration 0140 (R9898000, #9898): an account is not synthetic until it is marked, and no client role
-- can read the mark or write it.
\set ON_ERROR_STOP on

\echo '### R9898000: the synthetic mark is off by default and server-only ###'
begin;
insert into auth.users (id, email, email_confirmed_at)
values ('b9898000-0000-4000-8000-000000000001', 'synthetic@example.test', now());
do $$
declare
  r text;
begin
  if (select synthetic from public.profiles where id = 'b9898000-0000-4000-8000-000000000001') is distinct from false then
    raise exception 'FAIL (R9898000): a new account is marked synthetic';
  end if;
  foreach r in array array['anon', 'authenticated'] loop
    if has_column_privilege(r, 'public.profiles', 'synthetic', 'select')
       or has_column_privilege(r, 'public.profiles', 'synthetic', 'update') then
      raise exception 'FAIL (R9898000): % can reach profiles.synthetic', r;
    end if;
  end loop;
  raise notice 'OK (R9898000): off by default, and neither client role reads or writes it';
end $$;
rollback;
