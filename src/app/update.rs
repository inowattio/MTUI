use super::App;
use crate::compat::{self, TaskHandle, TaskPoll};
use crate::constants::message;
use crate::state::{MessageKind, StatusMessage};
use semver::Version;
use std::time::Duration;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const LATEST_RELEASE_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub(super) struct UpdateCheck {
    handle: TaskHandle<Result<String, String>>,
    manual: bool,
}

fn release_tag(path: &str) -> Option<&str> {
    path.trim_end_matches('/')
        .rsplit_once("/releases/tag/")
        .map(|(_, tag)| tag)
        .filter(|tag| !tag.is_empty())
}

fn update_status(current: &str, latest: Result<&str, &str>) -> StatusMessage {
    let tag = match latest {
        Ok(tag) => tag,
        Err(error) => return StatusMessage::err(format!("Update check failed: {error}")),
    };
    let parse = |text: &str| Version::parse(text.strip_prefix('v').unwrap_or(text));
    match (parse(tag), parse(current)) {
        (Ok(latest), Ok(running)) if latest > running => {
            StatusMessage::warn(format!("MTUI {latest} is available, running {running}"))
        }
        (Ok(_), Ok(running)) => StatusMessage::ok(format!("MTUI {running} is up to date")),
        _ => StatusMessage::err(format!("Update check failed: unrecognized release {tag}")),
    }
}

async fn latest_release() -> Result<String, String> {
    let request = async {
        let response = super::library::CLIENT
            .head(LATEST_RELEASE_URL)
            .send()
            .await?
            .error_for_status()?;
        Ok::<_, reqwest::Error>(response.url().path().to_string())
    };
    let path = match compat::timeout(REQUEST_TIMEOUT, request).await {
        Ok(Ok(path)) => path,
        Ok(Err(error)) => return Err(error.without_url().to_string()),
        Err(elapsed) => return Err(elapsed.to_string()),
    };
    release_tag(&path)
        .map(str::to_string)
        .ok_or_else(|| message::UPDATE_NO_RELEASE.to_string())
}

impl App {
    pub fn check_for_updates(&mut self) {
        self.set_settings_status(StatusMessage::info(message::CHECKING_UPDATES));
        self.spawn_update_check(true);
    }

    pub fn check_for_updates_on_startup(&mut self) {
        if self.config.check_updates_on_startup {
            self.spawn_update_check(false);
        }
    }

    fn spawn_update_check(&mut self, manual: bool) {
        match self.update_check.as_mut() {
            Some(check) => check.manual |= manual,
            None => {
                self.update_check = Some(UpdateCheck {
                    handle: compat::spawn(latest_release()),
                    manual,
                });
            }
        }
    }

    pub(super) fn poll_update_check(&mut self) {
        let Some(check) = self.update_check.as_mut() else {
            return;
        };
        let result = match check.handle.poll_result() {
            TaskPoll::Pending => return,
            TaskPoll::Finished(result) => result,
            TaskPoll::Gone => Err(message::UPDATE_TASK_STOPPED.to_string()),
        };
        let manual = check.manual;
        self.update_check = None;

        let status = update_status(
            CURRENT,
            result.as_ref().map(String::as_str).map_err(String::as_str),
        );
        match status.kind {
            MessageKind::Err => log::warn!("{}", status.text),
            _ => log::info!("{}", status.text),
        }

        let available = status.kind == MessageKind::Warn;
        if manual && self.settings().is_some() {
            self.set_settings_status(status);
        } else if manual || available {
            self.read_or_previous_mut().set_status(status);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{release_tag, update_status};
    use crate::state::MessageKind;

    #[test]
    fn the_tag_is_the_tail_of_the_release_path() {
        assert_eq!(
            release_tag("/inowattio/mtui/releases/tag/v1.13.3"),
            Some("v1.13.3")
        );
        assert_eq!(
            release_tag("/inowattio/mtui/releases/tag/v1.13.3/"),
            Some("v1.13.3")
        );
        assert_eq!(release_tag("/inowattio/mtui/releases"), None);
        assert_eq!(release_tag("/inowattio/mtui/releases/tag/"), None);
    }

    #[test]
    fn a_newer_release_is_a_warning_naming_both_versions() {
        let status = update_status("1.13.3", Ok("v1.14.0"));
        assert_eq!(status.kind, MessageKind::Warn);
        assert_eq!(status.text, "MTUI 1.14.0 is available, running 1.13.3");
    }

    #[test]
    fn versions_compare_numerically_not_as_text() {
        assert_eq!(
            update_status("1.9.1", Ok("v1.13.3")).kind,
            MessageKind::Warn
        );
        assert_eq!(update_status("1.13.3", Ok("v1.9.1")).kind, MessageKind::Ok);
    }

    #[test]
    fn the_same_or_an_older_release_is_up_to_date() {
        for tag in ["v1.13.3", "v1.13.2", "v0.9.0"] {
            let status = update_status("1.13.3", Ok(tag));
            assert_eq!(status.kind, MessageKind::Ok, "{tag}");
            assert_eq!(status.text, "MTUI 1.13.3 is up to date");
        }
    }

    #[test]
    fn failures_and_unreadable_tags_are_errors() {
        let failed = update_status("1.13.3", Err("operation timed out"));
        assert_eq!(failed.kind, MessageKind::Err);
        assert_eq!(failed.text, "Update check failed: operation timed out");

        let odd = update_status("1.13.3", Ok("nightly"));
        assert_eq!(odd.kind, MessageKind::Err);
        assert_eq!(
            odd.text,
            "Update check failed: unrecognized release nightly"
        );
    }
}
