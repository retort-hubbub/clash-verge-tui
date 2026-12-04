//! Streaming and AI availability checks, with queued batch progress.

use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::widgets::{Cell, Row};

use crate::app::App;
use crate::row::{TestResult, TestRow};
use crate::ui::widgets as w;

/// Draw the tests screen.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let (list_area, detail_area) = super::list_and_detail_for(area, crate::Screen::Tests);
    let rows: Vec<Row<'static>> = w::visible(&app.tests)
        .into_iter()
        .map(|check| row(check, app))
        .collect();
    let queued = app.queued_tests();
    let title = crate::i18n::message(app.language(), crate::i18n::Message::TestsTitle(queued));
    w::list(
        frame,
        list_area,
        app,
        w::ListSpec {
            state: w::state_of(&app.tests),
            title,
            header: vec!["check", "route", "result"],
            widths: vec![
                Constraint::Length(20),
                Constraint::Min(20),
                Constraint::Min(14),
            ],
            rows,
            empty: "no unlock checks are available".to_owned(),
        },
    );
    detail(frame, detail_area, app);
}

fn row(check: &TestRow, app: &App) -> Row<'static> {
    let theme = app.theme;
    let value = crate::i18n::test_result_text(app.language(), check.kind, &check.result);
    let style = match &check.result {
        TestResult::Pending => theme.dim(),
        TestResult::Running => theme.warn(),
        TestResult::Passed(_) => theme.ok(),
        TestResult::Failed(_) => theme.error(),
    };
    Row::new(vec![
        Cell::from(crate::i18n::test_kind_label(app.language(), check.kind).to_owned())
            .style(theme.text()),
        Cell::from(app.tr(&check.target).to_owned()).style(theme.dim()),
        Cell::from(value).style(style),
    ])
}

/// What the highlighted check does, and how to run it.
fn detail(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let mut rows: Vec<(&str, String)> = Vec::new();
    match app.tests.selected_item() {
        Some(test) => {
            rows.push((
                "check",
                crate::i18n::test_kind_label(app.language(), test.kind).to_owned(),
            ));
            rows.push(("target", app.tr(&test.target).to_owned()));
            rows.push(("what it does", app.tr(test.kind.description()).to_owned()));
            rows.push((
                "result",
                crate::i18n::test_result_text(app.language(), test.kind, &test.result),
            ));
        }
        None => rows.push((
            "hint",
            app.tr("Enter runs the highlighted check").to_owned(),
        )),
    }
    w::details(frame, area, app, " selected check ", &rows);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) fn render_to_string_for_test(app: &App) -> String {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    let mut terminal = Terminal::new(TestBackend::new(120, 32)).unwrap();
    terminal.draw(|frame| super::render(frame, app)).unwrap();
    let buf = terminal.backend().buffer();
    super::extract_buffer_text(
        buf,
        (0, 0),
        (
            buf.area.right().saturating_sub(1),
            buf.area.bottom().saturating_sub(1),
        ),
    )
}
