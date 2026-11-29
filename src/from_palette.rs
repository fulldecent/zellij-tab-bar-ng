use zellij_tile::prelude::{PaletteColor, Style};

use crate::tab_ribbon::{Chrome, Ink};

pub fn chrome_from(style: &Style) -> Chrome {
    let colors = &style.colors;
    let hover = colors.ribbon_hover_style();
    Chrome {
        bar: ink(colors.text_unselected.background),
        dark: ink(colors.ribbon_unselected.base),
        light: ink(colors.ribbon_unselected.background),
        plus_hover: ink(hover.background),
        hover_text: ink(hover.base),
        title: ink(colors.text_unselected.base),
        selected_text: ink(colors.ribbon_selected.base),
        selected_fill: ink(colors.ribbon_selected.background),
    }
}

fn ink(color: PaletteColor) -> Ink {
    match color {
        PaletteColor::EightBit(n) => Ink::Bit(n),
        PaletteColor::Rgb((r, g, b)) => Ink::Rgb(r, g, b),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zellij_tile::prelude::{PaletteColor, StyleDeclaration};

    #[test]
    fn ribbon_hover_wins_over_emphasis_1() {
        let mut style = Style::default();
        style.colors.ribbon_unselected.emphasis_1 = PaletteColor::Rgb((1, 2, 3));
        style.colors.ribbon_unselected.base = PaletteColor::Rgb((4, 5, 6));
        style.colors.ribbon_hover = Some(StyleDeclaration {
            base: PaletteColor::Rgb((7, 8, 9)),
            background: PaletteColor::Rgb((10, 11, 12)),
            ..StyleDeclaration::default()
        });
        let chrome = chrome_from(&style);
        assert_eq!(chrome.plus_hover.bg(), Ink::Rgb(10, 11, 12).bg());
        assert_eq!(chrome.hover_text.fg(), Ink::Rgb(7, 8, 9).fg());
        assert_eq!(chrome.dark.fg(), Ink::Rgb(4, 5, 6).fg());
    }

    #[test]
    fn missing_ribbon_hover_uses_emphasis_1_fill_and_unselected_text() {
        let mut style = Style::default();
        style.colors.ribbon_hover = None;
        style.colors.ribbon_unselected.emphasis_1 = PaletteColor::Rgb((1, 2, 3));
        style.colors.ribbon_unselected.base = PaletteColor::Rgb((4, 5, 6));
        let chrome = chrome_from(&style);
        assert_eq!(chrome.plus_hover.bg(), Ink::Rgb(1, 2, 3).bg());
        assert_eq!(chrome.hover_text.fg(), Ink::Rgb(4, 5, 6).fg());
    }
}
