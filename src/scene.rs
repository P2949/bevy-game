//! Camera, light, ground and the glTF beacon.

use crate::{assets, player::Player};
use bevy::prelude::*;

/// Default player speed in metres per second.
pub const PLAYER_SPEED: f32 = 4.0;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_world);
    }
}

fn spawn_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Name::new("Camera"),
        Camera3d::default(),
        Transform::from_xyz(0.0, 9.0, 12.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));

    commands.spawn((
        Name::new("Sun"),
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 12.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // The ground texture is a normal asset so editing the file hot-reloads it (dev builds).
    commands.spawn((
        Name::new("Ground"),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(20.0, 20.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(asset_server.load(assets::GROUND_TEXTURE)),
            perceptual_roughness: 0.9,
            ..default()
        })),
    ));

    // A few plain props to give the world scale.
    for (i, x) in [-5.0_f32, 5.0].into_iter().enumerate() {
        commands.spawn((
            Name::new(format!("Cube {i}")),
            Mesh3d(meshes.add(Cuboid::new(1.5, 1.5, 1.5))),
            MeshMaterial3d(materials.add(Color::srgb(0.8, 0.5, 0.2))),
            Transform::from_xyz(x, 0.75, -3.0),
        ));
    }

    commands.spawn((
        Name::new("Beacon"),
        Player {
            speed: PLAYER_SPEED,
        },
        WorldAssetRoot(
            asset_server.load(GltfAssetLabel::Scene(0).from_asset(assets::BEACON_MODEL)),
        ),
        Transform::default(),
    ));
}
