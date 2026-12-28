-- ============================================================================
-- Migration 0136: a new account locks only the number it takes
-- (SPEC §9.4; R1434; issue #9588)
-- ============================================================================
-- 0028's app.assign_default_username() took one lock, on the key `player`, for
-- every new account, and held it until the sign-up's transaction ended, so an
-- open sign-up held up every other one. This replaces its body: a sign-up now
-- tries a lock of its own on the number it is about to take
-- (`jackioh.username:player#<n>`) and goes on to the next free number when
-- somebody has it. It waits for nobody.
--
-- The rule stays R1434's, the lowest free `Player#n`, where a number that an
-- open sign-up or claim is taking is not free. If that transaction rolls back,
-- the number is free again for the next account.
--
-- The server's claim of a tagged username takes the same lock after the one on
-- the key (`profiles_claim_username`, src/db/pg.rs), so a claim of `Player#n`
-- and a sign-up never take one number. `profiles_username_unique` (0028) still
-- refuses a second holder whatever the locks do.
--
-- BULK: a transaction holds one lock per account it creates. A sign-up creates
-- one; a script that creates thousands does it in batches of a few hundred, or
-- names them itself, since the locks all come from the server's one lock table
-- (max_locks_per_transaction).
--
-- DEPLOY: a deploy migrates before it serves, and the server before this one
-- claims without the number's lock. Until the new one serves, a claim of
-- `Player#n` at the same moment as a sign-up taking n can fail once on that
-- index and be tried again; no two accounts share a name.
--
-- The trigger is 0028's, unchanged.
--
-- Apply order: 0028 (usernames) -> ... -> 0135 -> 0136 (this file).
-- Safe to re-apply: create-or-replace, comment-on and revoke are idempotent.
-- ============================================================================

create or replace function app.assign_default_username()
returns trigger
language plpgsql
security definer
set search_path = ''
as $$
declare
  n int := 1;
begin
  if new.username_key is null then
    loop
      -- The lowest number from n up that no profile holds: n itself, or n past the unbroken run of tags
      -- that starts at it (a held tag is in the run while it is n more than the tags before it). One
      -- scan with no join, so no plan made while the table was small turns quadratic as it grows.
      if exists (select 1 from public.profiles
                  where username_key = 'player' and coalesce(username_tag, 0) = n) then
        select n + count(*) into n
          from (select username_tag as tag, row_number() over (order by username_tag) as place
                  from public.profiles
                 where username_key = 'player' and coalesce(username_tag, 0) >= n) as held
         where held.tag = n + held.place - 1;
      end if;
      if pg_try_advisory_xact_lock(hashtextextended('jackioh.username:player#' || n, 0)) then
        -- Asked again, as a statement of its own: its snapshot is newer than the lock, so it sees a
        -- sign-up that committed n since the search. In one statement with the lock it would not. It
        -- also moves a transaction's second row on, which gets its own lock again.
        exit when not exists (select 1 from public.profiles
                               where username_key = 'player' and coalesce(username_tag, 0) = n);
      end if;
      n := n + 1;
    end loop;
    new.username_base := 'Player';
    new.username_key := 'player';
    new.username_tag := n;
  end if;
  return new;
end;
$$;

comment on function app.assign_default_username() is
  'R1434: names every new public.profiles row the lowest free Player#n that no '
  'open transaction is taking, under an advisory lock on that number alone.';

revoke execute on function app.assign_default_username() from public;
