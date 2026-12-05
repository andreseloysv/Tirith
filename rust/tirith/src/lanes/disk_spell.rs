//! The low-disk card's hysteresis: a disk that swings between ~5 and >10 GB free must not open and close it several times a day.
use crate::app::{now_s, Shared};

/// Above this many GB free the disk counts as recovered.
pub const RECOVERED_GB: f64 = 10.0;
/// The card closes by itself only after the disk has stayed recovered this long without a break.
pub const CLOSE_AFTER_S: u64 = 6 * 3600;
/// After such a close no new card opens for this long…
pub const QUIET_S: u64 = 24 * 3600;
/// …unless the disk falls below this many GB free.
pub const URGENT_GB: f64 = 2.0;
const HIGH_SINCE: &str = "low_disk_high_since";
const CLOSED_AT: &str = "low_disk_closed_at";

/// Since when the disk has stayed above `RECOVERED_GB` free: kept while it stays above, started now when it just got there, none when it is below.
pub fn high_since(free: f64, since: Option<u64>, now: u64) -> Option<u64> {
    (free > RECOVERED_GB).then(|| since.unwrap_or(now))
}
/// The disk has been recovered for `CLOSE_AFTER_S` in a row.
pub fn recovered(since: Option<u64>, now: u64) -> bool {
    since.is_some_and(|s| now.saturating_sub(s) >= CLOSE_AFTER_S)
}
/// No new card yet: the last one was closed by itself less than `QUIET_S` ago and the disk is not below `URGENT_GB`.
pub fn quiet(free: f64, closed_at: Option<u64>, now: u64) -> bool {
    free >= URGENT_GB && closed_at.is_some_and(|c| now.saturating_sub(c) < QUIET_S)
}
fn kv_s(app: &Shared, key: &str) -> Option<u64> {
    app.kv(key).and_then(|v| v.parse().ok())
}
/// Follows the disk's spell above `RECOVERED_GB` (every pass of the stale questions) and says whether a low-disk card may close by itself.
pub fn disk_recovered(app: &Shared) -> bool {
    let now = now_s();
    let free = super::free_gb(&app.home.join("lanes"));
    let since = high_since(free, kv_s(app, HIGH_SINCE), now);
    app.set_kv(HIGH_SINCE, since.map(|s| s.to_string()).as_deref());
    recovered(since, now)
}
/// A low-disk card was closed by itself: the quiet day starts now.
pub fn disk_card_closed(app: &Shared) {
    app.set_kv(CLOSED_AT, Some(&now_s().to_string()));
}
/// Whether a new low-disk card must wait (see `quiet`).
pub(super) fn disk_quiet(app: &Shared, free: f64) -> bool {
    quiet(free, kv_s(app, CLOSED_AT), now_s())
}
/// A low-disk card is still open.
pub(super) fn disk_card_open(app: &Shared) -> bool {
    crate::manager::owner_open(app)
        .iter()
        .any(|o| is_disk_question(o["question"].as_str().unwrap_or("")))
}
/// The question of a low-disk card.
pub fn is_disk_question(q: &str) -> bool {
    q.to_lowercase().contains("gb free on this disk")
}
