use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionTier {
    FullAccess,
    ControlOnly,
    ViewAndFileOnly,
    ViewOnly,
}

impl Default for PermissionTier {
    fn default() -> Self {
        Self::FullAccess
    }
}

impl PermissionTier {
    pub fn as_db_str(self) -> &'static str {
        match self {
            Self::FullAccess => "full_access",
            Self::ControlOnly => "control_only",
            Self::ViewAndFileOnly => "view_and_file_only",
            Self::ViewOnly => "view_only",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "control_only" => Self::ControlOnly,
            "view_and_file_only" => Self::ViewAndFileOnly,
            "view_only" => Self::ViewOnly,
            _ => Self::FullAccess,
        }
    }

    pub fn allows_view(self) -> bool {
        true
    }

    pub fn allows_input(self) -> bool {
        matches!(self, Self::FullAccess | Self::ControlOnly)
    }

    pub fn allows_file_transfer(self) -> bool {
        matches!(self, Self::FullAccess | Self::ViewAndFileOnly)
    }

    pub fn allows_clipboard(self) -> bool {
        matches!(self, Self::FullAccess | Self::ControlOnly)
    }
}

#[derive(Debug, Error)]
#[error("action '{action}' denied by active permission tier {tier:?}")]
pub struct PermissionDeniedError {
    pub action: &'static str,
    pub tier: PermissionTier,
}

pub struct PermissionGuard;

impl PermissionGuard {
    pub fn check_view(tier: PermissionTier) -> Result<(), PermissionDeniedError> {
        if tier.allows_view() {
            Ok(())
        } else {
            Err(PermissionDeniedError {
                action: "screen_view",
                tier,
            })
        }
    }

    pub fn check_input(tier: PermissionTier) -> Result<(), PermissionDeniedError> {
        if tier.allows_input() {
            Ok(())
        } else {
            Err(PermissionDeniedError {
                action: "remote_input",
                tier,
            })
        }
    }

    pub fn check_file_transfer(tier: PermissionTier) -> Result<(), PermissionDeniedError> {
        if tier.allows_file_transfer() {
            Ok(())
        } else {
            Err(PermissionDeniedError {
                action: "file_transfer",
                tier,
            })
        }
    }

    pub fn check_clipboard(tier: PermissionTier) -> Result<(), PermissionDeniedError> {
        if tier.allows_clipboard() {
            Ok(())
        } else {
            Err(PermissionDeniedError {
                action: "clipboard",
                tier,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_matrix_matches_specification() {
        assert!(PermissionTier::FullAccess.allows_view());
        assert!(PermissionTier::FullAccess.allows_input());
        assert!(PermissionTier::FullAccess.allows_file_transfer());
        assert!(PermissionTier::FullAccess.allows_clipboard());

        assert!(PermissionTier::ControlOnly.allows_view());
        assert!(PermissionTier::ControlOnly.allows_input());
        assert!(!PermissionTier::ControlOnly.allows_file_transfer());
        assert!(PermissionTier::ControlOnly.allows_clipboard());

        assert!(PermissionTier::ViewAndFileOnly.allows_view());
        assert!(!PermissionTier::ViewAndFileOnly.allows_input());
        assert!(PermissionTier::ViewAndFileOnly.allows_file_transfer());
        assert!(!PermissionTier::ViewAndFileOnly.allows_clipboard());

        assert!(PermissionTier::ViewOnly.allows_view());
        assert!(!PermissionTier::ViewOnly.allows_input());
        assert!(!PermissionTier::ViewOnly.allows_file_transfer());
        assert!(!PermissionTier::ViewOnly.allows_clipboard());

        assert!(PermissionGuard::check_input(PermissionTier::ViewOnly).is_err());
        assert!(PermissionGuard::check_file_transfer(PermissionTier::ControlOnly).is_err());
        assert!(PermissionGuard::check_file_transfer(PermissionTier::ViewAndFileOnly).is_ok());
    }
}
