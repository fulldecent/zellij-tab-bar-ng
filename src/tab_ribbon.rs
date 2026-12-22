//! Tab ribbon fitting follows the built-in tab bar: the active tab stays,
//! neighbors are added toward the shorter side, and hidden tabs become
//! `← +N` / `+N →`. The line is never wider than the screen, down to 1 column.
//!
//! Column counts use [`unicode_width`](https://docs.rs/unicode-width), the same
//! measure as Zellij's `default-plugins/bars` tab bar at v0.46.1.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Theme inks for the bar, the ribbons, and the session placard.
/// Defaults match `Styling::from(default_palette())` on Zellij 0.45:
/// bar 16, unselected base 16, unselected background 245, emphasis 255,
/// selected base 16, selected background 154, text 255.
///
/// Hover fill and hover text come from `Styling::ribbon_hover_style()`.
/// When the theme sets no `ribbon_hover`, that fill is
/// `ribbon_unselected.emphasis_1` and the text stays `ribbon_unselected.base`.
#[derive(Clone, Copy, Debug)]
pub struct Chrome {
    pub bar: Ink,
    /// `ribbon_unselected.base`. Text on an inactive tab.
    pub dark: Ink,
    /// `ribbon_unselected.background`. Fill on an inactive tab.
    pub light: Ink,
    /// `ribbon_hover_style().background`. Fill on a hovered inactive tab and on `+`.
    pub plus_hover: Ink,
    /// `ribbon_hover_style().base`. Text on a hovered inactive tab.
    pub hover_text: Ink,
    pub title: Ink,
    /// `ribbon_selected.base`. Text on the active tab.
    pub selected_text: Ink,
    /// `ribbon_selected.background`. Fill and caps on the active tab.
    pub selected_fill: Ink,
}

