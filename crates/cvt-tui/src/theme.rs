//! Colours and styles.
//!
//! One palette, consulted by every renderer, so that a change to how errors
//! look happens in one place. Styles are built from *semantic* roles rather
//! than literal colours: a renderer asks for [`Theme::error`], never for red,
//! which is what makes a monochrome or colour-blind-safe palette a
//! configuration change rather than a rewrite.
//!
//! Every style degrades safely on a terminal without colour: nothing relies on
//! colour alone to carry meaning, and [`Theme::monochrome`] removes it
//! entirely.

use cvt_core::settings::ThemePreset;
use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
struct Palette {
    text: Color,
    dim: Color,
    border: Color,
    border_accent: Color,
    emphasis: Color,
    ok: Color,
    warn: Color,
    error: Color,
    info: Color,
    traffic: Color,
    key_hint: Color,
    tab_active: Color,
    selection_fg: Color,
    selection_bg: Color,
    match_fg: Color,
    match_bg: Color,
    badge_fg: Color,
}

const fn palette_for(preset: ThemePreset) -> Palette {
    match preset {
        ThemePreset::Default => Palette {
            text: Color::DarkGray,
            dim: Color::DarkGray,
            border: Color::DarkGray,
            border_accent: Color::Cyan,
            emphasis: Color::Cyan,
            ok: Color::Green,
            warn: Color::Yellow,
            error: Color::Red,
            info: Color::Blue,
            traffic: Color::Magenta,
            key_hint: Color::Yellow,
            tab_active: Color::Green,
            selection_fg: Color::Indexed(231),
            selection_bg: Color::Indexed(237),
            match_fg: Color::Black,
            match_bg: Color::Yellow,
            badge_fg: Color::Black,
        },
        ThemePreset::Ocean => Palette {
            text: Color::Rgb(186, 224, 238),
            dim: Color::Rgb(104, 146, 168),
            border: Color::Rgb(46, 108, 138),
            border_accent: Color::Rgb(72, 219, 251),
            emphasis: Color::Rgb(116, 230, 255),
            ok: Color::Rgb(85, 230, 178),
            warn: Color::Rgb(255, 206, 92),
            error: Color::Rgb(255, 118, 138),
            info: Color::Rgb(92, 184, 255),
            traffic: Color::Rgb(166, 152, 255),
            key_hint: Color::Rgb(72, 219, 251),
            tab_active: Color::Rgb(85, 230, 178),
            selection_fg: Color::Rgb(235, 250, 255),
            selection_bg: Color::Rgb(20, 74, 102),
            match_fg: Color::Black,
            match_bg: Color::Rgb(255, 206, 92),
            badge_fg: Color::Black,
        },
        ThemePreset::Nord => Palette {
            text: Color::Rgb(216, 222, 233),
            dim: Color::Rgb(129, 144, 166),
            border: Color::Rgb(76, 86, 106),
            border_accent: Color::Rgb(136, 192, 208),
            emphasis: Color::Rgb(143, 188, 187),
            ok: Color::Rgb(163, 190, 140),
            warn: Color::Rgb(235, 203, 139),
            error: Color::Rgb(191, 97, 106),
            info: Color::Rgb(129, 161, 193),
            traffic: Color::Rgb(180, 142, 173),
            key_hint: Color::Rgb(136, 192, 208),
            tab_active: Color::Rgb(163, 190, 140),
            selection_fg: Color::Rgb(236, 239, 244),
            selection_bg: Color::Rgb(67, 76, 94),
            match_fg: Color::Rgb(46, 52, 64),
            match_bg: Color::Rgb(235, 203, 139),
            badge_fg: Color::Rgb(46, 52, 64),
        },
        ThemePreset::Gruvbox => Palette {
            text: Color::Rgb(235, 219, 178),
            dim: Color::Rgb(168, 153, 132),
            border: Color::Rgb(124, 111, 100),
            border_accent: Color::Rgb(254, 128, 25),
            emphasis: Color::Rgb(254, 128, 25),
            ok: Color::Rgb(184, 187, 38),
            warn: Color::Rgb(250, 189, 47),
            error: Color::Rgb(251, 73, 52),
            info: Color::Rgb(131, 165, 152),
            traffic: Color::Rgb(211, 134, 155),
            key_hint: Color::Rgb(250, 189, 47),
            tab_active: Color::Rgb(184, 187, 38),
            selection_fg: Color::Rgb(251, 241, 199),
            selection_bg: Color::Rgb(80, 73, 69),
            match_fg: Color::Rgb(40, 40, 40),
            match_bg: Color::Rgb(250, 189, 47),
            badge_fg: Color::Rgb(40, 40, 40),
        },
        ThemePreset::Catppuccin => Palette {
            text: Color::Rgb(205, 214, 244),
            dim: Color::Rgb(147, 153, 178),
            border: Color::Rgb(88, 91, 112),
            border_accent: Color::Rgb(203, 166, 247),
            emphasis: Color::Rgb(203, 166, 247),
            ok: Color::Rgb(166, 227, 161),
            warn: Color::Rgb(249, 226, 175),
            error: Color::Rgb(243, 139, 168),
            info: Color::Rgb(137, 180, 250),
            traffic: Color::Rgb(250, 179, 135),
            key_hint: Color::Rgb(245, 194, 231),
            tab_active: Color::Rgb(148, 226, 213),
            selection_fg: Color::Rgb(205, 214, 244),
            selection_bg: Color::Rgb(69, 71, 90),
            match_fg: Color::Rgb(30, 30, 46),
            match_bg: Color::Rgb(249, 226, 175),
            badge_fg: Color::Rgb(30, 30, 46),
        },
        ThemePreset::HighContrast => Palette {
            text: Color::White,
            dim: Color::Gray,
            border: Color::Gray,
            border_accent: Color::LightCyan,
            emphasis: Color::LightCyan,
            ok: Color::LightGreen,
            warn: Color::LightYellow,
            error: Color::LightRed,
            info: Color::LightBlue,
            traffic: Color::LightMagenta,
            key_hint: Color::LightYellow,
            tab_active: Color::LightGreen,
            selection_fg: Color::Black,
            selection_bg: Color::White,
            match_fg: Color::Black,
            match_bg: Color::LightYellow,
            badge_fg: Color::Black,
        },
    }
}

