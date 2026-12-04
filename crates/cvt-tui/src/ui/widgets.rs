//! Shared widgets with semantic theme styles and empty-list messages.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Margin, Position, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Paragraph, Row, Table as TableWidget, TableState, Wrap};
use unicode_width::UnicodeWidthStr as _;

use crate::action::Screen;
use crate::app::{App, StatusKind};
use crate::state::{Filterable, Table, human_bytes, human_delay};
use crate::theme::Theme;

/// A bordered panel with an emphasised title.
///
/// Rounded corners are used everywhere so that a frame reads as a frame and
/// never competes with the box-drawing characters of a table header.
#[must_use]
pub fn panel(title: impl Into<Line<'static>>, theme: Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
        .title(title.into())
        .title_style(theme.header())
}

/// A bordered panel with no title.
#[must_use]
pub fn empty_panel(theme: Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme.border())
}

/// The rows a table currently shows, with the filter applied.
///
/// [`Table`] keeps its visible set private, so the renderer recomputes it with
/// the same predicate the table used. Indices therefore line up with
/// [`Table::selected_index`] and [`Table::offset`], which is what makes the
/// cursor land on the row the user is looking at.
#[must_use]
pub fn visible<T: Filterable>(table: &Table<T>) -> Vec<&T> {
    let needle = table.filter();
    table
        .items()
        .iter()
        .filter(|row| row.matches_filter(needle))
        .collect()
}

/// The widget state matching a table's cursor and scroll position.
#[must_use]
pub fn state_of<T: Filterable>(table: &Table<T>) -> TableState {
    let selected = if table.is_empty() {
        None
    } else {
        Some(table.selected_index())
    };
    TableState::new()
        .with_offset(table.offset())
        .with_selected(selected)
}

/// The cursor and scroll state for whichever table is on screen.
#[must_use]
pub fn active_state(app: &App) -> TableState {
    match app.screen {
        Screen::Profiles => state_of(&app.profiles),
        Screen::Rules => state_of(&app.rules),
        Screen::Tests => state_of(&app.tests),
        Screen::Settings => state_of(&app.settings_rows),
        Screen::Connections => state_of(&app.connections),
        _ => state_of(&app.nodes),
    }
}

/// A table of rows, ready to draw.
#[derive(Debug, Clone)]
pub struct ListSpec {
    /// Cursor and scroll position.
    pub state: TableState,
    /// The panel title.
    pub title: String,
    /// Column headings.
    pub header: Vec<&'static str>,
    /// Column widths.
    pub widths: Vec<Constraint>,
    /// The rows to show.
    pub rows: Vec<Row<'static>>,
    /// What to say when there is nothing to show.
    pub empty: String,
}

/// Draw a list, or a useful message when it has no rows.
pub fn list(frame: &mut Frame<'_>, area: Rect, app: &App, spec: ListSpec) {
    list_with_spacing(frame, area, app, spec, 1);
}

/// Which interactive region of the inline filter bar was clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterBarHit {
    /// Edit the filter text (opens Search prompt).
    Edit,
    /// Clear the active filter.
    Clear,
}

/// Geometry of the 1-row inline filter bar on screens with an active filter, if shown.
#[must_use]
pub(crate) fn filter_bar_area(app: &App) -> Option<Rect> {
    let filter = app.active_filter();
    if filter.is_empty() {
        return None;
    }
    let content = Rect::new(0, 1, app.viewport.0, app.viewport.1.saturating_sub(2));
    match app.screen {
        Screen::Home | Screen::Help => None,
        Screen::Logs => {
            let inner = empty_panel(app.theme).inner(content);
            (inner.height >= 3 && inner.width > 0).then_some(Rect::new(
                inner.x,
                inner.y,
                inner.width,
                1,
            ))
        }
        screen => {
            let (list, _) = super::list_and_detail_for(content, screen);
            let inner = empty_panel(app.theme).inner(list);
            (inner.height >= 4 && inner.width > 0).then_some(Rect::new(
                inner.x,
                inner.y,
                inner.width,
                1,
            ))
        }
    }
}

