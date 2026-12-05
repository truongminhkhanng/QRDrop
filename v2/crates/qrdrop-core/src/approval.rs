//! Desktop approval state. The transport authenticates callers before invoking it.

use std::time::Duration;

use crate::Manifest;

pub const APPROVAL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalError {
    AlreadyRequested,
    StaleRequest,
    Expired,
    Revoked,
}

#[derive(Debug, Default)]
pub struct Approval {
    state: State,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Waiting,
    Pending {
        request: u64,
        submitted_at: Duration,
        manifest: Manifest,
    },
    Approved {
        request: u64,
        manifest: Manifest,
    },
    Revoked,
}

impl Approval {
    /// Submit a manifest after validating and consuming the current QR token.
    /// Times must come from the same receiver-owned monotonic clock.
    pub fn submit(
        &mut self,
        request: u64,
        now: Duration,
        manifest: Manifest,
    ) -> Result<(), ApprovalError> {
        match &self.state {
            State::Waiting => {
                self.state = State::Pending {
                    request,
                    submitted_at: now,
                    manifest,
                };
                Ok(())
            }
            State::Revoked => Err(ApprovalError::Revoked),
            _ => Err(ApprovalError::AlreadyRequested),
        }
    }

    pub fn pending(&self) -> Option<(u64, &Manifest)> {
        match &self.state {
            State::Pending {
                request, manifest, ..
            } => Some((*request, manifest)),
            _ => None,
        }
    }

    /// Call only from the desktop confirmation path. Stale UI actions do not
    /// displace the current pending request.
    pub fn approve(&mut self, request: u64, now: Duration) -> Result<(), ApprovalError> {
        match &self.state {
            State::Pending {
                request: current, ..
            } if *current == request => {}
            State::Revoked => return Err(ApprovalError::Revoked),
            _ => return Err(ApprovalError::StaleRequest),
        }

        if self.expire_pending(now) {
            return Err(ApprovalError::Expired);
        }
        if let State::Pending { manifest, .. } = std::mem::take(&mut self.state) {
            self.state = State::Approved { request, manifest };
        }
        Ok(())
    }

    pub fn expire_pending(&mut self, now: Duration) -> bool {
        let State::Pending { submitted_at, .. } = &self.state else {
            return false;
        };
        if now.saturating_sub(*submitted_at) < APPROVAL_TIMEOUT {
            return false;
        }
        self.revoke();
        true
    }

    pub fn approved(&self, request: u64) -> Option<&Manifest> {
        match &self.state {
            State::Approved {
                request: current,
                manifest,
            } if *current == request => Some(manifest),
            _ => None,
        }
    }

    pub fn revoke(&mut self) {
        self.state = State::Revoked;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileOffer, ManifestLimits};

    fn manifest(path: &str) -> Manifest {
        Manifest::validate(
            vec![FileOffer {
                path: path.into(),
                bytes: 1,
                sha256: [0; 32],
            }],
            ManifestLimits {
                files: 1,
                bytes_per_file: 1,
                bytes_per_transfer: 1,
                path_bytes: 32,
            },
        )
        .unwrap()
    }

    #[test]
    fn only_desktop_approval_exposes_the_immutable_manifest() {
        let mut approval = Approval::default();
        approval
            .submit(7, Duration::ZERO, manifest("original.heic"))
            .unwrap();
        assert!(approval.approved(7).is_none());
        assert_eq!(
            approval.submit(7, Duration::from_secs(1), manifest("different.heic")),
            Err(ApprovalError::AlreadyRequested)
        );
        assert_eq!(
            approval.approve(6, Duration::from_secs(1)),
            Err(ApprovalError::StaleRequest)
        );
        approval.approve(7, Duration::from_secs(2)).unwrap();
        assert!(!approval.expire_pending(APPROVAL_TIMEOUT));
        assert_eq!(
            approval.approved(7).unwrap().files()[0].path,
            "original.heic"
        );
        approval.revoke();
        assert!(approval.approved(7).is_none());
    }

    #[test]
    fn late_confirmation_revokes_the_request() {
        let mut approval = Approval::default();
        approval
            .submit(7, Duration::ZERO, manifest("file.dng"))
            .unwrap();
        assert_eq!(
            approval.approve(7, APPROVAL_TIMEOUT),
            Err(ApprovalError::Expired)
        );
        assert!(approval.pending().is_none());
        assert!(approval.approved(7).is_none());
        assert_eq!(
            approval.submit(8, APPROVAL_TIMEOUT, manifest("new.dng")),
            Err(ApprovalError::Revoked)
        );
    }
}
