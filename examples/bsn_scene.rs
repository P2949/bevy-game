//! Isolated BSN example (experimental scene syntax at the pinned Bevy revision).
//! Independent of the game's progression; run with:
//!   cargo run --locked --example bsn_scene
//! Shows a lit 3D scene declared with `bsn_list!` plus a small UI card declared with `bsn!`.

use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, (world.spawn(), card.spawn()))
        .run();
}

fn world() -> impl SceneList {
    bsn_list! {
        Name("Camera")
        Camera3d
        Transform::from_xyz(0.0, 3.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y)
        --
        Name("Sun")
        DirectionalLight {
            shadow_maps_enabled: true,
        }
        Transform::from_xyz(4.0, 8.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y)
        --
        Name("Ground")
        Mesh3d(asset_value(Circle::new(5.0)))
        MeshMaterial3d::<StandardMaterial>(asset_value(Color::srgb(0.25, 0.3, 0.25)))
        Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        --
        Name("Bsn cube")
        Mesh3d(asset_value(Cuboid::new(1.0, 1.0, 1.0)))
        MeshMaterial3d::<StandardMaterial>(asset_value(Color::srgb(0.2, 0.5, 0.9)))
        Transform::from_xyz(0.0, 0.5, 0.0)
    }
}

fn card() -> impl Scene {
    bsn! {
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            padding: px(8),
        }
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5))
        Children [
            Text("Declared with BSN")
        ]
    }
}
