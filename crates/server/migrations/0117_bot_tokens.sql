-- ============================================================================
-- Migration 0117: Bot tokens (SPEC §9.14, issue #7858)
-- ============================================================================
-- A bot token lets a program act as its account through the /api/bot/v1
-- facade, within the scopes it was minted with. The server keeps only the
-- SHA-256 of each token (R7858000): the token itself is shown once, at mint.
--
-- 1. public.bot_tokens, one row per token. RLS lets an owner read their own
--    rows, but a column whitelist leaves out token_hash and last_ip_hash: a
--    column-level revoke cannot carve a column out of a table grant (0022).
-- 2. R7858004: a ban revokes every live token of the account, whoever bans
--    (the CLI's moderate ban or an operator's SQL).
-- 3. Every ledger a token's request can write, and admin_actions, gains
--    bot_token_id, filled from the transaction's jackioh.bot_token_id setting
--    (bound by the server's Db::begin for a bot's request), so no insert names
--    it and none can forget it. No foreign key: a revoked token's rows stay,
--    and app.deny_row_mutation would refuse a cascade into an append-only row.
--
-- Apply order: 0001 (profiles) -> ... -> 0116 -> 0117 (this file).
-- Safe to re-apply: `if not exists` throughout, `or replace` functions.
-- ============================================================================

create table if not exists public.bot_tokens (
  id           uuid primary key,
  profile_id   uuid not null references public.profiles(id) on delete cascade,
  name         text not null constraint bot_tokens_name_check check (char_length(name) between 1 and 40),
  token_hash   text not null constraint bot_tokens_token_hash_key unique
                 constraint bot_tokens_token_hash_check check (token_hash ~ '^[0-9a-f]{64}$'),
  scopes       text[] not null constraint bot_tokens_scopes_check check (cardinality(scopes) > 0),
  created_at   bigint not null,
  expires_at   bigint not null,
  revoked_at   bigint,
  last_used_at bigint,
  last_ip_hash text,
  standing     text not null default 'probation'
);

comment on table public.bot_tokens is
  $$SPEC §9.14, R7858000: one bot token per row, as its SHA-256 only. An owner reads
  their own rows, never token_hash or last_ip_hash; only the server writes.$$;

create index if not exists bot_tokens_profile_idx on public.bot_tokens (profile_id, created_at desc);

alter table public.bot_tokens enable row level security;

revoke all on public.bot_tokens from public, anon, authenticated;

drop policy if exists bot_tokens_select_own on public.bot_tokens;
create policy bot_tokens_select_own on public.bot_tokens
  for select to authenticated
  using (profile_id = app.current_profile_id());

grant select (id, profile_id, name, scopes, created_at, expires_at, revoked_at, last_used_at, standing)
  on public.bot_tokens to authenticated;

-- 2. R7858004: a ban revokes every live token.
create or replace function app.revoke_bot_tokens_on_ban()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
  if new.status = 'banned' and old.status is distinct from 'banned' then
    update public.bot_tokens
       set revoked_at = (extract(epoch from clock_timestamp()) * 1000)::bigint
     where profile_id = new.id and revoked_at is null;
  end if;
  return new;
end;
$$;

revoke all on function app.revoke_bot_tokens_on_ban() from public, anon, authenticated;

drop trigger if exists profiles_revoke_bot_tokens_on_ban on public.profiles;
create trigger profiles_revoke_bot_tokens_on_ban
  after update of status on public.profiles
  for each row execute function app.revoke_bot_tokens_on_ban();

-- 3. The token behind each ledger row, when a token's request wrote it.
alter table public.collection_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.jlore_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.inventory_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.economy_counter_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.set_track_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.quest_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.cosmetic_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.news_claims
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.rating_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.fleet_track_grants
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
alter table public.admin_actions
  add column if not exists bot_token_id uuid default nullif(current_setting('jackioh.bot_token_id', true), '')::uuid;
