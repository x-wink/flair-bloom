//! Interception 的安装前置判定。

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{child, last_maintenance, maintain, scan};

pub const INSTALLER_SHA256: &str =
    "E137863A79DA797F08E7A137280FF2A123809044A888FD75CE9C973198915ABE";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Configuration {
    Clean,
    Complete,
    Residue,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restart {
    Install,
    Cleanup,
}

pub struct State {
    pub configuration: Configuration,
    pub restart: Option<Restart>,
    pub loaded: bool,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Installed,
    Cleaned,
    CleanupPendingReboot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Install,
    Uninstall,
}

#[cfg(any(test, windows))]
#[derive(Clone, Copy, Default)]
struct DriverSide {
    file: bool,
    service: bool,
    filter: bool,
    service_ready: bool,
}

#[cfg(any(test, windows))]
fn configuration(sides: [DriverSide; 2], blocked: bool) -> Configuration {
    if blocked {
        Configuration::Blocked
    } else if sides
        .iter()
        .all(|side| !side.file && !side.service && !side.filter)
    {
        Configuration::Clean
    } else if sides
        .iter()
        .all(|side| side.file && side.service_ready && side.filter)
    {
        Configuration::Complete
    } else {
        Configuration::Residue
    }
}

#[cfg(any(test, windows))]
fn service_ready(kind: Option<u32>, start: Option<u32>) -> bool {
    kind == Some(1) && start.is_some_and(|start| start <= 3)
}

#[cfg(any(test, windows))]
fn can_install_now(state: &State) -> bool {
    state.configuration == Configuration::Clean && state.restart.is_none() && !state.loaded
}

#[cfg(any(test, windows))]
fn pending_file_path(value: &str) -> &str {
    let value = value.trim_start_matches('!');
    value.strip_prefix('*').map_or(value, |path| {
        path.trim_start_matches(|character: char| character.is_ascii_digit())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMPLETE: DriverSide = DriverSide {
        file: true,
        service: true,
        filter: true,
        service_ready: true,
    };

    #[test]
    fn missing_keyboard_filter_with_both_known_drivers_is_residue() {
        assert_eq!(
            configuration(
                [
                    DriverSide {
                        filter: false,
                        ..COMPLETE
                    },
                    COMPLETE
                ],
                false
            ),
            Configuration::Residue
        );
    }

    #[test]
    fn foreign_or_unreadable_evidence_blocks_maintenance() {
        assert_eq!(configuration([COMPLETE; 2], true), Configuration::Blocked);
    }

    #[test]
    fn missing_or_disabled_service_start_is_residue() {
        assert!(service_ready(Some(1), Some(3)));
        for (kind, start) in [(Some(1), None), (Some(1), Some(4)), (None, Some(3))] {
            let keyboard = DriverSide {
                service_ready: service_ready(kind, start),
                ..COMPLETE
            };
            assert_eq!(
                configuration([keyboard, COMPLETE], false),
                Configuration::Residue
            );
        }
    }

    #[test]
    fn delayed_delete_path_accepts_the_windows_11_queue_prefix() {
        assert_eq!(
            pending_file_path(r"*1\??\C:\Windows\System32\drivers\mouse.sys"),
            r"\??\C:\Windows\System32\drivers\mouse.sys"
        );
    }

    #[test]
    fn inline_install_requires_clean_disk_and_no_old_runtime_or_reboot() {
        let mut state = State {
            configuration: configuration([DriverSide::default(); 2], false),
            restart: None,
            loaded: false,
            detail: String::new(),
        };
        assert!(can_install_now(&state));
        state.loaded = true;
        assert!(!can_install_now(&state));
        state.loaded = false;
        state.restart = Some(Restart::Cleanup);
        assert!(!can_install_now(&state));
    }
}
