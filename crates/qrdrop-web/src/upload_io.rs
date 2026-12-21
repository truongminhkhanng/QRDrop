use std::ops::Deref;

use futures_util::future::{Either, select};
use gloo_net::http::{RequestBuilder, Response};
use gloo_timers::{callback::Timeout, future::TimeoutFuture};
use js_sys::Uint8Array;
use wasm_bindgen_futures::JsFuture;
use web_sys::{AbortController, Blob};

use super::{Result, SendError, network, network_error};

// The receiver allows 20 seconds per ordinary request. Allow extra time for
// its response to reach the browser. Final verification has a separate policy.
const IO_TIMEOUT_MS: u32 = 30_000;

struct PendingRequest(AbortController);

impl Drop for PendingRequest {
    fn drop(&mut self) {
        // A sibling chunk can fail first and drop this future mid-request.
        self.0.abort();
    }
}

pub(super) struct TimedResponse {
    response: Response,
    _deadline: Timeout,
    _pending: PendingRequest,
}

impl Deref for TimedResponse {
    type Target = Response;

    fn deref(&self) -> &Response {
        &self.response
    }
}

pub(super) async fn request(
    builder: RequestBuilder,
    body: Option<Uint8Array>,
) -> Result<TimedResponse> {
    let controller = AbortController::new().map_err(|_| network_error())?;
    let pending = PendingRequest(controller.clone());
    let deadline = Timeout::new(IO_TIMEOUT_MS, move || controller.abort());
    let builder = builder.abort_signal(Some(&pending.0.signal()));
    let request = match body {
        Some(bytes) => builder.body(bytes),
        None => builder.build(),
    }
    .map_err(network)?;
    let response = request.send().await.map_err(network)?;
    // Keep the deadline alive through response body reads (e.g. the join JSON).
    Ok(TimedResponse {
        response,
        _deadline: deadline,
        _pending: pending,
    })
}

pub(super) async fn read(blob: &Blob) -> Result<Uint8Array> {
    let reading = JsFuture::from(blob.array_buffer());
    match select(reading, TimeoutFuture::new(IO_TIMEOUT_MS)).await {
        Either::Left((Ok(buffer), _)) => Ok(Uint8Array::new(&buffer)),
        _ => Err(SendError::Retry(
            "Chưa đọc được tệp đã chọn. Kiểm tra tệp rồi chọn Gửi tiếp.".into(),
        )),
    }
}
