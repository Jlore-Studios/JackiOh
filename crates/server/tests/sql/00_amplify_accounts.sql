-- For the tests alone (#9323): lets a test write `auth.users (id, email, email_confirmed_at)` for both
-- databases. On Amplify the name reaches it as `app.auth_users`, whose `auth_id` names an account the test
-- did not make, so this makes one. Applied after 0000_auth_users.sql, by the superuser.
create or replace function stub.make_account()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
begin
  if new.auth_id is null then
    new.auth_id := new.id::text;
    insert into auth."user" (id, name, email, "emailVerified")
    values (new.auth_id, 'test', new.auth_id || '@test.invalid', new.email_confirmed_at is not null)
    on conflict (id) do nothing;
  end if;
  return new;
end $$;
create trigger stub_make_account before insert on app.auth_users
  for each row execute function stub.make_account();

-- The plan tests load tens of thousands of rows with the triggers off, which a real `amplify_admin` may not.
grant set on parameter session_replication_role to amplify_admin;
