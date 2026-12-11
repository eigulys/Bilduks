//! The missing-files search ends early while the background jobs are being
//! stopped (its own test binary: the stop request is process-wide).

use std::time::Duration;

/// The file search ends at once while the jobs are being stopped.
#[test]
fn file_search_stops_with_the_jobs() {
    let dir = std::env::temp_dir().join(format!("dreist-find-stop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.wav"), b"").unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let d = dir.clone();
    dreist_engine::jobs::spawn("find-stop-test", move || {
        let until = std::time::Instant::now() + Duration::from_secs(60);
        while !dreist_engine::jobs::stopping() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        let st = std::sync::Mutex::new(dreist_editor::filefind::JobState { found: vec![None], ..Default::default() });
        let _ = tx.send(dreist_editor::filefind::search_location(&d, 1.0, &["missing.wav".to_string()], &st));
    })
    .unwrap();
    assert!(dreist_engine::jobs::stop_all(Duration::from_secs(10)));
    assert!(rx.recv().unwrap(), "the search ended early");
    let _ = std::fs::remove_dir_all(&dir);
}
