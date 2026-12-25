//! Development tools, compiled only with the `dev` feature.
//!
//! * Inspector: `DefaultPlugins` already includes the hidden inspector overlay (F12) when the
//!   engine's `inspector` feature is on; [`crate::player::Player`] is reflected so its `speed`
//!   is editable there.
//! * F1 toggles gizmos, F3 toggles UI debug outlines, F4 toggles the FPS/frame-time overlay.
//! * `BEVY_GAME_SMOKE` runs a scripted, self-asserting smoke test of the real windowed app with
//!   Bevy's synthetic input (see [`SmokeMode`]). Synthetic input is injected inside the app; it
//!   does not exercise the OS keyboard/seat path, and a triggered audio cue is not the same as
//!   audible playback. Exit status is 0 only if every assertion held.

use crate::{
    feedback::BlipCue,
    player::{MoveIntent, Player},
};
use bevy::{
    app::AppExit,
    dev_tools::{
        fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin},
        synthetic_input::{self, KeyAction},
    },
    prelude::*,
    ui_render::GlobalUiDebugOptions,
};

/// Simulation time W must drive the player before it is released.
const HOLD_SECS: f32 = 0.75;
/// Allowed relative error between travelled distance and `speed * time`.
const TRAVEL_TOLERANCE: f32 = 0.02;
/// Sideways drift tolerated while only W is held.
const MAX_SIDEWAYS_DRIFT: f32 = 0.01;

/// Scripted smoke modes selected by `BEVY_GAME_SMOKE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmokeMode {
    /// `1` or `move`: hold W for a fixed simulation time, tap Space; assert the travel matches the
    /// player speed and the Space cue was triggered in-app (not that it was audible).
    Move,
    /// `inspector`: F12, select Beacon, expand Player, click the `speed` field, type, and assert
    /// the reflected `Player.speed` changed. COORDINATE-BASED: the field position (1188, 284)
    /// is specific to the default 1280x800 window and this Bevy pin's inspector layout; on other
    /// layouts this mode reports a failure rather than a pass.
    Inspector,
    /// `toggles`: F3, F1, F4 in turn; assert the resulting debug-tool state.
    Toggles,
    /// `fail`: report a failure after 120 frames, to check that it reaches the exit status.
    Fail,
}

/// Parse `BEVY_GAME_SMOKE`. `None` (unset) disables smoke; unknown values are an error.
pub fn parse_smoke_mode(value: Option<&str>) -> Result<Option<SmokeMode>, String> {
    match value {
        None => Ok(None),
        Some("1") | Some("move") => Ok(Some(SmokeMode::Move)),
        Some("inspector") => Ok(Some(SmokeMode::Inspector)),
        Some("toggles") => Ok(Some(SmokeMode::Toggles)),
        Some("fail") => Ok(Some(SmokeMode::Fail)),
        Some(other) => Err(format!(
            "unknown BEVY_GAME_SMOKE value {other:?} (expected 1, move, inspector, toggles or fail)"
        )),
    }
}

/// Validate `BEVY_GAME_SMOKE` before any window or GPU resource exists; exit 2 on an unknown value.
/// (The plugin also rejects it, as a backstop, if this was not called.)
pub fn preflight_smoke_env() {
    let raw = std::env::var_os("BEVY_GAME_SMOKE").map(|v| v.to_string_lossy().into_owned());
    if let Err(message) = parse_smoke_mode(raw.as_deref()) {
        eprintln!("SMOKE FAIL: {message}");
        std::process::exit(2);
    }
}

pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FpsOverlayPlugin::default())
            .init_resource::<GizmosEnabled>()
            .add_systems(Update, (toggle_keys, draw_gizmos));
        let raw = std::env::var_os("BEVY_GAME_SMOKE").map(|v| v.to_string_lossy().into_owned());
        match parse_smoke_mode(raw.as_deref()) {
            Ok(None) => {}
            Ok(Some(mode)) => {
                app.insert_resource(SmokeState::new(mode))
                    .init_resource::<synthetic_input::InputQueue>()
                    .add_systems(
                        Update,
                        (smoke_driver, synthetic_input::write_due_input).chain(),
                    );
                if mode == SmokeMode::Move {
                    app.add_systems(PostUpdate, measure_movement);
                }
            }
            Err(message) => {
                app.insert_resource(SmokeRejected(message))
                    .add_systems(Update, reject_smoke);
            }
        }
    }
}

