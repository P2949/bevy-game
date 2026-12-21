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