impl Default for Chrome {
    fn default() -> Self {
        Self {
            bar: Ink::Bit(16),
            dark: Ink::Bit(16),
            light: Ink::Bit(245),
            plus_hover: Ink::Bit(255),
            hover_text: Ink::Bit(16),
            title: Ink::Bit(255),
            selected_text: Ink::Bit(16),
            selected_fill: Ink::Bit(154),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Ink {
    Bit(u8),
    Rgb(u8, u8, u8),
}

impl Ink {
    pub fn fg(self) -> String {
        match self {
            Ink::Bit(n) => format!("38;5;{n}"),
            Ink::Rgb(r, g, b) => format!("38;2;{r};{g};{b}"),
        }
    }
    pub fn bg(self) -> String {
        match self {
            Ink::Bit(n) => format!("48;5;{n}"),
            Ink::Rgb(r, g, b) => format!("48;2;{r};{g};{b}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    /// The tab's own ribbon. A press switches to this tab.
    Switch(u32),
    /// A `← +N` / `+N →` chip. A press switches to the hidden tab.
    Reveal(u32),
    NewTab,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabHit {
    pub start: usize,
    pub end: usize,
    pub action: TabAction,
}

/// A tab ribbon can be renamed. An overflow chip and `+` cannot.
pub fn click_zone(action: TabAction) -> crate::double_click::Zone {
    match action {
        TabAction::Switch(index) => crate::double_click::Zone::Tab(index),
        TabAction::Reveal(_) | TabAction::NewTab => crate::double_click::Zone::Other,
    }
}

#[derive(Clone, Debug)]
pub struct TabSpec {
    /// 1-based index. `switch_tab_to` uses this.
    pub index: u32,
    pub name: String,
    pub active: bool,
    pub fullscreen: bool,
    pub sync: bool,
}

#[derive(Clone)]
struct Piece {
    width: usize,
    ansi: String,
    action: Option<TabAction>,
    /// Text between the caps. A flat piece is this text with no caps.
    body: String,
    selected: bool,
    flat: bool,
}

fn blank(action: Option<TabAction>) -> Piece {
    Piece {
        width: 0,
        ansi: String::new(),
        action,
        body: String::new(),
        selected: false,
        flat: true,
    }
}

pub(crate) fn strip_ansi(rendered: &str) -> String {
    let mut out = String::new();
    let mut chars = rendered.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                chars.next();
                for c in chars.by_ref() {
                    if c == '\u{7}' || c == '\\' {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn col_width(text: &str) -> usize {
    text.width()
}

fn truncate_cols(text: &str, cols: usize) -> String {
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let cw = ch.width().unwrap_or(0);
        if used + cw > cols {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out
}

fn painted_width(rendered: &str) -> usize {
    col_width(&strip_ansi(rendered))
}

fn hits_of(line: &[Piece]) -> Vec<TabHit> {
    let mut hits = Vec::new();
    let mut at = 0;
    for piece in line {
        if let Some(action) = piece.action {
            if piece.width > 0 {
                hits.push(TabHit {
                    start: at,
                    end: at + piece.width,
                    action,
                });
            }
        }
        at += piece.width;
    }
    hits
}

fn clip_line(line: &mut Vec<Piece>, cols: usize) {
    let mut used = 0;
    let mut keep = 0;
    for piece in line.iter() {
        if used + piece.width > cols {
            break;
        }
        used += piece.width;
        keep += 1;
    }
    // A following piece that does not fit whole stays off. The active tab
    // was already shrunk to `cols` before neighbors were added.
    line.truncate(keep);
}

#[derive(Clone, Copy)]
enum Collapse {
    Long,
    Short,
}

fn try_fill(
    before: &[Piece],
    after: &[Piece],
    middle: &[Piece],
    cols: usize,
    style: Collapse,
    chrome: &Chrome,
) -> Option<Vec<Piece>> {
    let mut before = before.to_vec();
    let mut after = after.to_vec();
    let mut shown = middle.to_vec();
    let mut middle_size: usize = shown.iter().map(|p| p.width).sum();
    let mut total_left = 0;
    let mut total_right = 0;

    loop {
        let left_count = before.len();
        let right_count = after.len();
        let collapsed_left = collapse_piece(left_count, Side::Left, style, before.last(), chrome);
        let collapsed_right =
            collapse_piece(right_count, Side::Right, style, after.first(), chrome);
        let total = collapsed_left.width + middle_size + collapsed_right.width;
        if total > cols {
            return None;
        }

        let left_w = before.last().map(|p| p.width).unwrap_or(usize::MAX);
        let right_w = after.first().map(|p| p.width).unwrap_or(usize::MAX);
        let size_left = left_w
            .saturating_add(total)
            .saturating_sub(if left_count == 1 {
                collapsed_left.width
            } else {
                0
            });
        let size_right = right_w
            .saturating_add(total)
            .saturating_sub(if right_count == 1 {
                collapsed_right.width
            } else {
                0
            });
        let left_fits = size_left <= cols;
        let right_fits = size_right <= cols;

        if (total_left <= total_right || !right_fits) && left_fits {
            let tab = before.pop().unwrap();
            middle_size += tab.width;
            total_left += tab.width;
            shown.insert(0, tab);
        } else if right_fits {
            let tab = after.remove(0);
            middle_size += tab.width;
            total_right += tab.width;
            shown.push(tab);
        } else {
            if collapsed_left.width > 0 {
                shown.insert(0, collapsed_left);
            }
            if collapsed_right.width > 0 {
                shown.push(collapsed_right);
            }
            return Some(shown);
        }
    }
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

fn collapse_piece(
    count: usize,
    side: Side,
    style: Collapse,
    edge: Option<&Piece>,
    chrome: &Chrome,
) -> Piece {
    if count == 0 {
        return blank(None);
    }
    let body = match (style, side) {
        (Collapse::Long, Side::Left) => format!(" ← +{count} "),
        (Collapse::Long, Side::Right) => format!(" +{count} → "),
        (Collapse::Short, _) => format!("+{count}"),
    };
    let action = edge.and_then(|piece| match piece.action {
        Some(TabAction::Switch(index) | TabAction::Reveal(index)) => Some(TabAction::Reveal(index)),
        other => other,
    });
    ribbon(&body, false, action, chrome)
}

const PLUS_WIDTH: usize = 5;

fn plus_button(chrome: &Chrome, hovered: bool) -> Piece {
    let body = " + ";
    let ansi = paint_plus(body, hovered, false, chrome);
    Piece {
        width: 2 + col_width(body),
        ansi,
        action: Some(TabAction::NewTab),
        body: body.to_string(),
        selected: false,
        flat: false,
    }
}

fn label_of(tab: &TabSpec) -> String {
    let mut name = tab.name.clone();
    if tab.fullscreen {
        name.push_str(" [full]");
    }
    if tab.sync {
        name.push_str(" [sync]");
    }
    name
}

fn full_tab(tab: &TabSpec, chrome: &Chrome) -> Piece {
    ribbon(
        &format!(" {} ", label_of(tab)),
        tab.active,
        Some(TabAction::Switch(tab.index)),
        chrome,
    )
}

fn clip_ansi_piece(piece: &Piece, max_width: usize, chrome: &Chrome) -> Piece {
    if max_width == 0 {
        return blank(piece.action);
    }
    // The active tab is shrunk through shrink_named when we know the name.
    // This fallback keeps an already-built piece inside the remaining columns.
    let visible = strip_ansi(&piece.ansi);
    let clipped = truncate_cols(&visible, max_width);
    Piece {
        width: col_width(&clipped),
        ansi: paint_flat(&clipped, piece.selected, false, false, chrome),
        action: piece.action,
        body: clipped,
        selected: piece.selected,
        flat: true,
    }
}

fn shrink_named(tab: &TabSpec, max_width: usize, chrome: &Chrome) -> Piece {
    let label = label_of(tab);
    let action = Some(TabAction::Switch(tab.index));
    let full = ribbon(&format!(" {label} "), tab.active, action, chrome);
    if full.width <= max_width {
        return full;
    }
    if max_width == 0 {
        return blank(action);
    }
    let body_budget = max_width.saturating_sub(2);
    let body = if body_budget == 0 {
        String::new()
    } else if body_budget < 4 {
        truncate_cols("…", body_budget)
    } else {
        let keep = body_budget - 3; // two spaces and the ellipsis
        let truncated = truncate_cols(&label, keep);
        format!(" {truncated}… ")
    };
    let made = if body.is_empty() && max_width < 2 {
        clip_ansi_piece(&full, max_width, chrome)
    } else if max_width < 2 {
        clip_ansi_piece(
            &ribbon(&body, tab.active, action, chrome),
            max_width,
            chrome,
        )
    } else {
        ribbon(&body, tab.active, action, chrome)
    };
    if made.width <= max_width {
        made
    } else {
        clip_ansi_piece(&made, max_width, chrome)
    }
}

fn ribbon(body: &str, active: bool, action: Option<TabAction>, chrome: &Chrome) -> Piece {
    Piece {
        width: 2 + col_width(body),
        ansi: paint_ribbon(body, active, false, false, chrome),
        action,
        body: body.to_string(),
        selected: active,
        flat: false,
    }
}

/// Active fill is `ribbon_selected`. Inactive fill is `ribbon_unselected`.
/// Hover uses `ribbon_hover_style()` for the text and the fill.
/// A nested or ascended session paints every ribbon unselected and italic.
fn ribbon_inks(selected: bool, hovered: bool, dimmed: bool, chrome: &Chrome) -> (Ink, Ink) {
    if dimmed {
        (chrome.dark, chrome.light)
    } else if selected {
        (chrome.selected_text, chrome.selected_fill)
    } else if hovered {
        (chrome.hover_text, chrome.plus_hover)
    } else {
        (chrome.dark, chrome.light)
    }
}

fn paint_ribbon(
    body: &str,
    selected: bool,
    hovered: bool,
    dimmed: bool,
    chrome: &Chrome,
) -> String {
    let (text, fill) = ribbon_inks(selected, hovered, dimmed, chrome);
    let cap = fill.fg();
    let bar = chrome.bar.bg();
    let fg = text.fg();
    let bg = fill.bg();
    let body_sgr = if dimmed { format!("3;{fg}") } else { fg };
    format!(
        "\u{1b}[0m\u{1b}[{cap}m\u{1b}[{bar}m\u{e0ba}\u{1b}[0m\u{1b}[{body_sgr}m\u{1b}[{bg}m{body}\u{1b}[0m\u{1b}[{cap}m\u{1b}[{bar}m\u{e0bc}\u{1b}[0m"
    )
}

fn paint_plus(body: &str, hovered: bool, dimmed: bool, chrome: &Chrome) -> String {
    let (text_ink, fill) = ribbon_inks(false, hovered, dimmed, chrome);
    let cap = fill.fg();
    let bar = chrome.bar.bg();
    let fg = text_ink.fg();
    let bg = fill.bg();
    let body_sgr = if dimmed {
        format!("3;{fg}")
    } else {
        format!("1;{fg}")
    };
    format!(
        "\u{1b}[0m\u{1b}[{cap}m\u{1b}[{bar}m\u{e0ba}\u{1b}[0m\u{1b}[{body_sgr}m\u{1b}[{bg}m{body}\u{1b}[0m\u{1b}[{cap}m\u{1b}[{bar}m\u{e0bc}\u{1b}[0m"
    )
}

fn paint_flat(text: &str, selected: bool, hovered: bool, dimmed: bool, chrome: &Chrome) -> String {
    let (text_ink, fill) = ribbon_inks(selected, hovered, dimmed, chrome);
    let weight = if dimmed { "3;" } else { "" };
    format!(
        "\u{1b}[0m\u{1b}[{weight}{}m\u{1b}[{}m{text}\u{1b}[0m",
        text_ink.fg(),
        fill.bg()
    )
}

fn repaint_dimmed(line: &mut [Piece], chrome: &Chrome) {
    for piece in line.iter_mut() {
        if piece.width == 0 {
            continue;
        }
        piece.ansi = if piece.action == Some(TabAction::NewTab) {
            paint_plus(&piece.body, false, true, chrome)
        } else if piece.flat {
            paint_flat(&piece.body, false, false, true, chrome)
        } else {
            paint_ribbon(&piece.body, false, false, true, chrome)
        };
        piece.selected = false;
    }
}

fn apply_hover(line: &mut [Piece], hover_col: Option<usize>, chrome: &Chrome) {
    let Some(col) = hover_col else {
        return;
    };
    let mut at = 0;
    for piece in line.iter_mut() {
        let end = at + piece.width;
        if piece.width > 0 && col >= at && col < end {
            match piece.action {
                Some(TabAction::NewTab) => *piece = plus_button(chrome, true),
                Some(_) if !piece.selected => {
                    piece.ansi = if piece.flat {
                        paint_flat(&piece.body, false, true, false, chrome)
                    } else {
                        paint_ribbon(&piece.body, false, true, false, chrome)
                    };
                }
                _ => {}
            }
            return;
        }
        at = end;
    }
}

fn prepare(tabs: &[TabSpec], cols: usize, chrome: &Chrome) -> (Vec<Piece>, Vec<Piece>, Vec<Piece>) {
    let active_pos = tabs.iter().position(|tab| tab.active).unwrap_or(0);
    let active = shrink_named(&tabs[active_pos], cols, chrome);
    let before: Vec<Piece> = tabs[..active_pos]
        .iter()
        .map(|tab| full_tab(tab, chrome))
        .collect();
    let after: Vec<Piece> = tabs[active_pos + 1..]
        .iter()
        .map(|tab| full_tab(tab, chrome))
        .collect();
    (before, after, vec![active])
}

pub(crate) fn render_tabs_themed(
    tabs: &[TabSpec],
    cols: usize,
    session_name: Option<&str>,
    hide_session_name: bool,
    chrome: &Chrome,
    hover_col: Option<usize>,
    dimmed: bool,
) -> (String, Vec<TabHit>) {
    if cols == 0 {
        return (String::new(), Vec::new());
    }
    let hover_col = if dimmed { None } else { hover_col };
    let (prefix, prefix_w) = session_prefix(session_name, hide_session_name, cols, chrome, dimmed);
    let tab_cols = cols - prefix_w;
    let tab_hover = hover_col.and_then(|col| {
        if tab_cols > 0 && col >= prefix_w && col < prefix_w + tab_cols {
            Some(col - prefix_w)
        } else {
            None
        }
    });
    let (body, mut hits) = if tabs.is_empty() || tab_cols == 0 {
        (String::new(), Vec::new())
    } else {
        render_tab_body(tabs, tab_cols, chrome, tab_hover, dimmed)
    };
    let body_w = painted_width(&body);
    for hit in &mut hits {
        hit.start += prefix_w;
        hit.end += prefix_w;
    }
    let pad = cols.saturating_sub(prefix_w + body_w);
    let pad_ansi = if pad > 0 {
        let bar = chrome.bar.bg();
        format!("\u{1b}[0m\u{1b}[{bar}m{}", " ".repeat(pad))
    } else {
        String::new()
    };
    (format!("{prefix}{body}{pad_ansi}"), hits)
}

pub fn prefix_columns(session_name: Option<&str>, hide_session_name: bool, cols: usize) -> usize {
    session_prefix(
        session_name,
        hide_session_name,
        cols,
        &Chrome::default(),
        false,
    )
    .1
}

fn session_prefix(
    session_name: Option<&str>,
    hide_session_name: bool,
    cols: usize,
    chrome: &Chrome,
    dimmed: bool,
) -> (String, usize) {
    let mut ansi = String::new();
    let mut used = 0;
    let placard = " Zellij ";
    let placard_w = col_width(placard);
    if cols >= placard_w {
        ansi.push_str(&on_bar_prefix(placard, chrome, dimmed));
        used += placard_w;
    }
    if !hide_session_name {
        if let Some(name) = session_name.filter(|name| !name.is_empty()) {
            let part = format!("({name}) ");
            let width = col_width(&part);
            if used + width <= cols {
                ansi.push_str(&on_bar_prefix(&part, chrome, dimmed));
                used += width;
            }
        }
    }
    (ansi, used)
}

fn on_bar_prefix(text: &str, chrome: &Chrome, dimmed: bool) -> String {
    let fg = chrome.title.fg();
    let bg = chrome.bar.bg();
    if dimmed {
        format!("\u{1b}[0m\u{1b}[2;{fg}m\u{1b}[{bg}m{text}")
    } else {
        format!("\u{1b}[0m\u{1b}[1;{fg}m\u{1b}[{bg}m{text}")
    }
}

fn render_tab_body(
    tabs: &[TabSpec],
    cols: usize,
    chrome: &Chrome,
    hover_col: Option<usize>,
    dimmed: bool,
) -> (String, Vec<TabHit>) {
    let (before, after, middle) = prepare(tabs, cols, chrome);
    let mut line = try_fill(&before, &after, &middle, cols, Collapse::Long, chrome)
        .or_else(|| try_fill(&before, &after, &middle, cols, Collapse::Short, chrome))
        .unwrap_or(middle);

    let used = line.iter().map(|p| p.width).sum::<usize>();
    if used + PLUS_WIDTH <= cols {
        line.push(plus_button(chrome, false));
    }
    if dimmed {
        repaint_dimmed(&mut line, chrome);
    } else {
        apply_hover(&mut line, hover_col, chrome);
    }
    clip_line(&mut line, cols);
    let hits = hits_of(&line);
    let ansi = line.into_iter().map(|p| p.ansi).collect();
    (ansi, hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(n: usize, active: usize) -> Vec<TabSpec> {
        (0..n)
            .map(|i| TabSpec {
                index: (i + 1) as u32,
                name: format!("Tab #{}", i + 1),
                active: i == active,
                fullscreen: false,
                sync: false,
            })
            .collect()
    }

    fn visible_line(rendered: &str) -> String {
        strip_ansi(rendered)
    }

    fn column_of(text: &str, needle: &str) -> usize {
        let byte = text.find(needle).expect(needle);
        col_width(&text[..byte])
    }

    #[test]
    fn ribbon_glyphs_are_one_column() {
        assert_eq!(col_width("\u{e0ba}"), 1);
        assert_eq!(col_width("\u{e0bc}"), 1);
        assert_eq!(col_width("…"), 1);
    }

    #[test]
    fn never_wider_than_the_screen() {
        for n in 1..8 {
            for active in 0..n {
                for cols in 0..80 {
                    let (line, hits) = render_tabs_themed(
                        &tabs(n, active),
                        cols,
                        None,
                        false,
                        &Chrome::default(),
                        None,
                        false,
                    );
                    let text = visible_line(&line);
                    assert!(
                        col_width(&text) <= cols,
                        "{n} tabs active {active} at {cols}: {text}"
                    );
                    for hit in hits {
                        assert!(hit.end <= cols);
                        assert!(hit.start < hit.end);
                    }
                }
            }
        }
    }

    #[test]
    fn wide_line_shows_every_name_and_the_plus() {
        let (line, hits) = render_tabs_themed(
            &tabs(3, 1),
            120,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        let text = visible_line(&line);
        assert!(text.starts_with(" Zellij (demo) "));
        assert!(text.contains("Tab #1"));
        assert!(text.contains("Tab #2"));
        assert!(text.contains("Tab #3"));
        assert!(text.contains('+'));
        assert!(!text.contains('←'));
        assert!(line.contains("48;5;154"));
        assert!(line.contains("48;5;245"));
        let plus_at = column_of(&text, "+");
        assert!(hits.iter().any(|hit| {
            hit.action == TabAction::NewTab && plus_at >= hit.start && plus_at < hit.end
        }));
        let tab2 = column_of(&text, "Tab #2");
        assert!(hits.iter().any(|hit| {
            hit.action == TabAction::Switch(2) && tab2 >= hit.start && tab2 < hit.end
        }));
    }

    #[test]
    fn eighty_columns_match_the_ribbon_picture() {
        let (line, _) = render_tabs_themed(
            &tabs(3, 1),
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        let text = visible_line(&line);
        assert_eq!(col_width(&text), 80);
        assert!(text.contains("\u{e0ba} Tab #1 \u{e0bc}"));
        assert!(text.contains("\u{e0ba} Tab #2 \u{e0bc}"));
        assert!(text.contains("\u{e0ba} Tab #3 \u{e0bc}"));
        assert!(text.contains("\u{e0ba} + \u{e0bc}"));
        assert!(!text.contains('←'));
    }

    #[test]
    fn plus_hover_uses_the_hover_ink() {
        let tabs = tabs(3, 1);
        let (plain, hits) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        let plus = hits
            .iter()
            .find(|hit| hit.action == TabAction::NewTab)
            .expect("plus");
        let (line, _) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            Some(plus.start),
            false,
        );
        assert_ne!(line, plain);
        assert!(line.contains("48;5;255"));
        assert!(line.contains("48;5;245"));
        assert!(line.contains("48;5;154"));
    }

    #[test]
    fn plus_hover_uses_hover_text() {
        let chrome = Chrome {
            dark: Ink::Bit(21),
            hover_text: Ink::Bit(41),
            ..Chrome::default()
        };
        let tabs = tabs(3, 1);
        let (_, hits) = render_tabs_themed(&tabs, 80, None, false, &chrome, None, false);
        let plus = hits
            .iter()
            .find(|hit| hit.action == TabAction::NewTab)
            .expect("plus");
        let (line, _) =
            render_tabs_themed(&tabs, 80, None, false, &chrome, Some(plus.start), false);
        assert!(line.contains("38;5;41"));
    }

    #[test]
    fn inactive_tab_hover_uses_the_hover_ink() {
        let tabs = tabs(3, 1);
        let (plain, hits) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        let tab = hits
            .iter()
            .find(|hit| hit.action == TabAction::Switch(1))
            .expect("tab 1");
        let (line, _) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            Some(tab.start),
            false,
        );
        assert_ne!(line, plain);
        assert!(line.contains("48;5;255"));
        assert!(line.contains("48;5;154"));
    }

    #[test]
    fn inactive_tab_hover_uses_hover_text() {
        let chrome = Chrome {
            dark: Ink::Bit(21),
            hover_text: Ink::Bit(41),
            ..Chrome::default()
        };
        let tabs = tabs(3, 1);
        let (_, hits) = render_tabs_themed(&tabs, 80, None, false, &chrome, None, false);
        let tab = hits
            .iter()
            .find(|hit| hit.action == TabAction::Switch(1))
            .expect("tab 1");
        let (line, _) = render_tabs_themed(&tabs, 80, None, false, &chrome, Some(tab.start), false);
        assert!(line.contains("38;5;41"));
    }

    #[test]
    fn active_tab_hover_keeps_the_selected_ink() {
        let tabs = tabs(3, 1);
        let (plain, hits) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        let tab = hits
            .iter()
            .find(|hit| hit.action == TabAction::Switch(2))
            .expect("active tab");
        let (line, _) = render_tabs_themed(
            &tabs,
            80,
            Some("demo"),
            false,
            &Chrome::default(),
            Some(tab.start),
            false,
        );
        assert_eq!(line, plain);
    }

    #[test]
    fn clipped_active_tab_keeps_the_selected_fill() {
        let (line, _) =
            render_tabs_themed(&tabs(1, 0), 1, None, true, &Chrome::default(), None, false);
        assert!(line.contains("48;5;154"));
        assert!(!line.contains("48;5;238"));
    }

    #[test]
    fn custom_selected_colors_paint_a_full_tab_and_a_clipped_tab() {
        let chrome = Chrome {
            bar: Ink::Bit(16),
            dark: Ink::Bit(21),
            light: Ink::Bit(22),
            plus_hover: Ink::Bit(23),
            hover_text: Ink::Bit(21),
            title: Ink::Bit(255),
            selected_text: Ink::Bit(31),
            selected_fill: Ink::Bit(32),
        };
        let (wide, _) = render_tabs_themed(&tabs(2, 0), 80, None, true, &chrome, None, false);
        assert!(wide.contains("38;5;31"));
        assert!(wide.contains("48;5;32"));
        assert!(wide.contains("38;5;21"));
        assert!(wide.contains("48;5;22"));
        assert!(!wide.contains("48;5;154"));
        assert!(!wide.contains("48;5;238"));

        let (clipped, _) = render_tabs_themed(&tabs(1, 0), 1, None, true, &chrome, None, false);
        assert!(clipped.contains("38;5;31"));
        assert!(clipped.contains("48;5;32"));
        assert!(!clipped.contains("38;5;21"));
        assert!(!clipped.contains("48;5;22"));
        assert!(!clipped.contains("48;5;154"));
    }

    #[test]
    fn an_overflow_chip_is_not_a_tab() {
        use crate::double_click::{target_at, ClickTarget};

        let tabs = tabs(8, 3);
        for cols in 20..80 {
            let (line, hits) =
                render_tabs_themed(&tabs, cols, None, false, &Chrome::default(), None, false);
            let text = visible_line(&line);
            let Some(byte) = text.find('←') else {
                continue;
            };
            let col = col_width(&text[..byte]);
            let zones: Vec<_> = hits
                .iter()
                .map(|hit| (hit.start, hit.end, click_zone(hit.action)))
                .collect();
            assert_eq!(target_at(col, 0, &zones), ClickTarget::Other, "{text}");
            assert!(hits.iter().any(|hit| {
                matches!(hit.action, TabAction::Reveal(_)) && col >= hit.start && col < hit.end
            }));
            let tab = hits
                .iter()
                .find(|hit| matches!(hit.action, TabAction::Switch(_)));
            let tab = tab.expect("the active tab stays");
            assert!(matches!(
                click_zone(tab.action),
                crate::double_click::Zone::Tab(_)
            ));
            return;
        }
        panic!("no width collapsed a tab into ←");
    }

    #[test]
    fn narrow_line_keeps_the_active_tab_and_counts_the_rest() {
        let (line, _) = render_tabs_themed(
            &tabs(6, 2),
            36,
            None,
            false,
            &Chrome::default(),
            None,
            false,
        );
        let text = visible_line(&line);
        assert!(text.contains("Tab #3") || text.contains('…'));
        assert!(text.contains('+') || text.contains('…') || text.contains('←'));
        assert!(col_width(&text) <= 36);
    }

    #[test]
    fn one_column_is_a_single_cell() {
        let (line, _) = render_tabs_themed(
            &tabs(3, 0),
            1,
            Some("demo"),
            false,
            &Chrome::default(),
            None,
            false,
        );
        assert_eq!(col_width(&visible_line(&line)), 1);
    }

    #[test]
    fn suffixes_mark_fullscreen_and_sync() {
        let tabs = vec![TabSpec {
            index: 1,
            name: "Main".into(),
            active: true,
            fullscreen: true,
            sync: true,
        }];
        let (line, _) = render_tabs_themed(&tabs, 80, None, false, &Chrome::default(), None, false);
        let text = visible_line(&line);
        assert!(text.contains("Main [full] [sync]"));
    }

    #[test]
    fn wide_character_names_stay_inside_the_screen() {
        let tabs = vec![TabSpec {
            index: 1,
            name: "画面".into(),
            active: true,
            fullscreen: false,
            sync: false,
        }];
        for cols in 1..40 {
            let (line, hits) =
                render_tabs_themed(&tabs, cols, None, false, &Chrome::default(), None, false);
            let text = visible_line(&line);
            assert!(col_width(&text) <= cols, "{cols}: {text}");
            for hit in hits {
                assert!(hit.end <= cols);
            }
        }
    }
}
