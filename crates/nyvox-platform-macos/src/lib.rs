//! macOS platform adapter boundary.
//!
//! This crate owns macOS-specific readiness, insertion, permission, and input
//! integration. Feature implementation still lands task-by-task.

use nyvox_core::insertion::{InsertionRequest, InsertionResult, TextInsertionAdapter};
use nyvox_core::session::{ReadinessReport, SessionReadinessProbe};

#[derive(Clone, Copy, Debug, Default)]
pub struct MacosReadinessProbe;

impl SessionReadinessProbe for MacosReadinessProbe {
    fn check_readiness(&self) -> ReadinessReport {
        platform::check_readiness()
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use cpal::traits::{DeviceTrait, HostTrait};
    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    unsafe extern "C" {
        fn CGPreflightPostEventAccess() -> bool;
        fn CGPreflightListenEventAccess() -> bool;
    }

    pub(super) fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: check_microphone_permission(),
            accessibility_permission: check_accessibility_permission(),
            input_monitoring_permission: check_input_monitoring_permission(),
            input_device: check_input_device(),
        }
    }

    fn check_microphone_permission() -> Result<(), StableErrorCode> {
        let status = unsafe {
            AVCaptureDevice::authorizationStatusForMediaType(
                AVMediaTypeAudio.expect("AVMediaTypeAudio must be available on macOS"),
            )
        };

        if status == AVAuthorizationStatus::Authorized {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionMicrophoneMissing)
        }
    }

    fn check_accessibility_permission() -> Result<(), StableErrorCode> {
        if unsafe { CGPreflightPostEventAccess() } {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionAccessibilityMissing)
        }
    }

    fn check_input_monitoring_permission() -> Result<(), StableErrorCode> {
        if unsafe { CGPreflightListenEventAccess() } {
            Ok(())
        } else {
            Err(StableErrorCode::PermissionInputMonitoringMissing)
        }
    }

    fn check_input_device() -> Result<(), StableErrorCode> {
        let host = cpal::default_host();
        let device = host
            .default_input_device()
            .ok_or(StableErrorCode::DeviceUnavailable)?;

        device
            .default_input_config()
            .map(|_| ())
            .map_err(|_| StableErrorCode::DeviceUnavailable)
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use nyvox_core::session::ReadinessReport;
    use nyvox_core::types::StableErrorCode;

    pub(super) fn check_readiness() -> ReadinessReport {
        ReadinessReport {
            microphone_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            accessibility_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_monitoring_permission: Err(StableErrorCode::PlatformNotSupportedYet),
            input_device: Err(StableErrorCode::PlatformNotSupportedYet),
        }
    }
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(target_os = "macos")]
impl TextInsertionAdapter for MacosInsertionAdapter {
    fn insert_text(&self, _request: InsertionRequest) -> InsertionResult {
        unimplemented!("macOS text insertion is task 6.3")
    }
}

#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Debug, Default)]
pub struct MacosInsertionAdapter;

#[cfg(not(target_os = "macos"))]
impl TextInsertionAdapter for MacosInsertionAdapter {
    fn insert_text(&self, request: InsertionRequest) -> InsertionResult {
        InsertionResult {
            status: nyvox_core::insertion::InsertionStatus::Failed(
                StableErrorCode::PlatformNotSupportedYet,
            ),
            preserved_text: request.text,
            elapsed: std::time::Duration::ZERO,
        }
    }
}