/// Hit-test a mouse click against the inline filter bar.
#[must_use]
pub(crate) fn filter_bar_hit(app: &App, column: u16, row: u16) -> Option<FilterBarHit> {
    let area = filter_bar_area(app)?;
    if !area.contains(Position::new(column, row)) {
        return None;
    }
    let clear_text = app.tr("Esc clear");
    let clear_badge = format!("[{clear_text}]");
    let clear_width = u16::try_from(clear_badge.width()).unwrap_or(u16::MAX);
    let clear_start = area.right().saturating_sub(clear_width.saturating_add(1));
    if column >= clear_start {
        Some(FilterBarHit::Clear)
    } else {
        Some(FilterBarHit::Edit)
    }
}

/// Render the 1-row inline filter bar (`filter: <q> (shown/total)  [/ edit] [Esc clear]`).
pub(crate) fn render_filter_bar(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    shown: usize,
    total: usize,
) {
    if area.is_empty() {
        return;
    }
    let filter = app.active_filter();
    let left_prefix = format!("{}: ", app.tr("filter"));
    let counts = format!(" ({shown}/{total})");
    let edit_badge = format!("[{}]", app.tr("/ edit"));
    let clear_badge = format!("[{}]", app.tr("Esc clear"));

    let left_used = left_prefix.width()
        + filter.width()
        + counts.width()
        + 1
        + edit_badge.width()
        + 1
        + clear_badge.width()
        + 1;
    let gap = usize::from(area.width).saturating_sub(left_used);

    let line = Line::from(vec![
        Span::styled(left_prefix, app.theme.dim()),
        Span::styled(filter, app.theme.emphasis()),
        Span::styled(counts, app.theme.dim()),
        Span::raw(" ".repeat(gap.max(1))),
        Span::styled(edit_badge, app.theme.info()),
        Span::raw(" "),
        Span::styled(clear_badge, app.theme.warn()),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

/// Highlight positive search keywords inside `text` without splitting UTF-8 characters.
#[must_use]
pub(crate) fn highlight_line(
    text: &str,
    keywords: &[String],
    base: Style,
    hi: Style,
) -> Line<'static> {
    let kws: Vec<String> = keywords
        .iter()
        .filter(|k| !k.is_empty())
        .map(|k| k.to_lowercase())
        .collect();
    if kws.is_empty() || text.is_empty() {
        return Line::from(Span::styled(text.to_owned(), base));
    }

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut plain_start = 0usize;
    let mut cursor = 0usize;
    while cursor < text.len() {
        let rest = &text[cursor..];
        let matched = kws.iter().filter_map(|kw| match_prefix_len(rest, kw)).max();
        if let Some(len) = matched {
            if plain_start < cursor {
                spans.push(Span::styled(text[plain_start..cursor].to_owned(), base));
            }
            spans.push(Span::styled(text[cursor..cursor + len].to_owned(), hi));
            cursor += len;
            plain_start = cursor;
        } else if let Some(ch) = rest.chars().next() {
            cursor += ch.len_utf8();
        } else {
            break;
        }
    }
    if plain_start < text.len() {
        spans.push(Span::styled(text[plain_start..].to_owned(), base));
    }
    Line::from(spans)
}

fn match_prefix_len(slice: &str, keyword_lower: &str) -> Option<usize> {
    let kw_chars = keyword_lower.chars().count();
    if kw_chars == 0 {
        return None;
    }
    let mut byte_end = 0usize;
    let mut taken = 0usize;
    for (off, ch) in slice.char_indices() {
        if taken == kw_chars {
            byte_end = off;
            break;
        }
        taken += 1;
        byte_end = off + ch.len_utf8();
    }
    if taken < kw_chars {
        return None;
    }
    let candidate = &slice[..byte_end];
    if candidate.is_ascii() && keyword_lower.is_ascii() {
        candidate
            .eq_ignore_ascii_case(keyword_lower)
            .then_some(byte_end)
    } else {
        (candidate.to_lowercase() == keyword_lower).then_some(byte_end)
    }
}

/// Draw a table with a page-specific gap between columns.
pub fn list_with_spacing(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    spec: ListSpec,
    spacing: u16,
) {
    let filter = app.active_filter();
    if spec.rows.is_empty() && filter.is_empty() {
        message(frame, area, app.theme, app.tr(&spec.empty));
        return;
    }
    // The filter is reported here rather than by each screen: a list that is
    // hiding rows without saying so looks like a list that lost them.
    let row_count = spec.rows.len();
    let pos_suffix = spec
        .state
        .selected()
        .filter(|&sel| row_count > 0 && sel < row_count)
        .map_or_else(String::new, |sel| format!("[{}/{row_count}] ", sel + 1));
    let title = if filter.is_empty() {
        format!("{}{pos_suffix}", spec.title)
    } else {
        format!(
            "{}{}· {}: {filter} ",
            spec.title,
            pos_suffix,
            app.tr("filter")
        )
    };
    let block = panel(Line::from(title), app.theme);
    let inner = block.inner(area);
    let has_filter_bar = !filter.is_empty() && inner.height >= 4;

    if has_filter_bar {
        frame.render_widget(block, area);
        let filter_rect = Rect::new(inner.x, inner.y, inner.width, 1);
        let body_rect = Rect::new(
            inner.x,
            inner.y.saturating_add(1),
            inner.width,
            inner.height.saturating_sub(1),
        );
        let (shown, total) = app.filter_counts();
        render_filter_bar(frame, filter_rect, app, shown, total);
        if spec.rows.is_empty() {
            let prompt = format!(
                "{}: \"{filter}\" — {}",
                app.tr("no matches for filter"),
                app.tr("press Esc to clear")
            );
            let paragraph = Paragraph::new(prompt)
                .style(app.theme.text())
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true });
            frame.render_widget(paragraph, body_rect.inner(Margin::new(1, 1)));
            return;
        }
        let table = TableWidget::new(spec.rows, spec.widths)
            .header(
                Row::new(spec.header.into_iter().map(|heading| app.tr(heading)))
                    .style(app.theme.header()),
            )
            .column_spacing(spacing)
            .row_highlight_style(app.theme.selection())
            .highlight_symbol("");
        let mut state = spec.state;
        frame.render_stateful_widget(table, body_rect, &mut state);
        return;
    }

    if spec.rows.is_empty() {
        message(frame, area, app.theme, app.tr(&spec.empty));
        return;
    }

    let table = TableWidget::new(spec.rows, spec.widths)
        .header(
            Row::new(spec.header.into_iter().map(|heading| app.tr(heading)))
                .style(app.theme.header()),
        )
        .block(block)
        .column_spacing(spacing)
        .row_highlight_style(app.theme.selection())
        .highlight_symbol("");
    let mut state = spec.state;
    frame.render_stateful_widget(table, area, &mut state);
}

