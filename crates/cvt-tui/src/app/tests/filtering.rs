use super::*;

// -- filtering ----------------------------------------------------------

#[test]
fn the_search_prompt_filters_as_it_is_typed_and_esc_clears_it() {
    let mut a = loaded();
    goto(&mut a, Screen::Proxies);
    a.expanded.push("PROXY".to_owned());
    let _ = a.on_event(Event::Data(Data::Nodes(vec![
        node("PROXY", None, true, None),
        node("JP 01", Some("PROXY"), false, Some(20)),
        node("US 01", Some("PROXY"), false, Some(300)),
    ])));
    assert_eq!(press(&mut a, KeyCode::Char('/')), Vec::new());
    typed(&mut a, "jp");
    assert_eq!(a.nodes.len(), 1, "typing narrows the list immediately");
    assert_eq!(a.nodes.selected_item().unwrap().name, "JP 01");
    assert_eq!(press(&mut a, KeyCode::Esc), Vec::new());
    assert_eq!(a.nodes.len(), 3, "Esc restores the full list");
    assert_eq!(a.nodes.filter(), "");
}

#[test]
fn search_next_walks_the_matches_and_wraps() {
    let mut a = app();
    let _ = a.on_event(Event::Data(Data::Nodes(vec![
        node("alpha", None, false, None),
        node("beta", None, false, None),
        node("bravo", None, false, None),
    ])));
    goto(&mut a, Screen::Proxies);
    a.nodes.set_filter("b");
    assert_eq!(a.nodes.len(), 2);
    a.nodes.select_first();
    assert_eq!(press(&mut a, KeyCode::Char('n')), Vec::new());
    assert_eq!(a.nodes.selected_item().unwrap().name, "bravo");
    assert_eq!(press(&mut a, KeyCode::Char('n')), Vec::new());
    assert_eq!(
        a.nodes.selected_item().unwrap().name,
        "beta",
        "search next wraps around"
    );
}

#[test]
fn escape_without_a_filter_dismisses_the_footer() {
    let mut a = loaded();
    goto(&mut a, Screen::Rules);
    let _ = a.on_event(Event::Failed("a useful error".to_owned()));
    assert_eq!(press(&mut a, KeyCode::Esc), Vec::new());
    assert!(a.current_status().is_none());
    assert_eq!(a.last_status().unwrap().text, "a useful error");
}

#[test]
fn connections_and_logs_support_multi_keyword_negation_and_field_prefixes() {
    let mut app = loaded();
    goto(&mut app, Screen::Connections);
    let _ = app.on_event(Event::Data(Data::Connections(vec![
        ConnectionRow {
            id: "1".to_owned(),
            destination: "api.github.com:443".to_owned(),
            network: "tcp".to_owned(),
            process: "firefox".to_owned(),
            rule: "DomainSuffix,github.com".to_owned(),
            chain: "PROXY > JP".to_owned(),
            upload: 100,
            download: 200,
            started: "12:00:00".to_owned(),
        },
        ConnectionRow {
            id: "2".to_owned(),
            destination: "quic.googlevideo.com:443".to_owned(),
            network: "udp".to_owned(),
            process: "chrome".to_owned(),
            rule: "RuleSet,youtube".to_owned(),
            chain: "PROXY > US".to_owned(),
            upload: 100,
            download: 200,
            started: "12:00:01".to_owned(),
        },
    ])));

    let _ = press(&mut app, KeyCode::Char('/'));
    assert!(matches!(
        app.overlay,
        Some(Overlay::Prompt {
            kind: PromptKind::Search,
            ..
        })
    ));
    typed(&mut app, "host:github proc:fire -udp");
    let _ = press(&mut app, KeyCode::Enter);
    assert_eq!(app.connections.len(), 1);
    assert_eq!(
        app.connections.selected_item().map(|c| c.id.as_str()),
        Some("1")
    );

    goto(&mut app, Screen::Logs);
    let _ = app.on_event(Event::Data(Data::Log(LogRow {
        at: "12:00:00".to_owned(),
        level: "warning".to_owned(),
        message: "dns timeout for example.com".to_owned(),
    })));
    let _ = app.on_event(Event::Data(Data::Log(LogRow {
        at: "12:00:01".to_owned(),
        level: "info".to_owned(),
        message: "connected to example.com".to_owned(),
    })));
    app.logs.set_filter("level:warn -connected");
    assert_eq!(app.logs.filtered().len(), 1);
    assert!(app.logs.filtered()[0].message.contains("dns timeout"));
}

#[test]
fn clicking_inline_filter_bar_edits_or_clears_filter() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let mut app = loaded();
    app.viewport = (100, 30);
    goto(&mut app, Screen::Connections);
    let _ = app.on_event(Event::Data(Data::Connections(vec![ConnectionRow {
        id: "1".to_owned(),
        destination: "example.com:443".to_owned(),
        network: "tcp".to_owned(),
        process: "curl".to_owned(),
        rule: "MATCH".to_owned(),
        chain: "DIRECT".to_owned(),
        upload: 10,
        download: 20,
        started: "12:00:00".to_owned(),
    }])));
    app.connections.set_filter("nomatch");
    assert_eq!(app.connections.len(), 0);

    let area = crate::ui::widgets::filter_bar_area(&app).expect("filter bar visible");
    // Click near the left of the filter bar to edit.
    let _ = app.on_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.x + 2,
        row: area.y,
        modifiers: KeyModifiers::NONE,
    }));
    assert!(matches!(
        app.overlay,
        Some(Overlay::Prompt {
            kind: PromptKind::Search,
            ..
        })
    ));
    let _ = press(&mut app, KeyCode::Enter);

    // Click the right edge `[Esc clear]` badge to clear the filter.
    let _ = app.on_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: area.right().saturating_sub(2),
        row: area.y,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(app.connections.filter(), "");
    assert_eq!(app.connections.len(), 1);
}
