use std::collections::HashMap;

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(HashMap::from([(
            "design-system".into(),
            design_system::SLINT.into(),
        )]))
        // The test bench finds the elements of the island and of the panel
        // with it.
        .with_debug_info(true);
    slint_build::compile_with_config("ui/island.slint", config).expect("the island compiles");
}