/// A centred message, used for every empty state.
pub fn message(frame: &mut Frame<'_>, area: Rect, theme: Theme, text: &str) {
    let paragraph = Paragraph::new(text)
        .style(theme.muted())
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true })
        .block(empty_panel(theme));
    frame.render_widget(paragraph, area);
}

/// A pane of `label: value` rows, wrapped, with a title.
pub fn details(frame: &mut Frame<'_>, area: Rect, app: &App, title: &str, rows: &[(&str, String)]) {
    let styled: Vec<(&str, String, Option<Style>)> = rows
        .iter()
        .map(|(label, value)| (*label, value.clone(), None))
        .collect();
    styled_details(frame, area, app, title, &styled);
}

/// A pane of `label: value` rows with per-row value styling.
pub fn styled_details(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &App,
    title: &str,
    rows: &[(&str, String, Option<Style>)],
) {
    let theme = app.theme;
    let lines: Vec<Line<'static>> = rows
        .iter()
        .map(|(label, value, style)| {
            Line::from(vec![
                Span::styled(format!("{}: ", app.tr(label)), theme.dim()),
                Span::styled(value.clone(), style.unwrap_or_else(|| theme.text())),
            ])
        })
        .collect();
    let block = panel(format!(" {} ", app.tr(title.trim())), theme);
    let paragraph = Paragraph::new(Text::from(lines))
        .wrap(Wrap { trim: false })
        .block(block);
    frame.render_widget(paragraph, area);
}

