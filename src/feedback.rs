//! Audio cue and minimal HUD.

use crate::{assets, player::Player};
use bevy::prelude::*;

pub struct FeedbackPlugin;

/// Marks the audio entity spawned by pressing Space.
#[derive(Component)]
pub struct BlipCue;

impl Plugin for FeedbackPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, (play_blip, update_hud));
    }
}

#[derive(Component)]
struct HudText;

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        Name::new("Hud"),
        HudText,
        Text::new(""),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            left: px(12),
            ..default()
        },
    ));
}

/// Pure text formatting, unit-tested without an app.
pub fn hud_text(position: Vec3) -> String {
    format!(
        "WASD/arrows: move   Space: blip\nbeacon x={:+.1} z={:+.1}",
        position.x, position.z
    )
}

fn update_hud(players: Query<&Transform, With<Player>>, mut hud: Query<&mut Text, With<HudText>>) {
    let (Ok(transform), Ok(mut text)) = (players.single(), hud.single_mut()) else {
        return;
    };
    **text = hud_text(transform.translation);
}

fn play_blip(
    keys: Res<ButtonInput<KeyCode>>,
    asset_server: Res<AssetServer>,
    mut commands: Commands,
) {
    if keys.just_pressed(KeyCode::Space) {
        commands.spawn((
            BlipCue,
            AudioPlayer::new(asset_server.load(assets::BLIP_SOUND)),
            PlaybackSettings::DESPAWN,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_reports_position() {
        let text = hud_text(Vec3::new(1.25, 0.0, -2.5));
        assert!(text.contains("x=+1.2") || text.contains("x=+1.3"));
        assert!(text.contains("z=-2.5"));
    }
}
