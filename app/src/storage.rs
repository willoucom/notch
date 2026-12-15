//! The name of what Notch keeps on the computer: its settings folder, its
//! log (spec LOG) and its kept sign-ins (spec SKL, "Debug builds kept apart"). A debug build keeps
//! its own, so that testing it leaves an installed Notch unchanged (SKL AC43,
//! AC44).

/// `Notch` in release builds, `NotchDev` in debug builds, `NotchMeasure` in
/// the measurement build (spec SKL AC56, design "Measurement with a fixed data set").
pub const ROOT: &str = if cfg!(feature = "fixed-data") {
    "NotchMeasure"
} else if cfg!(debug_assertions) {
    "NotchDev"
} else {
    "Notch"
};

#[cfg(test)]
mod tests {
    #[cfg(feature = "fixed-data")]
    #[test]
    fn the_measurement_build_keeps_its_own_folder() {
        // SKL AC56: its settings, log and kept sign-ins are apart from the delivered build's.
        assert_eq!(super::ROOT, "NotchMeasure");
    }
}
