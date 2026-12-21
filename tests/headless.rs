//! Headless integration tests: no window, GPU, audio device or network.

use std::{path::Path, time::Duration};

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_game::{
    assets,
    player::{Player, PlayerPlugin},
};

fn headless_app() -> App {
    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .add_plugins(PlayerPlugin)
        .init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            500,
        )));
    app
}

#[test]
fn player_plugin_registers_the_reflected_player_component() {
    let app = headless_app();
    let registry = app.world().resource::<AppTypeRegistry>().read();
    assert!(registry.get(std::any::TypeId::of::<Player>()).is_some());
}

#[test]
fn player_moves_forward_when_intent_is_set() {
    let mut app = headless_app();
    let player = app
        .world_mut()
        .spawn((Player { speed: 2.0 }, Transform::default()))
        .id();
    // Prime the clock (the first update has a zero delta), then press forward.
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    app.update();
    let z = app.world().get::<Transform>(player).unwrap().translation.z;
    assert!(z < -0.1, "expected forward (-Z) movement, got z = {z}");
}

fn assets_dir() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets"))
}

#[test]
fn asset_paths_are_relative_and_exist_as_real_files_not_lfs_pointers() {
    for rel in assets::ALL {
        assert!(!rel.starts_with('/'), "{rel} must be relative");
        let bytes = std::fs::read(assets_dir().join(rel))
            .unwrap_or_else(|e| panic!("asset {rel} missing: {e}"));
        assert!(
            !bytes.starts_with(b"version https://git-lfs"),
            "{rel} is an unhydrated Git LFS pointer"
        );
        let magic_ok = match Path::new(rel).extension().and_then(|e| e.to_str()) {
            Some("glb") => bytes.starts_with(b"glTF"),
            Some("ogg") => bytes.starts_with(b"OggS"),
            Some("png") => bytes.starts_with(b"\x89PNG"),
            _ => false,
        };
        assert!(magic_ok, "{rel} has an unexpected file signature");
    }
}