/// Colours and styles used across the interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    /// Whether colour is used at all.
    pub color: bool,
    /// Selected palette preset when [`Self::color`] is enabled.
    pub preset: ThemePreset,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            color: true,
            preset: ThemePreset::Default,
        }
    }
}

impl Theme {
    /// A theme that uses no colour, only attributes.
    #[must_use]
    pub fn monochrome() -> Self {
        Self {
            color: false,
            preset: ThemePreset::Default,
        }
    }

    /// Build a theme from the colour setting using the default palette preset.
    #[must_use]
    pub fn from_settings(color: bool) -> Self {
        Self {
            color,
            preset: ThemePreset::Default,
        }
    }

    /// Build a theme from both colour enablement and palette preset.
    #[must_use]
    pub fn from_ui(color: bool, preset: ThemePreset) -> Self {
        Self { color, preset }
    }

    const fn palette(self) -> Palette {
        palette_for(self.preset)
    }

    fn colour(self, c: Color) -> Style {
        if self.color {
            Style::default().fg(c)
        } else {
            Style::default()
        }
    }

    /// Primary body text with clear contrast.
    #[must_use]
    pub fn text(&self) -> Style {
        self.colour(self.palette().text)
    }

    /// Secondary muted text (alias of [`Self::dim`]).
    #[must_use]
    pub fn muted(&self) -> Style {
        self.dim()
    }

    /// Subtle panel border style.
    #[must_use]
    pub fn border(&self) -> Style {
        self.colour(self.palette().border)
    }

    /// Accent panel border style for focused/active surfaces.
    #[must_use]
    pub fn border_accent(&self) -> Style {
        self.colour(self.palette().border_accent)
    }

    /// Section or column header style.
    #[must_use]
    pub fn header(&self) -> Style {
        self.emphasis()
    }