#[derive(Resource)]
struct SmokeRejected(String);

/// Unknown `BEVY_GAME_SMOKE` values must not fall through to a default path: exit 2.
fn reject_smoke(world: &mut World) {
    let message = world.resource::<SmokeRejected>().0.clone();
    error!("SMOKE FAIL: {message}");
    world.write_message(AppExit::from_code(2));
}

#[derive(Resource)]
struct SmokeState {
    mode: SmokeMode,
    frame: u32,
    start_translation: Option<Vec3>,
    start_speed: Option<f32>,
    audio_triggered: bool,
    moving_secs: f32,
    released_frame: Option<u32>,
}

impl SmokeState {
    fn new(mode: SmokeMode) -> Self {
        Self {
            mode,
            frame: 0,
            start_translation: None,
            start_speed: None,
            audio_triggered: false,
            moving_secs: 0.0,
            released_frame: None,
        }
    }
}

fn send(world: &mut World, code: KeyCode, action: KeyAction) {
    synthetic_input::key(world, None, code, None, None, action).expect("synthetic key");
}

/// `BEVY_GAME_SMOKE_KEEP` is honoured only when it is exactly `1`.
fn keep_running(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Report the verdict and exit (0 on success, 1 on failure). `BEVY_GAME_SMOKE_KEEP=1` leaves a
/// passing app running so an external observer can capture it.
fn finish(world: &mut World, ok: bool, what: &str) {
    if ok {
        info!("SMOKE PASS: {what}");
        if !keep_running(std::env::var("BEVY_GAME_SMOKE_KEEP").ok().as_deref()) {
            world.write_message(AppExit::Success);
        }
    } else {
        error!("SMOKE FAIL: {what}");
        world.write_message(AppExit::from_code(1));
    }
}

fn player_snapshot(world: &mut World) -> Option<(Vec3, f32)> {
    let mut query = world.query::<(&Player, &Transform)>();
    query
        .iter(world)
        .next()
        .map(|(player, transform)| (transform.translation, player.speed))
}

fn smoke_driver(world: &mut World) {
    let (frame, mode) = {
        let mut state = world.resource_mut::<SmokeState>();
        state.frame += 1;
        (state.frame, state.mode)
    };
    if frame == 29 {
        let snapshot = player_snapshot(world);
        let mut state = world.resource_mut::<SmokeState>();
        state.start_translation = snapshot.map(|s| s.0);
        state.start_speed = snapshot.map(|s| s.1);
    }
    match mode {
        SmokeMode::Move => smoke_move(world, frame),
        SmokeMode::Inspector => smoke_inspector(world, frame),
        SmokeMode::Toggles => smoke_toggles(world, frame),
        SmokeMode::Fail => {
            // Not earlier: exiting while pipelines still compile can segfault in teardown.
            if frame == 120 {
                finish(world, false, "requested by BEVY_GAME_SMOKE=fail");
            }
        }
    }
}

/// Frame on which W is pressed.
const PRESS_FRAME: u32 = 30;
/// Give up if the hold time has not accumulated after this many frames.
const MAX_HOLD_FRAMES: u32 = 20_000;

/// Accumulate the simulation time during which the keyboard intent actually drove movement.
/// Runs in `PostUpdate`, so it sees the intent and delta that `Update` just applied.
fn measure_movement(time: Res<Time>, intent: Res<MoveIntent>, mut state: ResMut<SmokeState>) {
    if intent.0 != Vec2::ZERO {
        state.moving_secs += time.delta_secs();
    }
}

/// Displacement must match `speed * simulated time`, independent of the frame rate.
fn move_verdict(delta: Vec3, speed: f32, moving_secs: f32) -> Result<(), String> {
    if !(delta.is_finite() && speed.is_finite() && moving_secs.is_finite()) {
        return Err(format!(
            "non-finite measurement: delta={delta} speed={speed} moving_secs={moving_secs}"
        ));
    }
    if speed <= 0.0 {
        return Err(format!("Player.speed is {speed}; travel proves nothing"));
    }
    if moving_secs < HOLD_SECS {
        return Err(format!(
            "W drove movement for only {moving_secs:.3}s of simulation time (need {HOLD_SECS})"
        ));
    }
    let expected = speed * moving_secs;
    if (-delta.z - expected).abs() > expected * TRAVEL_TOLERANCE
        || delta.x.abs() > MAX_SIDEWAYS_DRIFT
        || delta.y.abs() > MAX_SIDEWAYS_DRIFT
    {
        return Err(format!(
            "expected forward travel {expected:.3} ({speed} m/s for {moving_secs:.3}s), got dz={:.3} dx={:.3} dy={:.3}",
            delta.z, delta.x, delta.y
        ));
    }
    Ok(())
}

/// The edit must leave a usable speed that contains the typed digit. Where the cursor lands inside
/// the field is not asserted (4.0 with a typed 9 can read 94 or 49).
fn inspector_verdict(before: f32, after: f32) -> bool {
    after.is_finite() && after > 0.0 && after != before && after.to_string().contains('9')
}

fn blip_cues(world: &mut World) -> usize {
    let mut cues = world.query_filtered::<(), (With<BlipCue>, With<AudioPlayer>)>();
    cues.iter(world).count()
}

/// Hold W for a measured simulation duration, tap Space, then assert travel and the Space cue.
fn smoke_move(world: &mut World, frame: u32) {
    if frame < PRESS_FRAME {
        return;
    }
    if frame == PRESS_FRAME {
        send(world, KeyCode::KeyW, KeyAction::Press);
        return;
    }
    let (released, moving_secs) = {
        let state = world.resource::<SmokeState>();
        (state.released_frame, state.moving_secs)
    };
    let Some(released) = released else {
        if moving_secs >= HOLD_SECS {
            send(world, KeyCode::KeyW, KeyAction::Release);
            world.resource_mut::<SmokeState>().released_frame = Some(frame);
        } else if frame > PRESS_FRAME + MAX_HOLD_FRAMES {
            finish(
                world,
                false,
                "W never accumulated the required movement time",
            );
        }
        return;
    };
    match frame - released {
        10 => {
            if blip_cues(world) != 0 {
                finish(world, false, "a Space cue existed before Space was pressed");
                return;
            }
            send(world, KeyCode::Space, KeyAction::Tap { hold: 3 });
        }
        11..=50 => {
            if blip_cues(world) > 0 {
                world.resource_mut::<SmokeState>().audio_triggered = true;
            }
        }
        60 => {
            let (start, audio, moving_secs) = {
                let state = world.resource::<SmokeState>();
                (
                    state.start_translation,
                    state.audio_triggered,
                    state.moving_secs,
                )
            };
            let (Some(start), Some((now, speed))) = (start, player_snapshot(world)) else {
                finish(world, false, "no player entity");
                return;
            };
            let delta = now - start;
            info!(
                "SMOKE RESULT: beacon dz={:.2} dx={:.3} z={:.2} speed={speed} moving_secs={moving_secs:.3} \
                 space_cue_triggered={audio} (trigger only; audibility is not verified)",
                delta.z, delta.x, now.z
            );
            if let Err(why) = move_verdict(delta, speed, moving_secs) {
                finish(world, false, &why);
            } else if !audio {
                finish(world, false, "Space did not spawn the tagged blip cue");
            } else {
                finish(
                    world,
                    true,
                    "player moved at its speed and Space triggered the blip cue in-app",
                );
            }
        }
        _ => {}
    }
}

/// One toggle every 150 frames; asserts the final debug-tool state.
fn smoke_toggles(world: &mut World, frame: u32) {
    match frame {
        60 => send(world, KeyCode::F3, KeyAction::Tap { hold: 2 }),
        210 => send(world, KeyCode::F1, KeyAction::Tap { hold: 2 }),
        360 => send(world, KeyCode::F4, KeyAction::Tap { hold: 2 }),
        420 => {
            let ui = world.resource::<GlobalUiDebugOptions>().enabled;
            let gizmos = world.resource::<GizmosEnabled>().0;
            let fps = world.resource::<FpsOverlayConfig>().enabled;
            let graph = world
                .resource::<FpsOverlayConfig>()
                .frame_time_graph_config
                .enabled;
            info!(
                "SMOKE RESULT: ui_debug={ui} gizmos={gizmos} fps_overlay={fps} fps_graph={graph}"
            );
            // Defaults are ui=off, gizmos=on, fps=on; one press each flips all three.
            finish(
                world,
                ui && !gizmos && !fps && !graph,
                "F3 enabled UI debug, F1 disabled gizmos, F4 disabled the FPS overlay and graph",
            );
        }
        _ => {}
    }
}

/// Open the inspector, edit `Player.speed` through its UI and assert the value changed.
fn smoke_inspector(world: &mut World, frame: u32) {
    match frame {
        30 => send(world, KeyCode::F12, KeyAction::Tap { hold: 2 }),
        120 => click_row(world, "Beacon"),
        200 => click_row(world, "Player"),
        260 => {
            let mut windows = world.query_filtered::<Entity, With<bevy::window::PrimaryWindow>>();
            let Some(window) = windows.iter(world).next() else {
                finish(world, false, "no primary window");
                return;
            };
            synthetic_input::click(
                world,
                synthetic_input::ClickTarget::Point {
                    window,
                    position: Vec2::new(1188.0, 284.0),
                },
                MouseButton::Left,
                2,
            )
            .expect("synthetic click");
            synthetic_input::type_text(world, Some(window), "9").expect("type");
            send(world, KeyCode::Enter, KeyAction::Tap { hold: 2 });
            info!("SMOKE: typed 9 into the speed field (workstation-specific coordinates)");
        }
        330 => {
            let start = world.resource::<SmokeState>().start_speed;
            let now = player_snapshot(world).map(|s| s.1);
            info!("SMOKE INSPECTOR EDIT RESULT: Player.speed {start:?} -> {now:?}");
            match (start, now) {
                (Some(a), Some(b)) if inspector_verdict(a, b) => {
                    finish(
                        world,
                        true,
                        &format!("Player.speed changed {a} -> {b} through the inspector UI"),
                    );
                }
                _ => finish(
                    world,
                    false,
                    &format!(
                        "Player.speed was not changed by the inspector edit ({start:?} -> {now:?}); the click coordinates may not match this layout"
                    ),
                ),
            }
        }
        _ => {}
    }
}

fn click_row(world: &mut World, label: &str) {
    let mut rows = world.query::<(Entity, &Text)>();
    let row = rows.iter(world).find(|(_, t)| t.0 == label).map(|(e, _)| e);
    match row {
        Some(entity) => {
            synthetic_input::click(
                world,
                synthetic_input::ClickTarget::Node(entity),
                MouseButton::Left,
                2,
            )
            .expect("synthetic click");
            info!("SMOKE: clicked inspector row {label}");
        }
        None => finish(world, false, &format!("inspector row {label} not found")),
    }
}

#[derive(Resource)]
pub struct GizmosEnabled(pub bool);

impl Default for GizmosEnabled {
    fn default() -> Self {
        Self(true)
    }
}

fn toggle_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut gizmos: ResMut<GizmosEnabled>,
    mut ui_debug: ResMut<GlobalUiDebugOptions>,
    mut fps: ResMut<FpsOverlayConfig>,
) {
    if keys.just_pressed(KeyCode::F1) {
        gizmos.0 = !gizmos.0;
        info!("DEV: gizmos enabled = {}", gizmos.0);
    }
    if keys.just_pressed(KeyCode::F3) {
        ui_debug.enabled = !ui_debug.enabled;
        info!("DEV: ui debug enabled = {}", ui_debug.enabled);
    }
    if keys.just_pressed(KeyCode::F4) {
        fps.enabled = !fps.enabled;
        fps.frame_time_graph_config.enabled = fps.enabled;
        info!("DEV: fps overlay enabled = {}", fps.enabled);
    }
}

