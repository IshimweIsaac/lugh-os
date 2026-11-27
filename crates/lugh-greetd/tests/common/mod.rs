//! Shared by the integration tests.

use std::time::Duration;

use lugh_greetd::fake::FakeConfig;

/// Longest wait for anything the fake or the backend sends.
pub(crate) const WAIT: Duration = Duration::from_secs(10);

/// `amara` / `s3cret`, plus `otp` / `pw` with the one-time code `123456`.
pub(crate) fn config() -> FakeConfig {
    let mut config = FakeConfig::with_user("amara", "s3cret");
    config.users.insert("otp".into(), "pw".into());
    config.multi_prompt_users = vec!["otp".into()];
    config.otp = "123456".into();
    config
}
