//! Logging in by approving it in a browser.

use url::Url;

use crate::context::CliContext;
use crate::ui::Terminal;

/// Log in once the user approves it in a browser, and store the login.
pub fn log_in(context: &CliContext) -> anyhow::Result<()> {
    let terminal = context.terminal();
    let device_auth = context.login().device_auth();

    let authorization = device_auth.start()?;
    let approval_page = Url::parse(&authorization.verification_uri_complete)?;
    terminal.instruct(&approval_instructions(
        terminal,
        &approval_page,
        &authorization.user_code,
    ));
    offer_browser(terminal, &approval_page)?;

    let spinner = terminal.spinner("Waiting for approval");
    let issued = device_auth.wait_for_approval(&authorization)?;
    spinner.clear();

    context.login().app_session()?.sign_in(issued)?;

    Ok(())
}

/// Ask the user to open `page` and check that it shows `code`.
pub fn approval_instructions(terminal: &Terminal, page: &Url, code: &str) -> String {
    format!(
        "Open {} and check that it shows the code {}.",
        terminal.format_url(page),
        console::style(code).for_stderr().bold()
    )
}

/// Offer to open the approval page in a browser, when there is one and the user can
/// answer.
fn offer_browser(terminal: &Terminal, approval_page: &Url) -> anyhow::Result<()> {
    if !webbrowser::Browser::is_available() || !terminal.offer("Open it in your browser?")? {
        return Ok(());
    }
    if let Err(error) = webbrowser::open(approval_page.as_str()) {
        terminal.warning(&format!(
            "Can't open a browser ({error}), so open the link yourself."
        ));
    }
    Ok(())
}
