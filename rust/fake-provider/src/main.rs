mod app;
#[cfg(test)]
mod app_tests;
mod log;
mod routes;
mod server;

use std::process::ExitCode;

use tokio::runtime::Builder;

fn main() -> ExitCode {
    let stop_with_stdin = std::env::args()
        .skip(1)
        .any(|arg| arg == "--stop-with-stdin");
    let runtime = match Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("fake provider: runtime setup failed: {error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = runtime.block_on(server::run(stop_with_stdin));
    runtime.shutdown_background();
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("fake provider: {error}");
            ExitCode::FAILURE
        }
    }
}
