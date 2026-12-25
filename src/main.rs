use bevy::prelude::*;
use bevy_game::GamePlugin;

fn main() -> AppExit {
    #[cfg(feature = "dev")]
    bevy_game::dev::preflight_smoke_env();
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "bevy-game".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(GamePlugin)
        .run()
}
