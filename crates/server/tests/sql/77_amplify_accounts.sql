-- #9323: Amplify alone. An account whose id is no uuid gets a uuid of ours, a profile, and nothing left when
-- it is deleted; and no client role reads the accounts. On Supabase there is no such table and nothing runs.
\set ON_ERROR_STOP on
select to_regclass('app.auth_users') is not null as amplify \gset
\if :amplify
begin;

insert into auth."user" (id, name, email) values
  ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'new', 'new@example.com'),
  ('5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', 'imported', 'imported@example.com');
insert into app.auth_users (auth_id, email, email_confirmed_at)
  values ('q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', 'new@example.com', now());
insert into app.auth_users (id, auth_id, email, email_confirmed_at)
  values ('5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323', 'imported@example.com', now());

\echo '=== CHECK 1: each account has a pending profile under our uuid, an imported one under the id it had ==='
do $$
begin
  if (select count(*) from public.profiles p join app.auth_users u on u.id = p.id
       where u.email in ('new@example.com', 'imported@example.com') and p.status = 'pending') <> 2 then
    raise exception 'FAIL (77 CHECK 1): an account has no pending profile';
  end if;
  if not exists (select 1 from public.profiles where id = '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323') then
    raise exception 'FAIL (77 CHECK 1): the imported account lost its id';
  end if;
end $$;

\echo '=== CHECK 2: a signed-in client is its own profile and no other, whatever shape its id has ==='
select set_config('request.jwt.claim.sub', 'q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu', true);
set local role authenticated;
do $$
declare
  seen int;
begin
  select count(*) into seen from public.profiles;
  if seen <> 1 then
    raise exception 'FAIL (77 CHECK 2): a client sees % profiles, not its own one', seen;
  end if;
end $$;

\echo '=== CHECK 3: no client role reads the accounts ==='
do $$
begin
  perform 1 from app.auth_users;
  raise exception 'FAIL (77 CHECK 3): authenticated read app.auth_users';
exception
  when insufficient_privilege then null;
end $$;
set local role anon;
do $$
begin
  perform 1 from app.auth_users;
  raise exception 'FAIL (77 CHECK 3): anon read app.auth_users';
exception
  when insufficient_privilege then null;
end $$;
reset role;

\echo '=== CHECK 4: deleting the account in Amplify deletes the row and the profile ==='
delete from auth."user" where email in ('new@example.com', 'imported@example.com');
do $$
begin
  if exists (select 1 from app.auth_users where email in ('new@example.com', 'imported@example.com'))
     or exists (select 1 from public.profiles where id = '5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323') then
    raise exception 'FAIL (77 CHECK 4): a deleted account left something behind';
  end if;
end $$;

rollback;
\echo 'OK (77): Amplify accounts'
\endif
