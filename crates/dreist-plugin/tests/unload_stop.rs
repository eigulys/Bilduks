//! Dreist #174: the last instance stops long background jobs instead of
//! waiting them out (its own test binary: one plugin instance at a time,
//! and the stop request is process-wide).

use std::time::Duration;

/// A long job (an export, a file search) that checks `jobs::stopping` ends
/// when the last instance goes, instead of outliving the 3 s wait.
#[test]
fn the_last_instance_stops_long_jobs() {
    let plugin = dreist_plugin::DreistPlugin::default();
    dreist_engine::jobs::spawn("unload-long-test", || {
        let until = std::time::Instant::now() + Duration::from_secs(60);
        while !dreist_engine::jobs::stopping() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
    })
    .unwrap();
    let t = std::time::Instant::now();
    drop(plugin);
    assert!(t.elapsed() < Duration::from_secs(2), "stopped, not timed out");
    assert_eq!(dreist_engine::jobs::running(), 0);
}
