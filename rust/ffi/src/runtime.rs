use std::future::Future;
use std::sync::OnceLock;

use opentranslate_core::error::{CoreError, ErrorParts};
use tokio::runtime::{Builder, Runtime};

static CORE_RUNTIME: OnceLock<Result<Runtime, String>> = OnceLock::new();

fn runtime_build_error(text: &str) -> CoreError {
    let app_text = "Core runtime is unavailable: ".to_owned();
    let message = format!("{app_text}{text}");
    CoreError::Unknown(ErrorParts::with_detail("Error", &message, &app_text, text))
}

pub(crate) fn core_runtime() -> Result<&'static Runtime, CoreError> {
    let built = CORE_RUNTIME.get_or_init(|| {
        Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())
    });
    built.as_ref().map_err(|text| runtime_build_error(text))
}

pub(crate) async fn run_blocking<T>(
    task: impl FnOnce() -> Result<T, CoreError> + Send + 'static,
) -> Result<T, CoreError>
where
    T: Send + 'static,
{
    core_runtime()?
        .spawn_blocking(task)
        .await
        .map_err(|error| task_join_error(&error))?
}

pub(crate) async fn spawn_core<T>(
    future: impl Future<Output = Result<T, CoreError>> + Send + 'static,
) -> Result<T, CoreError>
where
    T: Send + 'static,
{
    core_runtime()?
        .spawn(future)
        .await
        .map_err(|error| task_join_error(&error))?
}

pub(crate) fn spawn_detached(
    future: impl Future<Output = ()> + Send + 'static,
) -> Result<(), CoreError> {
    let handle = core_runtime()?.spawn(future);
    drop(handle);
    Ok(())
}

fn task_join_error(error: &tokio::task::JoinError) -> CoreError {
    let text = error.to_string();
    CoreError::Unknown(ErrorParts::with_detail("Error", &text, "", &text))
}

#[cfg(test)]
mod tests {
    use super::core_runtime;

    #[test]
    fn the_runtime_is_built_once_and_shared() {
        let first = core_runtime().expect("runtime builds");
        let second = core_runtime().expect("runtime builds");
        assert!(std::ptr::eq(first, second));
    }
}