/// The one-line core summary shown in the tab bar.
///
/// It belongs to the frame rather than to the dashboard: whether the core is
/// up changes what *every* other screen can do, so it has to be visible from
/// all of them.
#[must_use]
pub fn core_summary(app: &App) -> String {
    let mut parts = vec![crate::i18n::core_status(app.language(), &app.core)];
    if let Some(mode) = &app.core_mode {
        parts.push(format!("{}: {}", app.tr("mode"), app.tr(mode)));
    }
    if app.settings.core.tun_enabled == Some(true) {
        parts.push("TUN".to_owned());
    }
    if let Some(live) = &app.metrics.latest {
        parts.push(format!(
            "↓{}/s ↑{}/s",
            human_bytes(live.down_rate),
            human_bytes(live.up_rate)
        ));
    }
    if app.queued_tests() > 0 {
        parts.push(crate::i18n::message(
            app.language(),
            crate::i18n::Message::RunningTests(app.queued_tests()),
        ));
    }
    parts.join("  ")
}

/// The key hints that apply on the current screen.
///
/// The number shown is derived from the width, because a hint cut in half
/// tells the user less than not showing it at all.
#[must_use]
pub fn hints(app: &App, width: u16) -> Line<'static> {
    let limit = usize::from((width / 16).clamp(1, 8));
    let mut spans: Vec<Span<'static>> = Vec::new();
    for (key, action) in app.keymap.hint_bindings(app.screen, limit) {
        spans.push(Span::styled(format!(" {key} "), app.theme.key_hint()));
        spans.push(Span::styled(
            format!("{} ", crate::i18n::action_label(app.language(), action)),
            app.theme.key_label(),
        ));
    }
    Line::from(spans)
}

/// The status message, styled by how bad it is.
#[must_use]
pub fn status_line(app: &App, width: u16) -> Line<'static> {
    let Some(status) = app.current_status() else {
        return Line::default();
    };
    let (marker, style) = match status.kind {
        StatusKind::Info => ("i", app.theme.info()),
        StatusKind::Success => ("✓", app.theme.ok()),
        StatusKind::Warning => ("!", app.theme.warn()),
        StatusKind::Error => ("✗", app.theme.error()),
    };
    let text = app.format_status_text(&status.text);
    let marker_str = format!(" {marker} ");
    let marker_width = unicode_width::UnicodeWidthStr::width(marker_str.as_str());
    let text_width = unicode_width::UnicodeWidthStr::width(text.as_str());
    let available = usize::from(width).saturating_sub(marker_width);

    let hint_str = app.tr_key(crate::i18n::TextKey::StatusOverflowMore);
    let hint_width = unicode_width::UnicodeWidthStr::width(hint_str);

    if text_width > available && available > hint_width {
        let max_content_width = available.saturating_sub(hint_width);
        let mut truncated = String::new();
        let mut cur_w = 0;
        for ch in text.chars() {
            let ch_w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
            if cur_w + ch_w > max_content_width {
                break;
            }
            cur_w += ch_w;
            truncated.push(ch);
        }
        truncated.push_str(hint_str);
        Line::from(vec![
            Span::styled(marker_str, style),
            Span::styled(truncated, style),
        ])
    } else {
        Line::from(vec![
            Span::styled(marker_str, style),
            Span::styled(text, style),
        ])
    }
}

/// A rectangle of `width` by `height`, centred in `area` and never larger.
#[must_use]
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let horizontal = Layout::horizontal([Constraint::Length(width.min(area.width))])
        .flex(Flex::Center)
        .split(area);
    let vertical = Layout::vertical([Constraint::Length(height.min(area.height))])
        .flex(Flex::Center)
        .split(horizontal[0]);
    vertical[0]
}

/// Split an area into a list and its detail pane.
///
/// On a terminal too short for both, the list keeps everything: it is the part
/// the user navigates, and a detail pane without a list is unreadable.
#[must_use]
pub fn list_and_detail(area: Rect, detail_height: u16) -> (Rect, Rect) {
    let detail = if area.height > detail_height + 3 {
        detail_height
    } else {
        0
    };
    let chunks = Layout::vertical([Constraint::Min(0), Constraint::Length(detail)]).split(area);
    (chunks[0], chunks[1])
}

/// A latency reading, styled by how usable it is.
#[must_use]
pub fn delay_span(delay: Option<u16>, theme: Theme) -> Span<'static> {
    Span::styled(human_delay(delay), theme.delay(delay))
}
