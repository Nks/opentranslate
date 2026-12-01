use std::future::Future;

use opentranslate_core::types::js_json::to_js_json;
use serde_json::Value;
use tokio::task_local;

use crate::lines::call_key;

#[derive(Clone)]
pub(crate) struct CallRef {
    pub(crate) key: u64,
    pub(crate) id: Value,
    pub(crate) id_text: String,
}

task_local! {
    static CURRENT_CALL: Option<CallRef>;
}

pub(crate) fn call_ref_of(id: Option<&Value>) -> Option<CallRef> {
    let id = id.filter(|value| value.is_number())?;
    let number = id.as_f64()?;
    Some(CallRef {
        key: call_key(number),
        id: id.clone(),
        id_text: to_js_json(id),
    })
}

pub(crate) async fn with_call<F>(call: Option<CallRef>, future: F) -> F::Output
where
    F: Future,
{
    CURRENT_CALL.scope(call, future).await
}

pub(crate) fn current_call() -> Option<CallRef> {
    CURRENT_CALL
        .try_with(std::clone::Clone::clone)
        .unwrap_or(None)
}

pub(crate) fn current_call_key() -> Option<u64> {
    current_call().map(|call| call.key)
}
