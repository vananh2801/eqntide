//! Desktop release version helpers delegating to `eqntide::version`.

pub(crate) use eqntide::version::release_version as app_version;

#[cfg(test)]
mod tests {
    use super::*;
    use eqntide::version::{parse_running_version, parse_stable_semver};

    #[test]
    fn compiled_app_version_delegates_to_eqntide_release_version() {
        assert_eq!(app_version(), eqntide::version::release_version());
        assert!(app_version().starts_with(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn parse_helpers_delegate_to_eqntide_version() {
        assert_eq!(parse_stable_semver("v1.10.0"), Some((1, 10, 0)));
        assert_eq!(parse_stable_semver("v1.10.0-beta.1"), None);
        assert_eq!(parse_running_version("0.12.0"), Some(((0, 12, 0), false)));
        assert_eq!(
            parse_running_version("0.12.0-beta.1"),
            Some(((0, 12, 0), true))
        );
    }
}
