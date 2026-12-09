//! The name of what Notch keeps on the computer: its settings folder, its
//! log (spec LOG) and its kept sign-ins (spec SKL, "Debug builds kept apart"). A debug build keeps
//! its own, so that testing it leaves an installed Notch unchanged (SKL AC43,
//! AC44).

/// `Notch` in release builds, `NotchDev` in debug builds.
pub const ROOT: &str = if cfg!(debug_assertions) { "NotchDev" } else { "Notch" };
