//! R6081000: each UTC day's busiest moment, sampled with `GET /api/admin/live`'s reads and stored, never
//! lowered, as the `peaks` group of the day's `admin_daily` row.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::actor::match_actor::LiveSummary;
use crate::app::App;
use crate::config::{ADMIN_DAILY_OPEN_DAYS, ADMIN_PEAKS_SAMPLE_MINUTES, MS_PER_DAY, PRESENCE_TTL_MS};
use crate::db::store::{QueueMode, StoreResult, Ticket};
use crate::duos::registry::registry_if_made;
use jackioh_shared::economy::rewards::utc_day_bounds;

/// The games in memory, co-op ones included, oldest first.
pub fn games_in_memory(app: &App) -> Vec<LiveSummary> {
    let mut games = app.matches.summaries();
    if let Some(duos) = registry_if_made(app) {
        games.extend(duos.summaries());
    }
    games.sort_by(|a, b| (a.started_at, &a.match_id).cmp(&(b.started_at, &b.match_id)));
    games
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueFigure {
    pub mode: QueueMode,
    pub depth: i64,
    pub longest_wait_ms: Option<i64>,
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

pub fn queue_figures(tickets: &[Ticket], now: i64) -> Vec<QueueFigure> {
    QueueMode::ALL
        .iter()
        .map(|&mode| {
            let open = tickets.iter().filter(|ticket| ticket.mode == mode);
            QueueFigure {
                mode,
                depth: count(open.clone().count()),
                longest_wait_ms: open
                    .map(|ticket| ticket.enqueued_at)
                    .min()
                    .map(|enqueued_at| (now - enqueued_at).max(0)),
            }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    /// Profiles seen within `PRESENCE_TTL_MS`.
    pub online: i64,
    pub live_matches: i64,
    pub sockets: i64,
    pub queues: Vec<QueueFigure>,
}

/// R6081000: what is in play at `now`; reads only.
pub async fn sample(app: &App, now: i64) -> StoreResult<Sample> {
    let games = games_in_memory(app);
    let mut tx = app.db.begin(None).await?;
    let tickets = tx.tickets_list_open().await?;
    let online = tx.presence_count_since(now - PRESENCE_TTL_MS).await?;
    tx.commit().await?;
    let seats = games
        .iter()
        .flat_map(|game| &game.seats)
        .filter(|seat| seat.socket_open)
        .count();
    let watchers = games.iter().map(|game| game.watchers.len()).sum::<usize>();
    Ok(Sample {
        online,
        live_matches: count(games.iter().filter(|game| !game.finished).count()),
        sockets: count(app.social.live.open_total() + seats + watchers),
        queues: queue_figures(&tickets, now),
    })
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peak {
    pub value: i64,
    pub at: i64,
}

fn raise(held: &mut Option<Peak>, value: i64, at: i64) {
    if held.is_none_or(|peak| value > peak.value) {
        *held = Some(Peak { value, at });
    }
}

fn higher(stored: Option<Peak>, held: Option<Peak>) -> Option<Peak> {
    match (stored, held) {
        (Some(stored), Some(held)) if held.value > stored.value => Some(held),
        (Some(stored), _) => Some(stored),
        (None, held) => held,
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueuePeaks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Peak>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest_wait_ms: Option<Peak>,
}

/// A day's `peaks` group: zero minutes and no peak is a day the server slept through.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayPeaks {
    #[serde(default)]
    pub sampled_minutes: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<Peak>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_matches: Option<Peak>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sockets: Option<Peak>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub queues: BTreeMap<String, QueuePeaks>,
}

impl DayPeaks {
    pub fn stored(figures: &Value) -> DayPeaks {
        figures
            .get("peaks")
            .and_then(|peaks| serde_json::from_value(peaks.clone()).ok())
            .unwrap_or_default()
    }

    fn record(&mut self, sample: &Sample, at: i64) {
        self.sampled_minutes += ADMIN_PEAKS_SAMPLE_MINUTES;
        raise(&mut self.online, sample.online, at);
        raise(&mut self.live_matches, sample.live_matches, at);
        raise(&mut self.sockets, sample.sockets, at);
        for queue in &sample.queues {
            let held = self.queues.entry(queue.mode.to_string()).or_default();
            raise(&mut held.depth, queue.depth, at);
            if let Some(wait) = queue.longest_wait_ms {
                raise(&mut held.longest_wait_ms, wait, at);
            }
        }
    }

    /// R6081000: the larger of each peak, the stored one on a tie, and the minutes of both.
    pub fn merged(&self, held: &DayPeaks) -> DayPeaks {
        let mut queues = self.queues.clone();
        for (mode, peaks) in &held.queues {
            let kept = queues.entry(mode.clone()).or_default();
            kept.depth = higher(kept.depth, peaks.depth);
            kept.longest_wait_ms = higher(kept.longest_wait_ms, peaks.longest_wait_ms);
        }
        DayPeaks {
            sampled_minutes: self.sampled_minutes + held.sampled_minutes,
            online: higher(self.online, held.online),
            live_matches: higher(self.live_matches, held.live_matches),
            sockets: higher(self.sockets, held.sockets),
            queues,
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or_default()
    }
}

/// The open days' peaks since the server woke, by day start; minutes are the ones not yet stored.
#[derive(Default)]
pub struct Peaks {
    days: Mutex<BTreeMap<i64, DayPeaks>>,
}

impl Peaks {
    fn lock(&self) -> MutexGuard<'_, BTreeMap<i64, DayPeaks>> {
        self.days.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Counts `sample` toward its UTC day and forgets the days no pass rebuilds.
    pub fn record(&self, sample: &Sample, at: i64) {
        let today = utc_day_bounds(at).0;
        let mut days = self.lock();
        days.retain(|start, _| *start > today - ADMIN_DAILY_OPEN_DAYS * MS_PER_DAY);
        days.entry(today).or_default().record(sample, at);
    }

    pub fn held(&self, start: i64) -> DayPeaks {
        self.lock().get(&start).cloned().unwrap_or_default()
    }

    pub fn days(&self) -> Vec<i64> {
        self.lock().keys().copied().collect()
    }

    pub fn stored(&self, start: i64, written: &DayPeaks) {
        if let Some(held) = self.lock().get_mut(&start) {
            held.sampled_minutes -= written.sampled_minutes.min(held.sampled_minutes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(value: i64, at: i64) -> Option<Peak> {
        Some(Peak { value, at })
    }

    fn online(people: i64) -> Sample {
        Sample {
            online: people,
            live_matches: 0,
            sockets: 0,
            queues: vec![QueueFigure {
                mode: QueueMode::Bo1,
                depth: people,
                longest_wait_ms: None,
            }],
        }
    }

    #[test]
    fn r6081000_a_merge_keeps_the_larger_peak_the_stored_one_on_a_tie_and_adds_the_minutes() {
        let stored = DayPeaks {
            sampled_minutes: 30,
            online: peak(7, 1),
            live_matches: peak(2, 1),
            ..DayPeaks::default()
        };
        let held = DayPeaks {
            sampled_minutes: 5,
            online: peak(4, 9),
            live_matches: peak(2, 9),
            sockets: peak(3, 9),
            ..DayPeaks::default()
        };
        let merged = stored.merged(&held);
        assert_eq!(merged.sampled_minutes, 35);
        assert_eq!(merged.online, peak(7, 1));
        assert_eq!(merged.live_matches, peak(2, 1));
        assert_eq!(merged.sockets, peak(3, 9));
        assert_eq!(
            DayPeaks::stored(&serde_json::json!({ "peaks": merged.to_value() })),
            merged
        );
    }

    #[test]
    fn r6081000_memory_counts_each_sample_toward_its_day_and_forgets_a_day_no_pass_rebuilds() {
        let peaks = Peaks::default();
        let day = 10 * MS_PER_DAY;
        peaks.record(&online(3), day + 1);
        peaks.record(&online(1), day + 2);
        let held = peaks.held(day);
        assert_eq!(held.sampled_minutes, 2 * ADMIN_PEAKS_SAMPLE_MINUTES);
        assert_eq!(held.online, peak(3, day + 1));
        assert_eq!(held.queues["bo1"].depth, peak(3, day + 1));
        assert_eq!(
            held.queues["bo1"].longest_wait_ms, None,
            "an empty queue has no wait"
        );

        peaks.stored(day, &held);
        assert_eq!(peaks.held(day).sampled_minutes, 0);
        assert_eq!(
            peaks.held(day).online,
            peak(3, day + 1),
            "a stored peak stays held"
        );

        peaks.record(&online(1), day + ADMIN_DAILY_OPEN_DAYS * MS_PER_DAY);
        assert_eq!(peaks.days(), vec![day + ADMIN_DAILY_OPEN_DAYS * MS_PER_DAY]);
    }
}
