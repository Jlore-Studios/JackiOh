-- ============================================================================
-- Migration 0116: The day's quest replaces are counted through an index
-- (issue #7237)
-- ============================================================================
-- replaces_left (src/economy/quests.rs) counts the account's quest replaces of
-- the UTC day through quests_removed_count (src/economy/store.rs,
-- QUESTS_REMOVED_COUNT_SQL): its `removed` rows with reason `quest` and `at`
-- inside the day. GET /api/quests calls it on every read and a replace calls it
-- under the account's economy lock (R2210000). quest_grants had only
-- (profile_id, id) (0045), so each count read every row the account ever
-- wrote, each game's `progressed` rows among them, and filtered by change,
-- reason and day, as 0098 found of the daily pay sums.
--
-- quest_grants_profile_change_reason_at_idx is keyed on the query's three
-- equalities and then `at`, so both day bounds are a range of the index. It is
-- not partial on `change = 'removed'`: the query binds change and reason, and a
-- generic plan (the server prepares its statements) cannot prove a partial
-- index's predicate from a bind, as 0098's (profile_id, reason, at) does not.
-- quest_grants_profile_idx stays: the ledger reads in `id` order use it.
--
-- Only an index, no data. It is built in this file's transaction, so without
-- `concurrently`, holding writes to quest_grants while it builds.
--
-- Apply order: 0045 (quest_grants) -> ... -> 0115 -> 0116 (this file).
-- Safe to re-apply: `create index if not exists`.
-- ============================================================================

create index if not exists quest_grants_profile_change_reason_at_idx
  on public.quest_grants (profile_id, change, reason, at);
