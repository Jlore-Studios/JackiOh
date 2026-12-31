-- ============================================================================
-- Migration 0150: an account becomes active without an invite code (SPEC §9.4,
-- §9.8; R10423000, R10423002, R10423003; issue #10423)
-- ============================================================================
-- 1. public.code_attempts becomes public.account_activations: one row for each
--    account made active, with the hash of the address that did it. The rows of
--    codes that worked are those activations and stay, so the watch for
--    clusters of accounts keeps its history. The rows of refused codes go.
-- 2. app.purge_expired_rows' three-cutoff body (0029) names the renamed table.
--    Its output column keeps its name, which SQL cannot change in place.
-- 3. app.settings.new_accounts_enabled replaces redemption_enabled and starts
--    with its value, so a pause in force stays in force.
-- 4. app.activate_account() replaces app.redeem_invite_code().
-- 5. public.admin_actions takes the pause's new lever, `CLI moderate
--    new-accounts`. The two old levers' names stay: past rows carry them.
-- 6. The codes nobody used go from public.invite_codes. The used ones stay, with
--    the operator's labels, as a record nothing reads or writes.
--
-- TRUST BOUNDARY: unchanged. public.invite_codes and public.account_activations
-- keep their RLS, with no policy and no client grant, and the latter its `on delete set null` (0012) and the 30-day
-- purge. Only service_role may call app.activate_account().
--
-- Apply order: 0001 -> ... -> 0012 -> 0029 -> ... -> 0149 -> 0150 (this file).
-- Runs once: it drops what it reads.
-- ============================================================================

-- 1. The activation log.
delete from public.code_attempts where not succeeded;
alter table public.code_attempts drop column succeeded;
alter table public.code_attempts rename to account_activations;
alter table public.account_activations
  rename constraint code_attempts_pkey to account_activations_pkey;
alter table public.account_activations
  rename constraint code_attempts_profile_id_fkey to account_activations_profile_id_fkey;
alter index public.code_attempts_profile_recent_idx rename to account_activations_profile_recent_idx;
alter index public.code_attempts_ip_recent_idx rename to account_activations_ip_recent_idx;
alter sequence public.code_attempts_id_seq rename to account_activations_id_seq;

comment on table public.account_activations is
  'SPEC §9.4: one row for each account made active, written by '
  'app.activate_account(). Backs the limits on one address (R10423002) and '
  '§9.8''s watch for clusters. Server-only: RLS enabled, no client policy.';

comment on column public.account_activations.ip_hash is
  'The address that made the account active, hashed by the server with a '
  'server-only pepper; never the raw address.';

-- 2. The purge.
create or replace function app.purge_expired_rows(
  p_code_attempts_before  timestamptz,
  p_match_actions_before  timestamptz,
  p_play_telemetry_before timestamptz
) returns table (code_attempts bigint, match_actions bigint, play_telemetry bigint)
language plpgsql
set search_path = ''
as $$
declare
  v_attempts  bigint;
  v_actions   bigint;
  v_timings   bigint;
  v_emotes    bigint;
  v_signals   bigint;
begin
  -- Transaction-local, and cleared below; a failed delete aborts the transaction.
  perform set_config('jackioh.retention_purge', 'on', true);

  delete from public.account_activations a
   where a.at < p_code_attempts_before;
  get diagnostics v_attempts = row_count;

  delete from public.match_actions a
   using public.matches m
   where a.match_id = m.id
     and m.status = 'over'
     and m.ended_at < p_match_actions_before;
  get diagnostics v_actions = row_count;

  perform set_config('jackioh.retention_purge', 'off', true);

  -- R1442: the telemetry tables are not append-only, so no guard is involved.
  delete from public.action_timings a
   using public.matches m
   where a.match_id = m.id
     and m.status = 'over'
     and m.ended_at < p_play_telemetry_before;
  get diagnostics v_timings = row_count;

  delete from public.emote_events e
   using public.matches m
   where e.match_id = m.id
     and m.status = 'over'
     and m.ended_at < p_play_telemetry_before;
  get diagnostics v_emotes = row_count;

  delete from public.match_signals s
   using public.matches m
   where s.match_id = m.id
     and m.status = 'over'
     and m.ended_at < p_play_telemetry_before;
  get diagnostics v_signals = row_count;

  return query select v_attempts, v_actions, v_timings + v_emotes + v_signals;
end;
$$;

comment on function app.purge_expired_rows(timestamptz, timestamptz, timestamptz) is
  'Migration 0013, extended by 0029 and 0150: deletes the account_activations '
  'made before the first cutoff (counted as code_attempts, the table''s old '
  'name), the action log of every match that ended before the second, and the '
  'play telemetry of every match that ended before the third (R1442). '
  'Superseded by the four-cutoff version (0041), which calls it.';

-- 0013's two-cutoff version names the old table too: it now asks the one above, with nothing for the telemetry.
create or replace function app.purge_expired_rows(
  p_code_attempts_before timestamptz,
  p_match_actions_before timestamptz
) returns table (code_attempts bigint, match_actions bigint)
language sql
set search_path = ''
as $$
  select p.code_attempts, p.match_actions
    from app.purge_expired_rows(p_code_attempts_before, p_match_actions_before, '-infinity'::timestamptz) p;
$$;

-- 3. The operator's pause on new accounts.
insert into app.settings (key, value)
select 'new_accounts_enabled',
       coalesce((select value from app.settings where key = 'redemption_enabled'), 'true'::jsonb)
on conflict (key) do nothing;
delete from app.settings where key = 'redemption_enabled';

-- 4. The activation.
create or replace function app.activate_account(
  p_profile_id uuid,
  p_ip_hash    text,
  p_per_hour   int,
  p_per_day    int
)
returns text
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_status             text;
  v_email_confirmed_at timestamptz;
  v_in_hour            bigint;
  v_in_day             bigint;
begin
  -- A device account and a ladder bot have no auth.users row, so neither is found. The profile's lock makes
  -- two activations of one account take turns.
  select p.status, u.email_confirmed_at
    into v_status, v_email_confirmed_at
    from public.profiles p
    join auth.users u on u.id = p.id
   where p.id = p_profile_id
     for update of p;

  if not found or v_status is distinct from 'pending' then
    return 'not_pending';
  end if;

  if v_email_confirmed_at is null then
    return 'email_unverified';
  end if;

  -- R10423003: `moderate new-accounts off`.
  if not coalesce((app.setting('new_accounts_enabled') #>> '{}')::boolean, true) then
    return 'paused';
  end if;

  -- R10423002: the count and the insert below must not interleave with another account's from this address, or
  -- all of them read the same count and pass. Locks are always taken profile, then address.
  perform pg_advisory_xact_lock(hashtextextended('account_activations:ip:' || p_ip_hash, 0));

  -- '24 hours', not '1 day', which a session's time zone can make 23 or 25 of them.
  select count(*) filter (where at > now() - interval '1 hour'), count(*)
    into v_in_hour, v_in_day
    from public.account_activations
   where ip_hash = p_ip_hash
     and at > now() - interval '24 hours';

  -- The day first: with both spent, its wait is the one that holds.
  if v_in_day >= p_per_day then
    return 'rate_limited_ip_day';
  end if;
  if v_in_hour >= p_per_hour then
    return 'rate_limited_ip';
  end if;

  insert into public.account_activations (profile_id, ip_hash) values (p_profile_id, p_ip_hash);

  -- R111: the launch grant's trigger fires on this update.
  update public.profiles
     set status = 'active',
         activated_at = now()
   where id = p_profile_id;

  return 'ok';
end;
$$;

comment on function app.activate_account(uuid, text, int, int) is
  'SPEC §9.4, R10423000: makes a pending account with a confirmed email active '
  'and logs it. Answers ''ok'', ''not_pending'', ''email_unverified'', '
  '''paused'', ''rate_limited_ip'' (its address''s hour is spent) or '
  '''rate_limited_ip_day'' (its day). The server (src/api/activation.rs) has '
  'checked the age, the terms and the Turnstile token first.';

revoke execute on function app.activate_account(uuid, text, int, int) from public;
grant execute on function app.activate_account(uuid, text, int, int) to service_role;

-- 5. The audit's allow list (0096).
alter table public.admin_actions drop constraint admin_actions_route_check;
alter table public.admin_actions
  add constraint admin_actions_route_check check (
    route ~ '^(GET|POST|PUT|PATCH|DELETE) /api/(dev|admin)/'
    or route in ('CLI moderate ban', 'CLI moderate unban', 'CLI moderate revoke-code',
                 'CLI moderate redemption', 'CLI moderate new-accounts')
  );

-- 6. The codes.
drop function app.redeem_invite_code(uuid, text, text);
delete from public.invite_codes where uses = 0;

comment on table public.invite_codes is
  'Retired by migration 0150 (R10423000): the invite codes accounts were made '
  'active with, kept as a record. Nothing reads or writes it. Server-only: RLS '
  'enabled, no client policy.';
