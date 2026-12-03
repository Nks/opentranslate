use tokio::task::spawn_blocking;

use crate::error::{CoreError, ErrorCategory};

pub(crate) async fn run_on_blocking<T, F>(task: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    spawn_blocking(task)
        .await
        .map_err(|join| CoreError::new(ErrorCategory::InternalAppError, join.to_string()))
}
