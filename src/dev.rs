//! Development tools, compiled only with the `dev` feature.
//!
//! * Inspector: `DefaultPlugins` already includes the hidden inspector overlay (F12) when the
//!   engine's `inspector` feature is on; [`crate::player::Player`] is reflected so its `speed`
//!   is editable there.
//! * F1 toggles gizmos, F3 toggles UI debug outlines, F4 toggles the FPS/frame-time overlay.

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

pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FpsOverlayPlugin::default())
            .init_resource::<GizmosEnabled>()
            .add_systems(Update, (toggle_keys, draw_gizmos));
        // Opt-in scripted modes (see `smoke_driver`).
        // Opt-in runtime smoke test: BEVY_GAME_SMOKE=1 drives the real windowed app with
        // Bevy's synthetic input (as if from the windowing backend), logs evidence and exits.
        if std::env::var_os("BEVY_GAME_SMOKE").is_some() {
            app.init_resource::<SmokeFrame>()
                .init_resource::<synthetic_input::InputQueue>()
                .add_systems(
                    Update,
                    (smoke_driver, synthetic_input::write_due_input).chain(),
                );
        }
    }
}

#[derive(Resource, Default)]
struct SmokeFrame(u32);

fn send(world: &mut World, code: KeyCode, action: KeyAction) {
    synthetic_input::key(world, None, code, None, None, action).expect("synthetic key");
}

/// Scripted input: hold W for ~60 frames, tap Space, then report where the beacon ended up.
fn smoke_driver(world: &mut World) {
    let frame = {
        let mut counter = world.resource_mut::<SmokeFrame>();
        counter.0 += 1;
        counter.0
    };
    if std::env::var("BEVY_GAME_SMOKE").as_deref() == Ok("toggles") {
        // One toggle every 150 frames; an external observer screenshots after each log line.
        match frame {
            60 => send(world, KeyCode::F3, KeyAction::Tap { hold: 2 }),
            210 => send(world, KeyCode::F1, KeyAction::Tap { hold: 2 }),
            360 => send(world, KeyCode::F4, KeyAction::Tap { hold: 2 }),
            _ => {}
        }
        return;
    }
    if std::env::var("BEVY_GAME_SMOKE").as_deref() == Ok("inspector") {
        // Open the inspector overlay (F12) and leave the app running for external capture.
        if frame == 30 {
            send(world, KeyCode::F12, KeyAction::Tap { hold: 2 });
        }
        if frame == 120 {
            // Select the "Beacon" row of the inspector's entity tree.
            let mut rows = world.query::<(Entity, &Text)>();
            let row = rows
                .iter(world)
                .find(|(_, t)| t.0 == "Beacon")
                .map(|(e, _)| e);
            match row {
                Some(entity) => {
                    synthetic_input::click(
                        world,
                        synthetic_input::ClickTarget::Node(entity),
                        MouseButton::Left,
                        2,
                    )
                    .expect("synthetic click");
                    info!("SMOKE: clicked inspector row Beacon");
                }
                None => error!("SMOKE FAIL: inspector row Beacon not found"),
            }
        }
        if frame == 200 {
            // Expand the registered `Player` component in the details panel.
            let mut rows = world.query::<(Entity, &Text)>();
            let row = rows
                .iter(world)
                .find(|(_, t)| t.0 == "Player")
                .map(|(e, _)| e);
            if let Some(entity) = row {
                synthetic_input::click(
                    world,
                    synthetic_input::ClickTarget::Node(entity),
                    MouseButton::Left,
                    2,
                )
                .expect("synthetic click");
                info!("SMOKE: expanded Player in the details panel");
            }
        }
        if frame == 260 {
            // Edit the reflected `speed` value through the inspector UI (field at a known point).
            let mut windows = world.query_filtered::<Entity, With<bevy::window::PrimaryWindow>>();
            if let Some(window) = windows.iter(world).next() {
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
                info!("SMOKE: typed 9 into the speed field");
            }
        }
        if frame == 330 {
            let mut query = world.query::<&Player>();
            if let Some(player) = query.iter(world).next() {
                info!("SMOKE INSPECTOR EDIT RESULT: Player.speed={}", player.speed);
            }
        }
        return;
    }
    match frame {
        30 => send(world, KeyCode::KeyW, KeyAction::Press),
        90 => send(world, KeyCode::KeyW, KeyAction::Release),
        100 => send(world, KeyCode::Space, KeyAction::Tap { hold: 3 }),
        160 => {
            let mut query = world.query::<(&Player, &Transform)>();
            let Some((player, transform)) = query.iter(world).next() else {
                error!("SMOKE FAIL: no player");
                world.write_message(AppExit::error());
                return;
            };
            info!(
                "SMOKE RESULT: beacon z={:.2} speed={}",
                transform.translation.z, player.speed
            );
            world.write_message(AppExit::Success);
        }
        _ => {}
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
