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
        state.dimmed,
    )
}

pub fn render_tab_line(cols: usize, state: &TabState<'_>) -> String {
    painted(cols, state).0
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

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<TabSpec> {
        (0..3)
            .map(|i| TabSpec {
                index: (i + 1) as u32,
                name: format!("Tab #{}", i + 1),
                active: i == 1,
                fullscreen: false,
                sync: false,
            })
            .collect()
    }

    fn cell_sgr(rendered: &str) -> Vec<String> {
        let mut cells = Vec::new();
        let mut params = String::new();
        let mut chars = rendered.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' {
                if chars.peek() == Some(&'[') {
                    chars.next();
                    let mut seq = String::new();
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                        seq.push(c);
                    }
                    if seq == "0" {
                        params.clear();
                    } else if params.is_empty() {
                        params = seq;
                    } else {
                        params = format!("{params};{seq}");
                    }
                }
                continue;
            }
            cells.push(params.clone());
        }
        cells
    }

    fn has_code(params: &str, code: &str) -> bool {
        params.split(';').any(|part| part == code)
    }

    #[test]
    fn nested_dimming_uses_unselected_italic_ribbons() {
        let tabs = sample();
        let plain = TabState {
            tabs: &tabs,
            session_name: Some("demo"),
            hide_session_name: false,
            chrome: Chrome::default(),
            hover_col: None,
            dimmed: false,
        };
        let dimmed = TabState {
            dimmed: true,
            ..plain
        };
        let idle = render_tab_line(80, &plain);
        let dim = render_tab_line(80, &dimmed);

        assert_eq!(strip_ansi(&idle), strip_ansi(&dim));
        assert_eq!(render_tab_hits(80, &plain), render_tab_hits(80, &dimmed));
        assert!(
            idle.contains("48;5;154"),
            "normal row keeps the active fill"
        );
        assert!(
            !dim.contains("48;5;154"),
            "dimmed row must drop the selected fill"
        );

        let text = strip_ansi(&dim);
        let cells = cell_sgr(&dim);
        let placard_end = " Zellij (demo) ".chars().count();
        for (i, ch) in text.chars().enumerate() {
            let params = &cells[i];
            if i < placard_end {
                assert!(
                    has_code(params, "2"),
                    "placard cell {i} is not faint: {params}"
                );
                assert!(
                    !has_code(params, "1"),
                    "placard cell {i} stayed bold: {params}"
                );
            } else if ch != ' ' && ch != '\u{e0ba}' && ch != '\u{e0bc}' {
                assert!(
                    has_code(params, "3"),
                    "tab cell {i} ({ch}) lost italic: {params}"
                );
            }
        }

        let plus = render_tab_hits(80, &plain)
            .into_iter()
            .find(|hit| matches!(hit.action, crate::tab_ribbon::TabAction::NewTab))
            .expect("plus");
        let hovered = TabState {
            dimmed: true,
            hover_col: Some(plus.start),
            ..plain
        };
        assert_eq!(
            render_tab_line(80, &hovered),
            dim,
            "a dimmed row ignores hover highlighting"
        );
    }
}
