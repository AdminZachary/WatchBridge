use idevice::IdeviceError;
use isideload::SideloadError;
use rootcause::Report;
use serde::Serialize;
use serde::ser::{SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error, Clone, strum::AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum AppError {
    #[error("{0}")]
    ManualInstall(crate::manual_install::Detail),
    #[error("{0}")]
    ManualSigning(crate::manual_signing::Detail),
    #[error("{0}")]
    MaxApps(String),
    #[error("{0}")]
    NotEnoughAppIds(String),
    #[error("{0}")]
    DeviceComs(String),
    #[error("{0}")]
    Underage(String),
    #[error("{0}")]
    AccountLocked(String),
    #[error("{0}")]
    Developer(String),
    #[error("{0}")]
    Auth(String),
    #[error("{0}")]
    Download(String),
    #[error("{0}: {1}")]
    HouseArrest(String, String),
    #[error("{0}")]
    RemotePairing(String),
    #[error("{0}: {1}")]
    LockdownPairing(String, String),
    #[error("{0} canceled")]
    Canceled(String),
    #[error("Failed to emit status to frontend: {0}")]
    OperationUpdate(String),
    #[error("{0}: {1}")]
    DeviceComsWithMessage(String, String),
    #[error("{0}: {1}")]
    Usbmuxd(String, String),
    #[error("Not logged in")]
    NotLoggedIn,
    #[error("No device selected")]
    NoDeviceSelected,
    #[error("{0}")]
    Anisette(String),
    #[error("{0}")]
    Keyring(String),
    #[error("Keyring error: {0} - {1}")]
    KeyringWithMessage(String, String),
    #[error("{0}: {1}")]
    Storage(String, String),
    #[error("{0}")]
    Misc(String),
    #[error("{0}: {1}")]
    Filesystem(String, String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("type", self.as_ref())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

// from rootcause report
impl From<Report> for AppError {
    fn from(report: Report) -> Self {
        let report_str = report.to_string();

        for cause in report.iter_reports() {
            if cause.downcast_current_context::<keyring::Error>().is_some() {
                return AppError::Keyring(report_str);
            }
            if let Some(err) = cause.downcast_current_context::<SideloadError>() {
                match err {
                    &SideloadError::AuthWithMessage(code, _) => match code {
                        -20209 => return AppError::AccountLocked(report_str),
                        // Apple refuses the developer token: usually the developer
                        // agreement has not been accepted, or the account is being
                        // throttled after repeated attempts.
                        -22411 => return AppError::Auth("err.apple_token_unavailable".into()),
                        _ => {
                            return AppError::Auth(report_str);
                        }
                    },
                    &SideloadError::DeveloperError(code, _) => match code {
                        1102 => return AppError::Underage(report_str),
                        7252 => return AppError::Developer("err.cert_not_on_team".into()),
                        7460 => {
                            let message = if report_str.contains("pending certificate request") {
                                "err.cert_pending_request"
                            } else {
                                "err.cert_limit_or_pending"
                            };
                            return AppError::Developer(message.into());
                        }
                        _ => {
                            return AppError::Developer(report_str);
                        }
                    },
                    SideloadError::IdeviceError(idev_err) => match idev_err {
                        IdeviceError::Socket(_) => {
                            return AppError::DeviceComs(report_str);
                        }
                        IdeviceError::ApplicationVerificationFailed(e) => {
                            if e.contains("maximum number of installed apps") {
                                return AppError::MaxApps(report_str);
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            let cause_str = cause.to_string();
            if cause_str.contains("Not enough available app IDs") {
                return AppError::NotEnoughAppIds(report_str);
            }
            if cause_str.contains("Failed to get anisette data for login")
                || cause_str.contains("Failed to get anisette client info")
                || cause_str.contains("Failed to get anisette headers")
            {
                return AppError::Anisette(report_str);
            }
        }

        AppError::Misc(report_str)
    }
}

// Authentication reports may contain server responses, URLs and source paths.
// Only typed codes and fixed descriptions may cross the webview boundary.
pub(crate) fn sign_in_error(report: Report) -> AppError {
    let mut anisette = false;
    let mut status = None;
    let mut timeout = false;
    for cause in report.iter_reports() {
        if let Some(SideloadError::AuthWithMessage(code, _)) =
            cause.downcast_current_context::<SideloadError>()
        {
            return match *code {
                -20209 => AppError::AccountLocked("Apple Account locked (-20209)".into()),
                -22411 => AppError::Auth("err.apple_token_unavailable".into()),
                _ => AppError::Auth(format!("Apple authentication failed (error {code})")),
            };
        }
        if cause.downcast_current_context::<keyring::Error>().is_some() {
            return AppError::Keyring("Unable to access secure storage".into());
        }
        anisette |= matches!(
            cause.downcast_current_context::<&'static str>().copied(),
            Some(
                "Failed to get anisette data for login"
                    | "Failed to get anisette client info"
                    | "Failed to get anisette headers"
                    | "Anisette resync failed"
            )
        );
        if let Some(http) = cause.downcast_current_context::<reqwest::Error>() {
            status = http.status().map(|s| s.as_u16()).or(status);
            timeout |= http.is_timeout();
        }
    }
    let detail = match status {
        Some(code) => format!(" (HTTP {code})"),
        None if timeout => " (timeout)".to_owned(),
        None => String::new(),
    };
    if anisette {
        AppError::Anisette(format!("Anisette request failed{detail}"))
    } else {
        AppError::Auth(format!("Apple sign-in failed{detail}"))
    }
}

#[cfg(test)]
mod privacy_tests {
    use super::*;

    #[test]
    fn sign_in_errors_preserve_codes_without_server_data() {
        for (code, kind) in [
            (-29004, "auth"),
            (-20209, "account_locked"),
            (-22411, "auth"),
        ] {
            let report: Report = rootcause::report!(SideloadError::AuthWithMessage(
                code,
                "private-response".into()
            ))
            .context("private-context")
            .into();
            let error = sign_in_error(report);
            let json = serde_json::to_value(error).unwrap();
            assert_eq!(json["type"], kind);
            assert!(!json.to_string().contains("private"));
            if code == -29004 {
                assert!(json.to_string().contains("-29004"));
            }
        }
    }

    #[test]
    fn sign_in_errors_never_forward_raw_reports() {
        let report: Report = rootcause::report!("private-response")
            .context("Failed to get anisette data for login")
            .into();
        let error = sign_in_error(report);
        assert!(matches!(error, AppError::Anisette(_)));
        assert!(!error.to_string().contains("private"));
        assert!(
            !sign_in_error(rootcause::report!("private-context").into())
                .to_string()
                .contains("private")
        );
    }
}
