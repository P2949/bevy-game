//! Player input and movement.

use bevy::prelude::*;

/// The controllable beacon. Registered for reflection so the inspector can edit `speed`.
#[derive(Component, Reflect, Default, Debug, Clone, PartialEq)]
#[reflect(Component, Default)]
pub struct Player {
    /// Metres per second.
    pub speed: f32,
}

/// Half-extent of the playable square, in metres.
pub const ARENA_HALF_EXTENT: f32 = 9.0;

/// Raw movement intent, decoupled from the keyboard so it is trivially testable.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq)]
pub struct MoveIntent(pub Vec2);

/// Map pressed directions to a normalised planar intent (x = right, y = forward/away).
pub fn intent_from_keys(forward: bool, back: bool, left: bool, right: bool) -> Vec2 {
    let x = f32::from(right) - f32::from(left);
    let y = f32::from(forward) - f32::from(back);
    Vec2::new(x, y).normalize_or_zero()
}

/// Next position after `dt` seconds, clamped to the arena. Forward is -Z (Bevy convention).
pub fn step_position(position: Vec3, intent: Vec2, speed: f32, dt: f32) -> Vec3 {
    let delta = Vec3::new(intent.x, 0.0, -intent.y) * speed * dt;
    let mut next = position + delta;
    next.x = next.x.clamp(-ARENA_HALF_EXTENT, ARENA_HALF_EXTENT);
    next.z = next.z.clamp(-ARENA_HALF_EXTENT, ARENA_HALF_EXTENT);
    next
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Player>()
            .init_resource::<MoveIntent>()
            .add_systems(Update, (read_keyboard, apply_movement).chain());
    }
}

fn read_keyboard(keys: Res<ButtonInput<KeyCode>>, mut intent: ResMut<MoveIntent>) {
    intent.0 = intent_from_keys(
        keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp),
        keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown),
        keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft),
        keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight),
    );
}

fn apply_movement(
    time: Res<Time>,
    intent: Res<MoveIntent>,
    mut players: Query<(&Player, &mut Transform)>,
) {
    for (player, mut transform) in &mut players {
        transform.translation = step_position(
            transform.translation,
            intent.0,
            player.speed,
            time.delta_secs(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagonal_intent_is_normalised() {
        let v = intent_from_keys(true, false, false, true);
        assert!((v.length() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn opposing_keys_cancel() {
        assert_eq!(intent_from_keys(true, true, true, true), Vec2::ZERO);
    }

    #[test]
    fn forward_is_negative_z() {
        let p = step_position(Vec3::ZERO, Vec2::new(0.0, 1.0), 2.0, 1.0);
        assert_eq!(p, Vec3::new(0.0, 0.0, -2.0));
    }

    #[test]
    fn movement_is_clamped_to_the_arena() {
        let p = step_position(Vec3::new(8.9, 0.0, 0.0), Vec2::X, 100.0, 1.0);
        assert_eq!(p.x, ARENA_HALF_EXTENT);
    }
}
