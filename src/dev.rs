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

use crate::player::Player;
use bevy::{
    app::AppExit,
    dev_tools::{
        fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin},
        synthetic_input::{self, KeyAction},
    },
    prelude::*,
    ui_render::GlobalUiDebugOptions,
};

/// Minimum forward (-Z) travel the default smoke must observe after holding W for 60 frames.
const MIN_FORWARD_TRAVEL: f32 = 0.5;
/// Sideways drift tolerated while only W is held.
const MAX_SIDEWAYS_DRIFT: f32 = 0.01;

/// Scripted smoke modes selected by `BEVY_GAME_SMOKE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmokeMode {
    /// `1` or `move`: hold W, tap Space; assert the player moved forward and the audio cue was
    /// triggered in-app (not that it was audible).
    Move,
    /// `inspector`: F12, select Beacon, expand Player, click the `speed` field, type, and assert
    /// the reflected `Player.speed` changed. COORDINATE-BASED: the field position (1188, 284)
    /// is specific to the default 1280x800 window and this Bevy pin's inspector layout; on other
    /// layouts this mode reports a failure rather than a pass.
    Inspector,
    /// `toggles`: F3, F1, F4 in turn; assert the resulting debug-tool state.
    Toggles,
}

/// Parse `BEVY_GAME_SMOKE`. `None` (unset) disables smoke; unknown values are an error.
pub fn parse_smoke_mode(value: Option<&str>) -> Result<Option<SmokeMode>, String> {
    match value {
        None => Ok(None),
        Some("1") | Some("move") => Ok(Some(SmokeMode::Move)),
        Some("inspector") => Ok(Some(SmokeMode::Inspector)),
        Some("toggles") => Ok(Some(SmokeMode::Toggles)),
        Some(other) => Err(format!(
            "unknown BEVY_GAME_SMOKE value {other:?} (expected 1, move, inspector or toggles)"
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
}

impl SmokeState {
    fn new(mode: SmokeMode) -> Self {
        Self {
            mode,
            frame: 0,
            start_translation: None,
            start_speed: None,
            audio_triggered: false,
        }
    }
}

fn send(world: &mut World, code: KeyCode, action: KeyAction) {
    synthetic_input::key(world, None, code, None, None, action).expect("synthetic key");
}

/// Report the verdict and exit (0 on success, 1 on failure). `BEVY_GAME_SMOKE_KEEP=1` leaves a
/// passing app running so an external observer can capture it.
fn finish(world: &mut World, ok: bool, what: &str) {
    if ok {
        info!("SMOKE PASS: {what}");
        if std::env::var_os("BEVY_GAME_SMOKE_KEEP").is_none() {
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
    }
}

/// Hold W for 60 frames, tap Space, then assert movement and the in-app audio trigger.
fn smoke_move(world: &mut World, frame: u32) {
    match frame {
        30 => send(world, KeyCode::KeyW, KeyAction::Press),
        90 => send(world, KeyCode::KeyW, KeyAction::Release),
        100 => send(world, KeyCode::Space, KeyAction::Tap { hold: 3 }),
        101..=140 => {
            let mut players = world.query::<&AudioPlayer>();
            if players.iter(world).next().is_some() {
                world.resource_mut::<SmokeState>().audio_triggered = true;
            }
        }
        160 => {
            let (start, audio) = {
                let state = world.resource::<SmokeState>();
                (state.start_translation, state.audio_triggered)
            };
            let (Some(start), Some((now, speed))) = (start, player_snapshot(world)) else {
                finish(world, false, "no player entity");
                return;
            };
            let delta = now - start;
            info!(
                "SMOKE RESULT: beacon dz={:.2} dx={:.3} z={:.2} speed={speed} audio_cue_triggered={audio} \
                 (trigger only; audibility is not verified)",
                delta.z, delta.x, now.z
            );
            let moved = delta.z < -MIN_FORWARD_TRAVEL && delta.x.abs() < MAX_SIDEWAYS_DRIFT;
            if !moved {
                finish(
                    world,
                    false,
                    &format!(
                        "expected forward travel > {MIN_FORWARD_TRAVEL}, got dz={:.3} dx={:.3}",
                        delta.z, delta.x
                    ),
                );
            } else if !audio {
                finish(world, false, "Space did not spawn an AudioPlayer");
            } else {
                finish(
                    world,
                    true,
                    "player moved forward and the audio cue was triggered in-app",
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
                (Some(a), Some(b)) if b.is_finite() && b != a => {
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
        for bad in ["", "0", "true", "Inspector", "toggle", " 1"] {
            assert!(
                parse_smoke_mode(Some(bad)).is_err(),
                "{bad:?} must be rejected"
            );
        }
    }
}
