use unicode_width::UnicodeWidthStr;

use crate::tab_ribbon::{
    render_tabs_themed, strip_ansi as strip_ribbon_ansi, Chrome, TabHit, TabSpec,
};

/// Snapshot the tab plugin would paint. No Zellij I/O.
#[derive(Clone, Copy, Debug)]
pub struct TabState<'a> {
    pub tabs: &'a [TabSpec],
    pub session_name: Option<&'a str>,
    pub hide_session_name: bool,
    pub chrome: Chrome,
    /// Cell column under the pointer. Resolved while painting, so the first
    /// frame after a hover already uses the hover color.
    pub hover_col: Option<usize>,
    /// Nested or ascended session. The stock bars dim that row.
    pub dimmed: bool,
}

fn painted(cols: usize, state: &TabState<'_>) -> (String, Vec<TabHit>) {
    render_tabs_themed(
        state.tabs,
        cols,
        state.session_name,
        state.hide_session_name,
        &state.chrome,
        state.hover_col,
    )
}

fn dim_if_nested(line: String, dimmed: bool) -> String {
    if !dimmed {
        return line;
    }
    // The painters reset SGR before every chunk, so italic has to follow each reset.
    let mut out = line.replace("\u{1b}[0m", "\u{1b}[0m\u{1b}[3m");
    if !out.starts_with("\u{1b}[3m") {
        out.insert_str(0, "\u{1b}[3m");
    }
    out.push_str("\u{1b}[23m");
    out
}

pub fn render_tab_line(cols: usize, state: &TabState<'_>) -> String {
    dim_if_nested(painted(cols, state).0, state.dimmed)
}

pub fn render_tab_hits(cols: usize, state: &TabState<'_>) -> Vec<TabHit> {
    painted(cols, state).1
}

pub fn visible_width(rendered: &str) -> usize {
    strip_ansi(rendered).width()
}

pub fn strip_ansi(rendered: &str) -> String {
    strip_ribbon_ansi(rendered)
}
