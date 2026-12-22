use nosedive_core::{
    command::{Command, Lines, MAX_LINE},
    instant::InstantCommands,
};
use std::time::{Duration, Instant};
#[test]
fn every_verb_parses() {
    for cmd in [
        "move 0 12",
        "click #1",
        "double 23 30",
        "drag #2 80 400",
        "scroll 0 -4",
        r#"type #2 "Hello 🌍""#,
        "press ctrl+tab",
        "hold alt",
        "release alt",
        "wait 10",
        "inspect #3",
        "say hello",
        "done",
        "task open",
        "note remember",
        "open Visual Studio Code",
        "visit https://example.org/a?b=c",
        "point #1",
        "circle 9 20",
        "arrow 1 2 30 40",
        "highlight #2 #3",
        "clear",
    ] {
        assert_eq!(
            cmd.parse::<Command>().unwrap().verb(),
            cmd.split_whitespace().next().unwrap()
        );
    }
}
#[test]
fn dictated_commands_ignore_capitals_and_final_punctuation() {
    let mut input = InstantCommands::default();
    let now = Instant::now();
    for (spoken, plain) in [
        ("Aşağı kaydır.", "scroll 0 4"),
        ("Scroll down!", "scroll 0 4"),
        ("Click #3.", "click #3"),
        ("Point 320 180", "point 320 180"),
        ("Safari'yi aç.", "open Safari"),
        ("Type #1 Hello there.", "type #1 Hello there."),
    ] {
        assert_eq!(
            input.interpret(spoken, now),
            plain.parse::<Command>(),
            "{spoken}"
        );
    }
    for bad in [
        "",
        "Click",
        "Dance now",
        "Click #3 and send",
        "Scroll 0 999",
    ] {
        assert!(input.interpret(bad, now).is_err(), "{bad}");
    }
    // The wire grammar itself stays case-sensitive.
    assert!("Click #3".parse::<Command>().is_err());
}
#[test]
fn malformed_input_does_not_become_an_action() {
    for cmd in [
        "",
        "click",
        "double #0",
        "move 0 -1",
        "wait 10001",
        "click 0 0 1",
        "type #7",
        "scroll 121 0",
        "scroll 0 0",
        "clear extra",
        "press ctrl++w",
        "press ",
        "open ../app",
        "open a.exe",
        "visit https://example.com bad",
        "visit https://name:password@example.org",
        "visit http://example.org",
        "visit https:///path",
        "visit https://@host",
        "visit file:///anything",
        "visit javascript:alert(1)",
        "type \u{202e}spoof",
        "type x\npress enter",
        "type \u{1b}[31mred",
        "type \"unterminated",
        "execute rm",
    ] {
        assert!(cmd.parse::<Command>().is_err(), "{cmd}");
    }
}
#[test]
fn streaming_preserves_unicode_and_delivers_before_eof() {
    let mut lines = Lines::default();
    let mut seen = Vec::new();
    for b in "say şeker🍒\r\nclick #1\nclear".as_bytes() {
        lines
            .feed(&[*b], |c| {
                seen.push(c);
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(
        seen,
        vec!["say şeker🍒".parse().unwrap(), "click #1".parse().unwrap()]
    );
    lines
        .finish(|c| {
            seen.push(c);
            Ok(())
        })
        .unwrap();
    assert_eq!(seen.last(), Some(&Command::Clear));
    assert!(lines.feed(b"clear\n", |_| Ok(())).is_err());
}
#[test]
fn corrupt_or_oversized_stream_is_terminal() {
    for data in [
        vec![0xff, b'\n'],
        vec![b't'; MAX_LINE + 1],
        b"bad\nclear\n".to_vec(),
    ] {
        let mut lines = Lines::default();
        assert!(
            lines
                .feed(&data, |_| panic!("unexpected dispatch"))
                .is_err()
        );
        assert!(lines.finish(|_| Ok(())).is_err());
    }
    let mut lines = Lines::default();
    assert!(
        lines
            .feed(b"clear\nclick #2\n", |cmd| {
                assert_eq!(cmd, Command::Clear);
                Err("cancelled")
            })
            .is_err()
    );
}
#[test]
fn english_and_turkish_use_the_same_shortcuts() {
    let mut shortcuts = InstantCommands::default();
    let t = Instant::now();
    assert!(shortcuts.recognize("again", t).is_none());
    for (en, tr) in [
        ("next tab", "sonraki sekme"),
        ("new tab", "yeni sekme"),
        ("zoom in", "yakınlaştır"),
        ("open Safari", "Safari’yi aç"),
        ("scroll down", "aşağı kaydır"),
    ] {
        let a = shortcuts.recognize(en, t).unwrap();
        assert_eq!(Some(a), shortcuts.recognize(tr, t));
    }
    assert_eq!(
        shortcuts.recognize("biraz daha", t),
        Some(Command::Scroll(0, 2))
    );
    assert_eq!(shortcuts.recognize("again", t), Some(Command::Scroll(0, 2)));
    assert!(
        shortcuts
            .recognize("tekrar", t + Duration::from_secs(16))
            .is_none()
    );
    assert!(shortcuts.recognize("open Safari and send", t).is_none());
}
