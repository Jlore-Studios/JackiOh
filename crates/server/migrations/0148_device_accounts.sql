-- ============================================================================
-- Migration 0148: device accounts (SPEC §9.4, §9.8; R10417000, R10417004;
-- issue #10417)
-- ============================================================================
-- A device account is a visitor's account with no sign-up: a random key kept
-- on their device. It is a public.profiles row of kind 'device' and status
-- 'pending', so every check for an active account refuses it.
--
-- 1. public.profiles.kind takes 'device'. Like a ladder bot's (0032) such a
--    profile has no auth.users row, and no grant that is people's reaches it.
-- 2. public.device_accounts, one row per device account: the SHA-256 of its
--    key, never the key, and when it was last used.
-- 3. app.assign_default_username() names one the lowest free `Guest#n`. The
--    body is 0136's with the base chosen by kind: a lock on that number alone.
--
-- TRUST BOUNDARY: public.device_accounts is server-only: RLS on, NO policy, no
-- grant to anon or authenticated.
--
-- Apply order: 0001 (profiles) -> ... -> 0136 -> ... -> 0147 -> 0148 (this file).
-- Safe to re-apply: every statement is `if not exists`, `or replace` or a drop
-- and an add.
-- ============================================================================

alter table public.profiles drop constraint if exists profiles_kind_check;
alter table public.profiles
  add constraint profiles_kind_check check (kind in ('human', 'bot', 'device'));

comment on column public.profiles.kind is
  $$R1452, R10417000: whether a person, a ladder bot or a device account holds the
  profile. Server-only: no client role is granted it, so nothing a client reads
  tells a bot's seat from a person's.$$;

create table if not exists public.device_accounts (
  profile_id   uuid primary key references public.profiles(id) on delete cascade,
  key_hash     text not null constraint device_accounts_key_hash_key unique
                 constraint device_accounts_key_hash_check check (key_hash ~ '^[0-9a-f]{64}$'),
  created_at   bigint not null,
  last_used_at bigint not null
);

comment on table public.device_accounts is
  $$R10417000: one row per device account (profiles.kind = device): its key as a
  SHA-256 only, and when it was last used, in epoch ms, which R10417004 deletes
  it by. Server-only.$$;

create index if not exists device_accounts_last_used_idx on public.device_accounts (last_used_at);

alter table public.device_accounts enable row level security;

revoke all on public.device_accounts from public, anon, authenticated;

create or replace function app.assign_default_username()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  n int := 1;
  v_base text := case when new.kind = 'device' then 'Guest' else 'Player' end;
  v_key  text := lower(v_base);
begin
  if new.username_key is null then
    loop
      -- The lowest number from n up that no profile holds: n itself, or n past the unbroken run of tags
      -- that starts at it (a held tag is in the run while it is n more than the tags before it). One
      -- scan with no join, so no plan made while the table was small turns quadratic as it grows.
      if exists (select 1 from public.profiles
                  where username_key = v_key and coalesce(username_tag, 0) = n) then
        select n + count(*) into n
          from (select username_tag as tag, row_number() over (order by username_tag) as place
                  from public.profiles
                 where username_key = v_key and coalesce(username_tag, 0) >= n) as held
         where held.tag = n + held.place - 1;
      end if;
      if pg_try_advisory_xact_lock(hashtextextended('jackioh.username:' || v_key || '#' || n, 0)) then
        -- Asked again, as a statement of its own: its snapshot is newer than the lock, so it sees a
        -- sign-up that committed n since the search. In one statement with the lock it would not. It
        -- also moves a transaction's second row on, which gets its own lock again.
        exit when not exists (select 1 from public.profiles
                               where username_key = v_key and coalesce(username_tag, 0) = n);
      end if;
      n := n + 1;
    end loop;
    new.username_base := v_base;
    new.username_key := v_key;
    new.username_tag := n;
  end if;
  return new;
end;
$$;

comment on function app.assign_default_username() is
  'R1434, R10417000: names every new public.profiles row the lowest free Player#n, '
  'or Guest#n for a device account, that no open transaction is taking, under an '
  'advisory lock on that number alone.';

revoke execute on function app.assign_default_username() from public;
