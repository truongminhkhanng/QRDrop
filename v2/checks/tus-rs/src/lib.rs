//! Receiver-side admission for a single QRDrop upload session.

use std::{sync::Arc, time::Duration};

use axum::{
    Router,
    extract::{Request, State},
    http::{StatusCode, header::AUTHORIZATION},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use qrdrop_core::{Approval, ApprovalError, Manifest};
use subtle::ConstantTimeEq;
use tokio::sync::{RwLock, Semaphore};

const GRANT_BYTES: usize = 32;

pub struct Receiver {
    state: RwLock<Session>,
    requests: Semaphore,
}

#[derive(Default)]
struct Session {
    approval: Approval,
    grant: Option<([u8; GRANT_BYTES], u64)>,
}

#[derive(Debug)]
pub enum GrantError {
    Randomness(getrandom::Error),
    Approval(ApprovalError),
}

impl Receiver {
    pub fn new(concurrency: std::num::NonZeroUsize) -> Self {
        Self {
            state: RwLock::default(),
            requests: Semaphore::new(concurrency.get().min(16)),
        }
    }

    /// Wrap the session-owned Tus router. Construct a separate storage
    /// namespace for each session before attaching this router.
    pub fn protect(self: &Arc<Self>, uploads: Router) -> Router {
        uploads.layer(middleware::from_fn_with_state(self.clone(), admit))
    }

    /// Called by the QR join endpoint after consuming its join credential.
    pub async fn submit(
        &self,
        request: u64,
        now: Duration,
        manifest: Manifest,
    ) -> Result<(), ApprovalError> {
        self.state
            .write()
            .await
            .approval
            .submit(request, now, manifest)
    }

    /// Called from the desktop confirmation path. The join endpoint may
    /// deliver the result only to the authenticated submitter.
    pub async fn approve(&self, request: u64, now: Duration) -> Result<String, GrantError> {
        let mut secret = [0; GRANT_BYTES];
        getrandom::fill(&mut secret).map_err(GrantError::Randomness)?;

        let mut state = self.state.write().await;
        state
            .approval
            .approve(request, now)
            .map_err(GrantError::Approval)?;
        state.grant = Some((secret, request));
        Ok(URL_SAFE_NO_PAD.encode(secret))
    }

    /// Stop new operations and wait for already admitted operations to return.
    pub async fn revoke(&self) {
        let mut state = self.state.write().await;
        state.approval.revoke();
        state.grant = None;
    }
}

async fn admit(
    State(receiver): State<Arc<Receiver>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(header) = request.headers().get(AUTHORIZATION) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut presented = [0; GRANT_BYTES];
    if header
        .as_bytes()
        .strip_prefix(b"Bearer ")
        .and_then(|value| URL_SAFE_NO_PAD.decode_slice(value, &mut presented).ok())
        != Some(GRANT_BYTES)
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    let Ok(_permit) = receiver.requests.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let session = receiver.state.read().await;
    let Some((secret, request_id)) = &session.grant else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !bool::from(secret.ct_eq(&presented)) || session.approval.approved(*request_id).is_none() {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    let result = next.run(request).await;
    drop(session);
    result
}
