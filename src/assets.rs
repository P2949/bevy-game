//! Asset paths, relative to the `assets/` directory (never machine-absolute).

pub const BEACON_MODEL: &str = "models/beacon.glb";
pub const BLIP_SOUND: &str = "audio/blip.ogg";
pub const GROUND_TEXTURE: &str = "textures/ground.png";

/// Every runtime asset the game loads, for the existence/integrity tests.
pub const ALL: [&str; 3] = [BEACON_MODEL, BLIP_SOUND, GROUND_TEXTURE];
