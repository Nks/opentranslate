use tokio::task::spawn_blocking;

use crate::error::{CoreError, ErrorParts};

pub(crate) async fn run_on_blocking<T, F>(task: F) -> Result<T, CoreError>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    spawn_blocking(task).await.map_err(|join| {
        let text = join.to_string();
        CoreError::Unknown(ErrorParts::with_detail("Error", &text, "", &text))
    })
}
