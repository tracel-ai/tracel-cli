//! What the CLI calls itself when it asks the Tracel Console for something.

use tracel_client::UserAgent;

/// The CLI, its version and the platform it runs on, such as `tracel-cli/0.7.1 (linux x86_64)`.
pub fn user_agent() -> UserAgent {
    UserAgent::new(&description()).unwrap_or_default()
}

fn description() -> String {
    format!(
        "{}/{} ({} {})",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_this_build_when_naming_the_cli_then_the_tracel_console_is_told_its_version_and_platform()
     {
        let description = description();

        assert!(description.starts_with("tracel-cli/"), "{description}");
        assert!(
            description.contains(env!("CARGO_PKG_VERSION")),
            "{description}"
        );
        assert!(description.contains(std::env::consts::OS), "{description}");
        assert!(
            description.contains(std::env::consts::ARCH),
            "{description}"
        );
    }

    #[test]
    fn given_this_build_when_naming_the_cli_then_the_description_is_what_is_sent() {
        let user_agent = user_agent();

        assert_eq!(user_agent.header().to_str().unwrap(), description());
    }
}
