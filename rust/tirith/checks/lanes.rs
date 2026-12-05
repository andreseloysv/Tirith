#[test]
fn brief_warns_against_blind_waits() {
    let text = crate::factory::current().prompt("brief");
    assert!(
        text.contains("Never wait blindly")
            && text.contains("two minutes")
            && text.contains("find out why")
    );
}

#[test]
fn codex_run_completed_ends_lane() {
    // The shape of the real incident (forest-art-second-pass-docs-art-9728): its record clocks are not wall time, so only the order in the log counts.
    let ev = |kind: &str, at: i64| {
        format!("{{\"schema_version\":1,\"recorded_at\":{at},\"payload_type\":\"{kind}\",\"payload\":{{\"kind\":\"run_terminal\",\"terminal\":\"completed\",\"text\":\"done\"}}}}")
    };
    let (done, started, launch) = (
        ev("run.terminal.completed", 1780531400005239),
        ev("run.lifecycle.started", 1780531400000001),
        "--- tirith: lane run started 2026-11-14T12:00:00Z",
    );
    assert!(!super::logscan::run_completed("run.terminal.completed\n")); // a plain mention is not the event
    let nested = "{\"payload_type\":\"tool.result\",\"payload\":{\"text\":\"\\\"payload_type\\\":\\\"run.terminal.completed\\\"\"}}";
    assert!(!super::logscan::run_completed(&format!(
        "{launch}\n{started}\n{nested}\n"
    ))); // nor one inside output the agent read
    assert!(super::logscan::run_completed(&done)); // the start of a long run fell out of the tail window
    assert!(super::logscan::run_completed(&format!(
        "{launch}\n{started}\n{done}\n"
    )));
    assert!(!super::logscan::run_completed(&format!(
        "{done}\n{launch}\n{started}\n"
    ))); // an earlier attempt's terminal, left in the appended log
    assert!(!super::logscan::run_completed(&format!(
        "{done}\n{started}\n"
    ))); // a later run is under way (a launch line may predate this code)
}

#[test]
fn idle_lane_after_api_retry_is_stopped() {
    let mut seen = std::collections::HashMap::new();
    let (real, retry) = (
        "{\"type\":\"assistant\"}\n",
        "{\"subtype\":\"api_retry\"}\n",
    );
    assert_eq!(super::logscan::quiet_s(&mut seen, "a", real, 0, 1000), 0);
    assert_eq!(
        super::logscan::quiet_s(&mut seen, "a", &format!("{real}{retry}{retry}"), 0, 2200),
        1200
    );
    assert_eq!(
        super::logscan::quiet_s(&mut seen, "a", &format!("{real}{retry}x\n"), 0, 2201),
        0
    );
}

