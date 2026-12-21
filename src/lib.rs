//! Game library: testable logic and plugins. The binary only wires them together.
//!
//! Plugins are organised by responsibility:
//! * [`scene`]  – camera, light, ground and the glTF beacon model,
//! * [`player`] – input and movement of the controllable beacon,
//! * [`feedback`] – audio cue and the minimal HUD,
//! * `dev` (feature `dev` only) – inspector hooks, gizmos, FPS overlay, UI debug.

pub mod assets;
pub mod feedback;
pub mod player;
pub mod scene;

#[cfg(feature = "dev")]
pub mod dev;

use bevy::prelude::*;

/// Everything that makes up the game, without the engine's `DefaultPlugins`.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            scene::ScenePlugin,
            player::PlayerPlugin,
            feedback::FeedbackPlugin,
        ));
        #[cfg(feature = "dev")]
        app.add_plugins(dev::DevToolsPlugin);
    }
}
