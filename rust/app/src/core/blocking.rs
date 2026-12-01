//! The escape hatch off async workers: operations that can wait on the OS
//! or on a foreign process run on tokio's blocking pool instead of an async
//! worker — the document file screening, reading and output writing, capped
//! by `shared/documents/limits.ts` at 50 MiB on the upload side and 100 MiB
//! on the download and output side, and foreign clipboard reads. Drop
//! safety is the caller's: every state write stays after the last await.

use tokio::task::spawn_blocking;

use crate::error::{CoreError, ErrorParts};

/// Runs one blocking operation on the pool and joins it; an inner error
/// passes through unchanged inside the returned value.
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