#[test]
fn long_running_lane_is_reported_once() {
    let start = "2026-11-13T10:00:00Z";
    let t0 = chrono::DateTime::parse_from_rfc3339(start)
        .unwrap()
        .timestamp() as u64;
    assert!(!super::long::long_running_due(
        Some(start),
        t0 + 29 * 60,
        30,
        false
    ));
    assert!(super::long::long_running_due(
        Some(start),
        t0 + 30 * 60,
        30,
        false
    ));
    assert!(!super::long::long_running_due(
        Some(start),
        t0 + 40 * 60,
        30,
        true
    )); // once
    assert!(!super::long::long_running_due(
        Some(start),
        t0 + 40 * 60,
        0,
        false
    )); // off
    assert!(!super::long::long_running_due(None, t0, 30, false));
    let log = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"input\":{\"command\":\"sleep 590\"}}]}}\nnot json\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"hi\"},{\"type\":\"tool_use\",\"input\":{\"command\":\"ls\"}}]}}\n";
    assert_eq!(super::logscan::last_commands(log, 1), ["ls"]);
    assert_eq!(super::logscan::last_commands(log, 5), ["sleep 590", "ls"]);
}
#[test]
fn lane_runs_clippy_before_finish() {
    let home = std::env::temp_dir().join(format!("tirith-clippy-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let app = crate::app::App::open_at(home);
    let dir = std::env::temp_dir().join(format!("tirith-clippy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let lane = crate::app::Lane {
        workspace: dir.display().to_string(),
        ..Default::default()
    };
    assert!(!super::brief::brief(&app, &lane).contains("cargo clippy -- -D warnings"));
    std::fs::write(dir.join("Cargo.toml"), "").unwrap();
    assert!(super::brief::brief(&app, &lane).contains("cargo clippy -- -D warnings"));
}
#[test]
fn low_disk_asks_owner_once() {
    let asks = [
        (8.0, false, false),
        (4.0, false, false),
        (3.0, true, false),
        (5.5, true, false),
        (9.0, true, false),
        (4.0, false, true), // a card closed by itself in the last day: quiet
    ]
    .map(|(gb, asked, quiet)| super::disk::low_disk_ask(gb, asked, quiet));
    assert_eq!(asks, [None, Some(true), None, None, Some(false), None]);
    let dir = std::env::temp_dir().join(format!("tirith-lowdisk-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("big")).unwrap();
    std::fs::write(dir.join("big/f"), vec![1u8; 300_000]).unwrap();
    let rows = super::disk::biggest_dirs(&dir, 5);
    assert!(rows[0].0.ends_with("big"));
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn diskdiet_clears_idle_build_cache() {
    let root = std::env::temp_dir().join(format!("tirith-builds-{}", std::process::id()));
    ["tirith/cargo", "zoo/cargo"]
        .iter()
        .for_each(|p| std::fs::create_dir_all(root.join(p)).unwrap());
    assert_eq!(
        super::builds::clear_idle_builds(&root, &["zoo".into()]),
        [root.join("tirith")]
    );
    assert!(!root.join("tirith").exists() && root.join("zoo/cargo").is_dir());
    std::fs::remove_dir_all(&root).unwrap();
}
#[test]
fn lane_waits_for_payment_answer() {
    assert!(
        super::ask::is_payment("¿Aprobar 0,74 $ de voces TTS de pago?")
            && !super::ask::is_payment("Which name?")
    );
}
#[test]
fn autopilot_skips_owner_wait_items() {
    let skipped = [
        "Elegir dominio (espera: el dueño decide)",
        "CEO: revisar",
        "Manager de guardia: atender el chat",
    ];
    assert!(skipped.iter().all(|t| super::skip::is_autopilot_skipped(t)));
    assert!(
        !super::skip::is_autopilot_skipped("Arreglar el parser")
            && !super::skip::is_autopilot_skipped("Arreglar el CEO: bug")
    );
}
#[test]
fn autopilot_waits_for_dependency_items() {
    let open = [
        "Generar los vídeos de la demo en 3 idiomas",
        "Subir a YouTube",
    ];
    let up = "Subir los vídeos de la demo a YouTube: wait until they are on main, made by the item «Generar los vídeos de la demo en 3 idiomas»";
    assert!(super::skip::waits_for_open_item(up, &open));
    assert!(!super::skip::waits_for_open_item(up, &["Subir a YouTube"]));
    assert!(!super::skip::waits_for_open_item(
        "Arreglar el parser",
        &open
    ));
}
#[test]
fn stale_owner_questions_close() {
    use crate::manager::stale_reason;
    let off = "Should I turn off the autopilot of tirith?";
    assert_eq!(stale_reason(off, true, false), None); // still on: the question applies
    assert!(stale_reason(off, false, false).is_some()); // already off: stale
    assert!(stale_reason("¿Apagar el autopilot de superpolitika?", false, false).is_some());
    assert!(stale_reason("Enable the autopilot again?", true, false).is_some());
    assert_eq!(
        stale_reason("Enable the autopilot again?", false, false),
        None
    );
    assert_eq!(
        stale_reason("Approve $0.74 for the translation?", false, false),
        None
    );
}
#[test]
fn low_disk_question_closes_when_freed() {
    use crate::manager::stale_reason;
    let q = "Only 4.6 GB free on this disk: lanes will fail with No space left on device.";
    assert_eq!(stale_reason(q, true, false), None); // not 6 h above 10 GB yet
    assert!(stale_reason(q, true, true).is_some());
    assert_eq!(stale_reason("Approve $0.74?", true, true), None);
}
#[test]
fn low_disk_card_closes_after_six_steady_hours() {
    use super::disk_spell::{high_since, recovered};
    let h = 3600;
    // Free GB every hour: up above 10 for 5 h, a dip to 4.8, then 6 h above 10.
    let disk = [
        11.0, 12.0, 10.5, 11.0, 13.0, 4.8, 11.0, 12.0, 11.0, 10.2, 11.0, 12.0, 11.0,
    ];
    let (mut since, mut closes) = (None, vec![]);
    for (i, free) in disk.iter().enumerate() {
        let now = 1_000_000 + i as u64 * h;
        since = high_since(*free, since, now);
        closes.push(recovered(since, now));
    }
    let first = closes.iter().position(|c| *c);
    assert_eq!(first, Some(12)); // the dip at hour 5 restarted the count: 6 h from hour 6
    assert_eq!(high_since(10.0, Some(5), 9), None); // exactly 10 GB is not above
    assert!(!recovered(Some(0), 6 * h - 1) && recovered(Some(0), 6 * h));
}
#[test]
fn low_disk_card_stays_away_a_day_after_closing_itself() {
    use super::disk_spell::quiet;
    let (closed, h) = (Some(1_000_000), 3600);
    assert!(quiet(4.8, closed, 1_000_000 + 23 * h)); // a dip to 4.8 GB the same day: no new card
    assert!(!quiet(1.9, closed, 1_000_000 + h)); // below 2 GB: a new card at once
    assert!(!quiet(4.8, closed, 1_000_000 + 24 * h)); // a day later: a new card again
    assert!(!quiet(4.8, None, 1_000_000)); // never closed by itself
    let ask =
        |free, closed_at, now| super::disk::low_disk_ask(free, false, quiet(free, closed_at, now));
    assert_eq!(ask(4.8, closed, 1_000_000 + h), None);
    assert_eq!(ask(1.5, closed, 1_000_000 + h), Some(true));
}
/// A temp project `clnp` known to a fresh App at its own home: (app, repo, base). Its committed .gitignore ignores the owner's folders and the build caches.
async fn cleanup_fixture(
    name: &str,
) -> (crate::app::Shared, std::path::PathBuf, std::path::PathBuf) {
    let base = std::env::temp_dir().join(format!("tirith-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let base = base.canonicalize().unwrap();
    let (repo, home) = (base.join("repo"), base.join("home"));
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::write(
        repo.join(".gitignore"),
        "private/\nevidence/\ntarget/\nnode_modules/\nbuild/\n",
    )
    .unwrap();
    std::fs::write(repo.join("README"), "hello\n").unwrap();
    for a in [
        "init -q",
        "config user.email t@t",
        "config user.name t",
        "add .",
        "commit -qm i",
    ] {
        crate::app::git(&repo, &a.split(' ').collect::<Vec<_>>())
            .await
            .unwrap();
    }
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(
        home.join("config.toml"),
        format!(
            "[network]\nsandbox = false\n\n[[projects]]\nid = \"clnp\"\nrepo = \"{}\"\n",
            repo.display()
        ),
    )
    .unwrap();
    (crate::app::App::open_at(home), repo, base)
}
/// A lane of the fixture project in its own worktree on `lane/<id>`, saved in the app.
async fn cleanup_lane_fixture(
    app: &crate::app::Shared,
    repo: &std::path::Path,
    id: &str,
) -> crate::app::Lane {
    let ws = repo.parent().unwrap().join(format!("ws-{id}"));
    crate::app::add_worktree(repo, &ws, Some(&format!("lane/{id}")), &[])
        .await
        .unwrap();
    let lane = crate::app::Lane {
        id: id.into(),
        project: "clnp".into(),
        workspace: ws.display().to_string(),
        branch: format!("lane/{id}"),
        status: "failed".into(),
        ..Default::default()
    };
    app.save_lane(&lane);
    lane
}
#[tokio::test]
async fn lane_done_leaves_no_worktree() {
    let (app, repo, base) = cleanup_fixture("done").await;
    // A merged lane: worktree, branch, log, brief and its run logs go at once; its ignored files still reach the project.
    let lane = cleanup_lane_fixture(&app, &repo, "done-1").await;
    let ws = std::path::PathBuf::from(&lane.workspace);
    std::fs::create_dir_all(ws.join("private")).unwrap();
    std::fs::write(ws.join("private/keep.txt"), "owner doc").unwrap();
    let (log, brief, run_log, other_log) = (
        app.home.join("logs/lanes/done-1.log"),
        app.home.join("briefs/done-1.md"),
        app.home.join("logs/runs/77.log"),
        app.home.join("logs/runs/78.log"),
    );
    [&log, &brief, &run_log, &other_log]
        .iter()
        .for_each(|p| std::fs::write(p, "x").unwrap());
    app.insert("INSERT INTO runs (lane, project, stage, status, log) VALUES ('done-1', 'clnp', 'check done-1', 'passed', ?1)", rusqlite::params![run_log.display().to_string()]);
    app.insert("INSERT INTO runs (lane, project, stage, status, log) VALUES ('done-1b', 'clnp', 'test', 'passed', ?1)", rusqlite::params![other_log.display().to_string()]);
    super::cleanup::cleanup_lane(&app, &lane, true).await;
    assert!(!ws.exists(), "a merged lane's worktree goes at once");
    assert!(
        crate::app::git(&repo, &["rev-parse", "--verify", "-q", "lane/done-1"])
            .await
            .is_err(),
        "a merged lane's branch goes"
    );
    assert!(
        !log.exists() && !brief.exists() && !run_log.exists(),
        "a merged lane's log, brief and check logs go at once"
    );
    assert!(
        other_log.exists(),
        "another lane's run log (an id containing this one's) stays"
    );
    assert_eq!(app.lane("done-1").map(|l| l.workspace), Some(String::new()));
    assert_eq!(
        std::fs::read_to_string(repo.join("private/keep.txt")).unwrap(),
        "owner doc"
    );
    assert!(
        !crate::app::git(&repo, &["worktree", "list", "--porcelain"])
            .await
            .unwrap()
            .contains(&ws.display().to_string()),
        "pruned: git holds no registration of it"
    );
    // A stopped lane: its uncommitted work is saved on its (kept) branch, the worktree goes, and its log goes only after 24 h.
    let mut lane2 = cleanup_lane_fixture(&app, &repo, "done-2").await;
    let ws2 = std::path::PathBuf::from(&lane2.workspace);
    std::fs::write(ws2.join("README"), "changed\n").unwrap();
    std::fs::write(ws2.join("loose.txt"), "new\n").unwrap();
    let log2 = app.home.join("logs/lanes/done-2.log");
    std::fs::write(&log2, "x").unwrap();
    super::cleanup::cleanup_lane(&app, &lane2, false).await;
    assert!(!ws2.exists(), "a stopped lane's worktree goes at once");
    assert_eq!(
        crate::app::git(&repo, &["show", "lane/done-2:README"])
            .await
            .unwrap(),
        "changed",
        "its uncommitted work was saved on its branch"
    );
    assert_eq!(
        crate::app::git(&repo, &["show", "lane/done-2:loose.txt"])
            .await
            .unwrap(),
        "new"
    );
    assert!(log2.exists(), "a stopped lane keeps its log for now");
    lane2 = app.lane("done-2").unwrap();
    lane2.ended_at = Some(
        (chrono::Utc::now() - chrono::Duration::hours(25))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string(),
    );
    app.save_lane(&lane2);
    super::sweep::sweep_cleanups(&app, &[lane2]).await;
    assert!(!log2.exists(), "a stopped lane's log goes after 24 h");
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
}
#[tokio::test]
async fn private_files_move_to_project() {
    let (app, repo, base) = cleanup_fixture("priv").await;
    std::fs::create_dir_all(repo.join("private")).unwrap();
    std::fs::write(repo.join("private/existing.txt"), "project version").unwrap();
    std::fs::create_dir_all(repo.join("evidence")).unwrap();
    std::fs::write(repo.join("evidence/same.txt"), "same").unwrap();
    let lane = cleanup_lane_fixture(&app, &repo, "priv-1").await;
    let ws = std::path::PathBuf::from(&lane.workspace);
    for (file, text) in [
        ("private/doc.txt", "lane doc"),
        ("private/existing.txt", "lane version"),
        ("evidence/same.txt", "same"),
        ("evidence/nested/deep.txt", "deep"),
        ("target/junk", "x"),
        ("node_modules/pkg.js", "x"),
        ("sub/build/out", "x"),
        ("secret.txt", "s3cret"),
    ] {
        let p = ws.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    // Ignored only by the lane's own .gitignore (not on main): it must land in the project kept out of git there.
    std::fs::write(
        ws.join(".gitignore"),
        "private/\nevidence/\ntarget/\nnode_modules/\nbuild/\nsecret.txt\n",
    )
    .unwrap();
    super::cleanup::cleanup_lane(&app, &lane, false).await;
    assert!(!ws.exists());
    assert_eq!(
        std::fs::read_to_string(repo.join("private/doc.txt")).unwrap(),
        "lane doc"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("private/existing.txt")).unwrap(),
        "project version",
        "nothing in the project is overwritten"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("private/existing-priv-1.txt")).unwrap(),
        "lane version",
        "a different file lands next to it with the lane's id in its name"
    );
    assert!(
        !repo.join("evidence/same-priv-1.txt").exists(),
        "an identical file needs no side copy"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("evidence/nested/deep.txt")).unwrap(),
        "deep"
    );
    assert!(
        !repo.join("target").exists()
            && !repo.join("node_modules").exists()
            && !repo.join("sub").exists(),
        "the ignored build caches go with the worktree, never to the project"
    );
    assert_eq!(
        std::fs::read_to_string(repo.join("secret.txt")).unwrap(),
        "s3cret"
    );
    assert!(
        std::fs::read_to_string(repo.join(".git/info/exclude"))
            .unwrap()
            .contains("/secret.txt"),
        "a path the project does not ignore joins .git/info/exclude"
    );
    assert!(
        crate::app::git(&repo, &["check-ignore", "-q", "--", "secret.txt"])
            .await
            .is_ok()
    );
    assert_eq!(
        crate::app::git(&repo, &["status", "--porcelain"])
            .await
            .unwrap(),
        "",
        "everything moved in stays out of git in the project"
    );
    assert!(
        crate::app::git(&repo, &["show", "lane/priv-1:.gitignore"])
            .await
            .unwrap()
            .contains("secret.txt"),
        "its uncommitted work was saved on its branch"
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
}
#[tokio::test]
async fn moved_folder_stays_excluded() {
    let (app, repo, base) = cleanup_fixture("moved").await;
    // As in the incident, the `.private` folder sits beside tracked work, so git reports it itself as the ignored folder.
    std::fs::create_dir_all(repo.join("research/konsens")).unwrap();
    std::fs::write(repo.join("research/konsens/README"), "tracked\n").unwrap();
    crate::app::git(&repo, &["add", "research"]).await.unwrap();
    crate::app::git(&repo, &["commit", "-qm", "research"])
        .await
        .unwrap();
    let lane = cleanup_lane_fixture(&app, &repo, "moved-1").await;
    let ws = std::path::PathBuf::from(&lane.workspace);
    // The incident's shape: a Windows-zip name with `\`, spaces and `[` inside a folder only the lane ignores. A per-file exclude line would let `\` escape the next character and git would still see it as new.
    let rel = "research/konsens/.private/documents/Unterlagen\\Vergabe [1].pdf";
    let p = ws.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "pdf").unwrap();
    std::fs::write(p.parent().unwrap().join("Otro\\Doc [2].pdf"), "pdf2").unwrap();
    std::fs::write(
        ws.join(".gitignore"),
        "private/\nevidence/\ntarget/\nnode_modules/\nbuild/\n.private/\n",
    )
    .unwrap();
    super::cleanup::cleanup_lane(&app, &lane, false).await;
    assert_eq!(std::fs::read_to_string(repo.join(rel)).unwrap(), "pdf");
    let exclude = std::fs::read_to_string(repo.join(".git/info/exclude")).unwrap();
    assert_eq!(
        exclude
            .lines()
            .filter(|l| l.contains(".private"))
            .collect::<Vec<_>>(),
        ["/research/konsens/.private/"],
        "one line for the whole folder moved, not one per file: {exclude}"
    );
    assert!(
        crate::app::git(&repo, &["check-ignore", "-q", "--", rel])
            .await
            .is_ok(),
        "a name with \\, spaces and [ stays ignored"
    );
    assert_eq!(
        crate::app::git(&repo, &["status", "--porcelain"])
            .await
            .unwrap(),
        "",
        "git add -A in the project would take nothing moved in"
    );
    // Already moved before the fix, with its broken per-file line: the startup sweep heals it by excluding its folder.
    let old = "old/.private/documents/Bad\\Name [2].pdf";
    let p = repo.join(old);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, "old").unwrap();
    std::fs::write(repo.join(".git/info/exclude"), format!("{exclude}/{old}\n")).unwrap();
    assert!(
        crate::app::git(&repo, &["check-ignore", "-q", "--", old])
            .await
            .is_err(),
        "the broken per-file line leaves it visible"
    );
    super::sweep::sweep_cleanups(&app, &[]).await;
    assert!(
        crate::app::git(&repo, &["check-ignore", "-q", "--", old])
            .await
            .is_ok(),
        "the startup sweep excludes its folder"
    );
    assert!(std::fs::read_to_string(repo.join(".git/info/exclude"))
        .unwrap()
        .contains("/old/.private/documents/"));
    assert_eq!(
        crate::app::git(&repo, &["status", "--porcelain"])
            .await
            .unwrap(),
        ""
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
}
#[tokio::test]
async fn idle_build_cache_goes() {
    let (app, repo, base) = cleanup_fixture("idle").await;
    assert_eq!(
        crate::factory::current().limits.build_idle_minutes,
        30,
        "the factory's idle limit"
    );
    let build = base.join("build/clnp");
    std::fs::create_dir_all(build.join("cargo/debug")).unwrap();
    std::fs::write(build.join("cargo/debug/x"), "x").unwrap();
    let merge_dir = base.join("merge-wt");
    crate::app::add_worktree(&repo, &merge_dir, None, &[])
        .await
        .unwrap();
    let now = crate::app::now_s();
    assert!(
        !super::idle::drop_idle_cache(&repo, &build, &merge_dir, true, now - 7200, now, 30).await,
        "a project with work under way keeps its cache and merge folder"
    );
    assert!(
        !super::idle::drop_idle_cache(&repo, &build, &merge_dir, false, now - 60, now, 30).await,
        "idle for less than the limit keeps them"
    );
    assert!(build.exists() && merge_dir.exists());
    assert!(
        super::idle::drop_idle_cache(&repo, &build, &merge_dir, false, now - 7200, now, 30).await,
        "idle for longer than the limit: both go"
    );
    assert!(!build.exists() && !merge_dir.exists());
    assert!(
        !crate::app::git(&repo, &["worktree", "list", "--porcelain"])
            .await
            .unwrap()
            .contains(&merge_dir.display().to_string()),
        "the merge folder is pruned, not just deleted"
    );
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
}
#[tokio::test]
async fn manager_sessions_build_in_the_shared_cache() {
    use tokio::io::AsyncReadExt;
    let (app, _repo, base) = cleanup_fixture("cargoenv").await;
    for (role, project, want) in [
        ("manager", "clnp", app.home.join("build/clnp/cargo")),
        ("ceo", "", app.home.join("build/ceo/cargo")),
    ] {
        let argv = ["sh", "-c", "printf %s \"$CARGO_TARGET_DIR\""]
            .map(String::from)
            .into();
        let (mut child, _stdin, mut stdout) =
            crate::manager::spawn_chat(&app, role, project, argv).unwrap();
        let mut out = String::new();
        stdout.read_to_string(&mut out).await.unwrap();
        let _ = child.wait().await;
        assert_eq!(out, want.display().to_string(), "a {role} session builds into the shared cache, so its cargo leaves no target/ in a project folder");
    }
    drop(app);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_lanes_next_agent_does_not_inherit_out_of_credits() {
    let start = super::logscan::RUN_START;
    let log = format!("{start}t1\nCredit balance is too low\n{start}t2\nDone: committed ok.txt\n");
    let now = super::logscan::this_run(&log);
    assert!(!crate::models::out_of_credits(now), "{now}");
    assert!(
        crate::models::out_of_credits(&log),
        "which is what failed every fallback"
    );
    assert_eq!(super::logscan::this_run("no mark"), "no mark");
}

#[tokio::test]
async fn lane_done_leaves_no_temp() {
    let (app, repo, _base) = cleanup_fixture("temp").await;
    // What an agent keeps outside its worktree lives beside it and goes with it: a merged lane's, and a stopped one's.
    for (id, merged) in [("temp-1", true), ("temp-2", false)] {
        let lane = cleanup_lane_fixture(&app, &repo, id).await;
        let ws = std::path::PathBuf::from(&lane.workspace);
        let given = super::temp::given("AGENT_TMP", &ws);
        let tmp = super::temp::of(&ws);
        assert_eq!(
            given,
            vec![("AGENT_TMP".to_string(), tmp.display().to_string())]
        );
        assert_eq!(
            tmp.parent(),
            ws.parent(),
            "beside the worktree, where agents may write"
        );
        assert!(
            tmp.is_dir() && !tmp.starts_with(&ws),
            "made, and no part of the worktree"
        );
        let scratch = tmp.join("agent-501/session/scratchpad/target/debug");
        std::fs::create_dir_all(&scratch).unwrap();
        std::fs::write(scratch.join("big"), "a gigabyte").unwrap();
        super::cleanup::cleanup_lane(&app, &lane, merged).await;
        assert!(
            !ws.exists() && !tmp.exists(),
            "{id}: the temporary folder goes with the worktree"
        );
    }
    assert!(
        super::temp::given("", std::path::Path::new("/nowhere/slot-1")).is_empty(),
        "an agent the catalog names no variable for keeps the system's folder"
    );
}

#[test]
fn a_temp_folder_without_its_worktree_goes_at_the_sweep() {
    let dir = std::env::temp_dir().join(format!("tirith-lane-temp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for name in [
        "slot-1",
        "slot-1.tmp/kept",
        "slot-2.tmp/gone",
        "merge",
        "notes.tmp",
        "slot-9",
    ] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    super::temp::sweep(&dir);
    let left = |name: &str| dir.join(name).exists();
    assert!(left("slot-1.tmp/kept"), "a living lane keeps its own");
    assert!(!left("slot-2.tmp"), "one whose worktree is gone goes");
    assert!(
        left("merge") && left("notes.tmp") && left("slot-9") && left("slot-1"),
        "nothing else is touched"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_fresh_slot_starts_with_no_old_temp() {
    // A folder of the test's own: a project's real lanes folder is under the home every test shares.
    let dir = std::env::temp_dir().join(format!("tirith-fresh-slot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("slot-1.tmp/old")).unwrap();
    assert_eq!(super::worktree::next_slot(&dir), dir.join("slot-1"));
    assert!(
        !dir.join("slot-1.tmp").exists(),
        "a slot number used again does not inherit an older lane's files"
    );
    std::fs::create_dir_all(dir.join("slot-1")).unwrap();
    std::fs::create_dir_all(dir.join("slot-1.tmp/mine")).unwrap();
    assert_eq!(super::worktree::next_slot(&dir), dir.join("slot-2"));
    assert!(
        dir.join("slot-1.tmp/mine").exists(),
        "a living lane's stays"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_lane_writes_in_its_own_temp_folder_and_in_no_other() {
    let (app, _repo, _base) = cleanup_fixture("temprule").await;
    let project = app.cfg().project("clnp").cloned().unwrap();
    // Only compared, never written: a project's lanes folder is under the home every test shares.
    let dir = project.lanes_dir();
    let lane = crate::app::Lane {
        id: "t-1".into(),
        project: "clnp".into(),
        workspace: dir.join("slot-1").display().to_string(),
        status: "running".into(),
        ..Default::default()
    };
    let write = |path: &str| {
        let file = dir.join(path).display().to_string();
        let asked = serde_json::json!({"file_path": file, "content": "x"});
        let (tool, input) = crate::rules::normalize("Write", &asked, "");
        crate::rules::check(&app, &tool, &input, Some(&lane), Some(&project), None)
    };
    assert_eq!(write("slot-1/src/a.rs"), None, "its worktree");
    assert_eq!(
        write("slot-1.tmp/agent-501/session/scratchpad/notes.md"),
        None,
        "its agent's scratch files, beside the worktree"
    );
    for other in [
        "slot-2/src/a.rs",
        "slot-2.tmp/agent-501/session/x",
        "slot-10.tmp/x",
    ] {
        let why = write(other).unwrap_or_default();
        assert!(why.contains("only inside its own copy"), "{other}: {why}");
    }
}
