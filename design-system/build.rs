fn main() {
    // The tests find the elements of the showcase with the debug info.
    let config = slint_build::CompilerConfiguration::new().with_debug_info(true);
    slint_build::compile_with_config("ui/showcase.slint", config).expect("the showcase compiles");
}
