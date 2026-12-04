use super::*;

// -- key routing --------------------------------------------------------

#[test]
fn a_quit_key_stops_the_application() {
    let mut a = app();
    assert!(!a.is_quit());
    assert_eq!(press(&mut a, KeyCode::Char('q')), vec![Effect::Quit]);
    assert!(a.is_quit());
}

#[test]
fn ctrl_c_quits_from_every_screen() {
    for screen in Screen::all() {
        let mut a = app();
        goto(&mut a, Screen::Home);
        a.screen = screen;
        let effects = a.on_event(Event::Key(KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL,
        )));
        assert_eq!(effects, vec![Effect::Quit], "{screen}");
    }
}

#[test]
fn an_overlay_takes_the_key_before_the_key_map_does() {
    let mut a = loaded();
    goto(&mut a, Screen::Profiles);
    assert_eq!(press(&mut a, KeyCode::Char('/')), Vec::new());
    // `q` types a `q` into the prompt instead of quitting.
    assert_eq!(typed(&mut a, "q"), Vec::new());
    assert!(!a.is_quit(), "a prompt must absorb `q`");
    assert_eq!(
        a.overlay,
        Some(Overlay::Prompt {
            label: "filter".to_owned(),
            kind: PromptKind::Search,
            value: "q".to_owned(),
            cursor: 1,
        })
    );
    // `Esc` closes it, and the key map is live again.
    assert_eq!(press(&mut a, KeyCode::Esc), Vec::new());
    assert!(a.overlay.is_none());
    assert_eq!(press(&mut a, KeyCode::Char('q')), vec![Effect::Quit]);
}

#[test]
fn a_confirmation_swallows_every_other_key() {
    let mut a = loaded();
    goto(&mut a, Screen::Profiles);
    press(&mut a, KeyCode::Char('d'));
    assert!(matches!(a.overlay, Some(Overlay::Confirm { .. })));
    // Neither `q` nor an unbound key may escape the question.
    assert_eq!(typed(&mut a, "qz"), Vec::new());
    assert!(!a.is_quit());
    assert!(matches!(a.overlay, Some(Overlay::Confirm { .. })));
}

#[test]
fn a_prompt_edits_at_the_caret_and_handles_multibyte_text() {
    let mut a = loaded();
    goto(&mut a, Screen::Profiles);
    press(&mut a, KeyCode::Char('/'));
    typed(&mut a, "東京");
    typed(&mut a, "x");
    assert_eq!(press(&mut a, KeyCode::Backspace), Vec::new());
    assert_eq!(press(&mut a, KeyCode::Left), Vec::new());
    typed(&mut a, "y");
    let Some(Overlay::Prompt { value, cursor, .. }) = &a.overlay else {
        panic!("the prompt should still be open");
    };
    assert_eq!(value, "東y京");
    assert_eq!(*cursor, 2, "the caret is counted in characters");
}

#[test]
fn a_prompt_can_be_cleared_and_home_and_end_move_the_caret() {
    let mut a = loaded();
    goto(&mut a, Screen::Profiles);
    press(&mut a, KeyCode::Char('/'));
    typed(&mut a, "abc");
    assert_eq!(press(&mut a, KeyCode::Home), Vec::new());
    let Some(Overlay::Prompt { cursor, .. }) = &a.overlay else {
        panic!("prompt");
    };
    assert_eq!(*cursor, 0);
    let _ = a.on_event(Event::Key(KeyEvent::new(
        KeyCode::Char('u'),
        KeyModifiers::CONTROL,
    )));
    let Some(Overlay::Prompt { value, cursor, .. }) = &a.overlay else {
        panic!("prompt");
    };
    assert!(value.is_empty());
    assert_eq!(*cursor, 0);
}

#[test]
fn preview_and_message_modals_copy_without_closing_and_respect_mouse_hit_zones() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

    let mut app = loaded();
    app.viewport = (100, 30);
    app.overlay = Some(Overlay::Preview {
        title: "rule test".to_owned(),
        lines: vec!["line one".to_owned(), "line two".to_owned()],
        scroll: 0,
    });

    assert_eq!(
        press(&mut app, KeyCode::Char('y')),
        vec![Effect::CopyText {
            text: "line one\nline two".to_owned(),
        }]
    );
    assert!(app.overlay_copied);
    assert!(matches!(app.overlay, Some(Overlay::Preview { .. })));

    // Scrolling resets overlay_copied; pressing 'c' copies again without closing.
    let _ = press(&mut app, KeyCode::Char('j'));
    assert_eq!(
        press(&mut app, KeyCode::Char('c')),
        vec![Effect::CopyText {
            text: "line one\nline two".to_owned(),
        }]
    );
    assert!(app.overlay.is_some());

    // Clicking inside body does NOT close the modal.
    let _ = app.on_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 50,
        row: 15,
        modifiers: KeyModifiers::NONE,
    }));
    assert!(app.overlay.is_some(), "body click must keep modal open");

    // Clicking outside closes the modal.
    let _ = app.on_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 0,
        row: 0,
        modifiers: KeyModifiers::NONE,
    }));
    assert!(app.overlay.is_none());
    assert!(!app.overlay_copied);

    // Message modal also copies title + body cleanly on Ctrl+Y without dismissing.
    app.overlay = Some(Overlay::Message {
        title: "error".to_owned(),
        text: "permission denied".to_owned(),
        kind: StatusKind::Error,
        scroll: 0,
    });
    let eff = app.on_event(Event::Key(KeyEvent::new(
        KeyCode::Char('y'),
        KeyModifiers::CONTROL,
    )));
    assert_eq!(
        eff,
        vec![Effect::CopyText {
            text: "error\n\npermission denied".to_owned(),
        }]
    );
    assert!(app.overlay_copied);
    assert!(app.overlay.is_some());
}

#[test]
fn direct_copy_across_screens_never_opens_a_preview_popup() {
    let mut app = loaded();
    goto(&mut app, Screen::Home);
    let eff = app.on_event(Event::Key(KeyEvent::new(
        KeyCode::Char('y'),
        KeyModifiers::CONTROL,
    )));
    assert!(matches!(eff.as_slice(), [Effect::CopyText { .. }]));
    assert!(app.overlay.is_none());

    goto(&mut app, Screen::Logs);
    let _ = app.on_event(Event::Data(Data::Log(LogRow {
        at: "10:00:00".to_owned(),
        level: "info".to_owned(),
        message: "started core".to_owned(),
    })));
    let eff = app.on_event(Event::Key(KeyEvent::new(
        KeyCode::Char('y'),
        KeyModifiers::CONTROL,
    )));
    assert_eq!(
        eff,
        vec![Effect::CopyText {
            text: "10:00:00 info started core".to_owned(),
        }]
    );
    assert!(app.overlay.is_none());
}
