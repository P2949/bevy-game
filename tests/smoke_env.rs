//! Regression test: unknown `BEVY_GAME_SMOKE` values must be rejected before any window or GPU
//! is touched, with a non-zero exit status (they used to fall through to the default path).
//! Needs the `dev` feature because the smoke driver is a dev tool.
#![cfg(feature = "dev")]

use std::process::Command;

fn run(value: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_bevy-game"))
        .env("BEVY_GAME_SMOKE", value)
        // Make absolutely sure no display is reachable: rejection must happen first.
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .output()
        .expect("run bevy-game")
}

#[test]
fn unknown_smoke_values_exit_non_zero_with_a_clear_message() {
    for bad in ["bogus", "", "0", "Inspector"] {
        let out = run(bad);
        assert_eq!(out.status.code(), Some(2), "value {bad:?}: {out:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("unknown BEVY_GAME_SMOKE value"),
            "value {bad:?}: stderr was {stderr}"
        );
    }
}

/// A failure inside the running app must reach the process exit status (`main` used to discard
/// `AppExit`, so a failed smoke run exited 0). This needs a window and a GPU, so `validate` cannot
/// run it; run it on a throwaway display with `cargo test --features dev -- --ignored`.
#[test]
#[ignore = "needs a display and a GPU"]
fn failure_in_the_running_app_exits_non_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_bevy-game"))
        .env("BEVY_GAME_SMOKE", "fail")
        .env("BEVY_ASSET_ROOT", env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run the game");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {stdout}\nstderr: {stderr}"
    );
    assert!(stderr.contains("SMOKE FAIL"), "stderr: {stderr}");
}
