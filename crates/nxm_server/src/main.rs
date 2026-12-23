//! Thin binary entry point: delegates to the library crate.

fn main() -> std::process::ExitCode {
    nxm_server::run()
}
