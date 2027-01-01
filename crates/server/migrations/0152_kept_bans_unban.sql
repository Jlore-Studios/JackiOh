-- R10222009 (issue #10222): a player a person unbans is not banned again after their next deletion. A kept ban
-- names the player it is about for as long as they have an account, and goes when their ban does.

alter table public.kept_bans
  add column if not exists profile_id uuid references public.profiles (id) on delete set null;

create index if not exists kept_bans_profile_idx on public.kept_bans (profile_id) where profile_id is not null;

comment on column public.kept_bans.profile_id is
  $$R10222009: the banned player this is about, while they have an account here. Null once it is deleted.$$;

create or replace function app.forget_kept_ban_on_unban()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
  delete from public.kept_bans
   where ban in (select ban from public.kept_bans where profile_id = new.id);
  return new;
end;
$$;

revoke all on function app.forget_kept_ban_on_unban() from public, anon, authenticated;

drop trigger if exists profiles_forget_kept_ban_on_unban on public.profiles;
create trigger profiles_forget_kept_ban_on_unban
  after update of status on public.profiles
  for each row when (old.status = 'banned' and new.status <> 'banned')
  execute function app.forget_kept_ban_on_unban();