    /// Compact success pill badge.
    #[must_use]
    pub fn badge_ok(&self) -> Style {
        let p = self.palette();
        if self.color {
            Style::default()
                .fg(p.badge_fg)
                .bg(p.ok)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        }
    }

    /// Compact warning pill badge.
    #[must_use]
    pub fn badge_warn(&self) -> Style {
        let p = self.palette();
        if self.color {
            Style::default()
                .fg(p.badge_fg)
                .bg(p.warn)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        }
    }

    /// Compact informational pill badge.
    #[must_use]
    pub fn badge_info(&self) -> Style {
        let p = self.palette();
        if self.color {
            Style::default()
                .fg(p.badge_fg)
                .bg(p.info)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        }
    }

    /// The selected row in a list or table.
    #[must_use]
    pub fn selection(&self) -> Style {
        let p = self.palette();
        if self.color {
            Style::default()
                .bg(p.selection_bg)
                .fg(p.selection_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        }
    }

    /// Secondary text: units, counts, timestamps.
    #[must_use]
    pub fn dim(&self) -> Style {
        self.colour(self.palette().dim)
    }

    /// Emphasised text.
    #[must_use]
    pub fn emphasis(&self) -> Style {
        self.colour(self.palette().emphasis)
            .add_modifier(Modifier::BOLD)
    }

    /// A successful result.
    #[must_use]
    pub fn ok(&self) -> Style {
        self.colour(self.palette().ok)
    }

    /// A warning.
    #[must_use]
    pub fn warn(&self) -> Style {
        self.colour(self.palette().warn)
    }

    /// An error, or a destructive action.
    #[must_use]
    pub fn error(&self) -> Style {
        self.colour(self.palette().error)
    }

    /// An informational note.
    #[must_use]
    pub fn info(&self) -> Style {
        self.colour(self.palette().info)
    }

    /// How a latency reading is coloured, by how usable it is.
    ///
    /// The thresholds are the ones every dashboard uses, so they will match
    /// the user's expectation: under 200 ms reads as fast, under 500 ms as
    /// acceptable, and anything above or absent as a problem.
    #[must_use]
    pub fn delay(self, millis: Option<u16>) -> Style {
        match millis {
            // Zero is what the core reports before a node has been measured,
            // which is not the same thing as a node that failed.
            Some(0) => self.dim(),
            Some(d) if d < 200 => self.ok(),
            Some(d) if d < 500 => self.warn(),
            _ => self.error(),
        }
    }

    /// The colour a traffic meter uses.
    #[must_use]
    pub fn traffic(&self) -> Style {
        self.colour(self.palette().traffic)
    }

    /// A key hint in the footer.
    #[must_use]
    pub fn key_hint(&self) -> Style {
        self.colour(self.palette().key_hint)
            .add_modifier(Modifier::BOLD)
    }

    /// The label following a key hint.
    #[must_use]
    pub fn key_label(&self) -> Style {
        self.dim()
    }

    /// The tab bar's active tab.
    #[must_use]
    pub fn tab_active(&self) -> Style {
        self.colour(self.palette().tab_active)
            .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    }

    /// A log line's style, by severity.
    #[must_use]
    pub fn log(&self, level: &str) -> Style {
        match level.to_ascii_lowercase().as_str() {
            "error" => self.error(),
            "warning" | "warn" => self.warn(),
            "debug" => self.dim(),
            _ if !self.color || self.preset == ThemePreset::Default => Style::default(),
            _ => self.text(),
        }
    }

    /// The style for a disabled or skipped row.
    #[must_use]
    pub fn disabled(&self) -> Style {
        self.dim().add_modifier(Modifier::CROSSED_OUT)
    }

    /// Highlighted search or filter keyword inside a table cell or log line.
    #[must_use]
    pub fn match_highlight(&self) -> Style {
        let p = self.palette();
        if self.color {
            Style::default()
                .fg(p.match_fg)
                .bg(p.match_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    #[test]
    fn monochrome_uses_no_colour_anywhere() {
        let t = Theme::monochrome();
        for style in [
            t.text(),
            t.muted(),
            t.border(),
            t.border_accent(),
            t.header(),
            t.badge_ok(),
            t.badge_warn(),
            t.badge_info(),
            t.selection(),
            t.dim(),
            t.emphasis(),
            t.ok(),
            t.warn(),
            t.error(),
            t.info(),
            t.traffic(),
            t.key_hint(),
            t.key_label(),
            t.tab_active(),
            t.log("error"),
            t.log("info"),
            t.disabled(),
            t.match_highlight(),
        ] {
            assert_eq!(
                style.fg, None,
                "no foreground colour in monochrome: {style:?}"
            );
            assert_eq!(
                style.bg, None,
                "no background colour in monochrome: {style:?}"
            );
        }
        // Selection still has to be visible without colour.
        assert!(t.selection().add_modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn colour_theme_actually_sets_colours() {
        let t = Theme::default();
        assert_eq!(t.error().fg, Some(Color::Red));
        assert_eq!(t.ok().fg, Some(Color::Green));
        assert_eq!(t.warn().fg, Some(Color::Yellow));
        assert_ne!(
            t.selection().bg,
            None,
            "selection needs a visible background"
        );
    }

    #[test]
    fn latency_thresholds_match_the_conventional_ones() {
        let t = Theme::default();
        assert_eq!(t.delay(Some(50)), t.ok());
        assert_eq!(t.delay(Some(199)), t.ok());
        assert_eq!(t.delay(Some(200)), t.warn());
        assert_eq!(t.delay(Some(499)), t.warn());
        assert_eq!(t.delay(Some(500)), t.error());
        assert_eq!(
            t.delay(None),
            t.error(),
            "an unmeasured node is a problem, not a zero"
        );
        assert_eq!(t.delay(Some(0)), t.dim(), "zero means not yet measured");
    }

    #[test]
    fn log_styles_track_severity() {
        let t = Theme::default();
        assert_eq!(t.log("error"), t.error());
        assert_eq!(
            t.log("ERROR"),
            t.error(),
            "the comparison is case-insensitive"
        );
        assert_eq!(t.log("warning"), t.warn());
        assert_eq!(t.log("warn"), t.warn(), "cores emit both spellings");
        assert_eq!(t.log("debug"), t.dim());
        assert_eq!(t.log("info"), Style::default());
        assert_eq!(t.log("nonsense-that-a-future-core-added"), Style::default());
    }

    #[test]
    fn from_settings_carries_the_flag() {
        assert!(!Theme::from_settings(false).color);
        assert!(Theme::from_settings(true).color);
    }

    #[test]
    fn all_theme_presets_supply_distinct_palettes_and_obey_monochrome() {
        assert_eq!(Theme::default().text().fg, Some(Color::DarkGray));
        assert_eq!(
            Theme::from_ui(true, ThemePreset::HighContrast).text().fg,
            Some(Color::White)
        );
        let mut selection_bgs = Vec::new();
        let mut text_fgs = Vec::new();
        let mut emphasis_fgs = Vec::new();
        for name in ThemePreset::ALL {
            let preset = ThemePreset::parse(name).unwrap();
            let colored = Theme::from_ui(true, preset);
            assert!(colored.color);
            assert_ne!(colored.selection().bg, None);
            selection_bgs.push(colored.selection().bg.unwrap());
            text_fgs.push(colored.text().fg.unwrap());
            emphasis_fgs.push(colored.emphasis().fg.unwrap());

            let mono = Theme::from_ui(false, preset);
            assert_eq!(mono.text().fg, None);
            assert_eq!(mono.selection().bg, None);
            assert_eq!(mono.border().fg, None);
            assert_eq!(mono.match_highlight().bg, None);
        }
        assert!(selection_bgs.windows(2).all(|w| w[0] != w[1]));
        let unique_texts: std::collections::HashSet<_> = text_fgs.into_iter().collect();
        let unique_emphases: std::collections::HashSet<_> = emphasis_fgs.into_iter().collect();
        assert_eq!(unique_texts.len(), ThemePreset::ALL.len());
        assert_eq!(unique_emphases.len(), ThemePreset::ALL.len());
    }
}
