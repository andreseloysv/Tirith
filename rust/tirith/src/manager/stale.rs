//! Open questions that no longer apply, closed by NeoBot.
use super::cards::card_done;
use super::open::owner_open;
use crate::app::Shared;
use serde_json::{json, Value};
/// Why an open question no longer applies: a low-disk card once the disk has had more than 10 GB free for 6 hours in a row (`disk_recovered`), or it proposes turning its project's autopilot off (on) and that is already so.
pub fn stale_reason(
    question: &str,
    autopilot_on: bool,
    disk_recovered: bool,
) -> Option<&'static str> {
    let q = question.to_lowercase();
    let Some(()) = (!(crate::lanes::is_disk_question(&q) && disk_recovered)).then_some(()) else {
        return Some("the disk has had more than 10 GB free for 6 hours");
    };
    let has = |ws: &[&str]| ws.iter().any(|w| q.contains(w));
    let (off, on) = (
        has(&[
            "turn off",
            "switch off",
            "disable",
            "apagar",
            "desactivar",
            "pausar",
        ]),
        has(&[
            "turn on",
            "switch on",
            "enable",
            "encender",
            "activar",
            "reanudar",
        ]),
    );
    match (q.contains("autopilot"), off, on, autopilot_on) {
        (true, true, false, false) => Some("the autopilot is already off"),
        (true, false, true, true) => Some("the autopilot is already on"),
        _ => None,
    }
}
pub fn close_stale_questions(app: &Shared) {
    let recovered = crate::lanes::disk_recovered(app);
    for o in owner_open(app) {
        let lane = o["lane"].as_str().unwrap_or("").to_string();
        if !lane.is_empty() && !app.lane(&lane).is_some_and(|l| l.status == "waiting") {
            release_card(app, o);
        } else if lane.is_empty() {
            close_if_stale(app, &o, recovered);
        }
    }
}
/// Its lane no longer waits (answered, merged, closed): the card stays open for the owner as a card of its project, same id, kind and question; only a card of no lane can go stale.
fn release_card(app: &Shared, mut o: Value) {
    let id = o["id"].as_str().unwrap_or("").to_string();
    let _ = app.db.lock().unwrap().execute(
        "UPDATE owner_items SET lane = '' WHERE id = ?1 AND status = 'open'",
        rusqlite::params![id],
    );
    o["lane"] = json!("");
    app.emit("owner", o);
}
/// A card of no lane whose question no longer applies is closed with the reason.
fn close_if_stale(app: &Shared, o: &Value, disk_recovered: bool) {
    let (id, project, q) = (
        o["id"].as_str().unwrap_or(""),
        o["project"].as_str().unwrap_or(""),
        o["question"].as_str().unwrap_or(""),
    );
    stale_reason(
        q,
        if project.is_empty() {
            app.cfg().autopilot
        } else {
            crate::lanes::autopilot_on(app, project)
        },
        disk_recovered,
    )
    .into_iter()
    .for_each(|why| {
        card_done(app, id, "closed", &format!("closed by NeoBot: {why}"));
        if crate::lanes::is_disk_question(q) {
            crate::lanes::disk_card_closed(app); // no new low-disk card for a day unless below 2 GB
        }
    });
}
