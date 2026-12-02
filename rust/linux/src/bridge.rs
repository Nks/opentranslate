use std::future::Future;

use glib::MainContext;
use tokio::runtime::Runtime;
use tokio::sync::oneshot;

pub struct AsyncBridge {
    runtime: Runtime,
    main_context: MainContext,
}

impl AsyncBridge {
    pub fn new(main_context: &MainContext) -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            runtime,
            main_context: main_context.clone(),
        })
    }

    #[must_use]
    pub fn runtime_handle(&self) -> tokio::runtime::Handle {
        self.runtime.handle().clone()
    }

    pub fn submit<R, F, C>(&self, work: F, on_main_thread: C)
    where
        R: Send + 'static,
        F: Future<Output = R> + Send + 'static,
        C: FnOnce(R) + 'static,
    {
        let (sender, receiver) = oneshot::channel::<R>();
        self.runtime.spawn(async move {
            let result = work.await;
            let _ = sender.send(result);
        });
        self.main_context.spawn_local(async move {
            if let Ok(result) = receiver.await {
                on_main_thread(result);
            }
        });
    }
}