fn draw_gizmos(
    enabled: Res<GizmosEnabled>,
    mut gizmos: Gizmos,
    players: Query<&Transform, With<Player>>,
) {
    if !enabled.0 {
        return;
    }
    gizmos.grid(
        Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        UVec2::splat(20),
        Vec2::ONE,
        Color::srgba(1.0, 1.0, 1.0, 0.15),
    );
    for transform in &players {
        gizmos.axes(*transform, 1.5);
        gizmos.circle(
            Isometry3d::new(
                transform.translation + Vec3::Y * 0.02,
                Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            ),
            1.0,
            Color::srgb(0.2, 0.9, 0.9),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_mode_parsing_rejects_unknown_values() {
        assert_eq!(parse_smoke_mode(None), Ok(None));
        assert_eq!(parse_smoke_mode(Some("1")), Ok(Some(SmokeMode::Move)));
        assert_eq!(parse_smoke_mode(Some("move")), Ok(Some(SmokeMode::Move)));
        assert_eq!(
            parse_smoke_mode(Some("inspector")),
            Ok(Some(SmokeMode::Inspector))
        );
        assert_eq!(
            parse_smoke_mode(Some("toggles")),
            Ok(Some(SmokeMode::Toggles))
        );
        assert_eq!(parse_smoke_mode(Some("fail")), Ok(Some(SmokeMode::Fail)));
        for bad in ["", "0", "true", "Inspector", "toggle", " 1"] {
            assert!(
                parse_smoke_mode(Some(bad)).is_err(),
                "{bad:?} must be rejected"
            );
        }
    }

    #[test]
    fn keep_running_requires_exactly_one() {
        assert!(keep_running(Some("1")));
        for no in [None, Some(""), Some("0"), Some("true"), Some("1 ")] {
            assert!(!keep_running(no), "{no:?}");
        }
    }

    #[test]
    fn move_verdict_is_based_on_simulation_time_not_frames() {
        let travel = |z: f32| Vec3::new(0.0, 0.0, -z);
        assert!(move_verdict(travel(3.0), 4.0, 0.75).is_ok());
        assert!(move_verdict(travel(6.0), 4.0, 1.5).is_ok());
        // Too short a hold, too little or too much travel, sideways drift, no movement.
        assert!(move_verdict(travel(2.0), 4.0, 0.5).is_err());
        assert!(move_verdict(travel(1.0), 4.0, 0.75).is_err());
        assert!(move_verdict(travel(4.0), 4.0, 0.75).is_err());
        assert!(move_verdict(Vec3::new(0.5, 0.0, -3.0), 4.0, 0.75).is_err());
        assert!(move_verdict(Vec3::ZERO, 4.0, 0.0).is_err());
    }

    #[test]
    fn move_verdict_rejects_vertical_drift_zero_speed_and_non_finite_values() {
        let ahead = Vec3::new(0.0, 0.0, -3.0);
        assert!(move_verdict(Vec3::new(0.0, 0.5, -3.0), 4.0, 0.75).is_err());
        assert!(move_verdict(Vec3::ZERO, 0.0, 0.75).is_err());
        assert!(move_verdict(Vec3::new(0.0, 0.0, 3.0), -4.0, 0.75).is_err());
        for bad in [f32::NAN, f32::INFINITY] {
            assert!(move_verdict(Vec3::new(bad, 0.0, -3.0), 4.0, 0.75).is_err());
            assert!(move_verdict(Vec3::new(0.0, 0.0, bad), 4.0, 0.75).is_err());
            assert!(move_verdict(ahead, bad, 0.75).is_err());
            assert!(move_verdict(ahead, 4.0, bad).is_err());
        }
    }

    #[test]
    fn inspector_verdict_needs_the_typed_digit() {
        assert!(inspector_verdict(4.0, 94.0));
        assert!(inspector_verdict(4.0, 49.0));
        for after in [4.0, 0.0, 5.0, -9.0, f32::NAN, f32::INFINITY] {
            assert!(!inspector_verdict(4.0, after), "{after}");
        }
    }
}
