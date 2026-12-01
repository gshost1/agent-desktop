use agent_desktop_core::{
    RoleWord,
    commands::verbs::{
        qualifier::Qualifier, scroll_direction::ScrollDirection, target_spec::TargetSpec,
        verb::Verb, wait_spec::WaitSpec,
    },
};
use clap::{CommandFactory, Parser};

use super::{Cli, error_context, script, text_args};
use crate::cli_args::target;

fn command(words: &[&str]) -> Verb {
    let (verb, _) = error_context(words);
    let args = Cli::try_parse_from(std::iter::once("deskref".into()).chain(text_args(words, verb)))
        .unwrap();
    args.command.verb().unwrap()
}

fn spec(words: &[&str]) -> TargetSpec {
    target::parse(&words.iter().map(|word| (*word).into()).collect::<Vec<_>>()).unwrap()
}

#[test]
fn top_level_has_only_fourteen_verbs() {
    let root = Cli::command();
    let names = root
        .get_subcommands()
        .map(|command| command.get_name())
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "open", "snap", "click", "fill", "type", "select", "check", "uncheck", "press",
            "scroll", "find", "read", "wait", "do"
        ]
    );
    root.debug_assert();
}

#[test]
fn parses_global_and_view_flags() {
    let top = Cli::try_parse_from([
        "deskref",
        "--json",
        "--timeout",
        "200",
        "--session",
        "caller",
        "snap",
        "--app",
        "Editor",
    ])
    .unwrap();
    assert!(top.json);
    assert_eq!(top.timeout, Some(200));
    assert_eq!(top.session.as_deref(), Some("caller"));
    assert_eq!(top.app.as_deref(), Some("Editor"));
    assert!(matches!(
        command(&["open"]),
        Verb::Open {
            name: None,
            window: None
        }
    ));
    assert!(
        matches!(command(&["open", "Editor", "--window", "2"]), Verb::Open { name: Some(name), window: Some(2) } if name == "Editor")
    );
    let Verb::Snap(options) = command(&[
        "snap", "--root", "button", "Save", "nth", "2", "--window", "1", "--from", "3", "--to",
        "8", "--rows", "2-7", "--png", "shot.png",
    ]) else {
        panic!("expected snap");
    };
    assert_eq!(options.window, Some(1));
    assert_eq!(
        (options.from, options.to, options.rows),
        (Some(3), Some(8), Some((2, Some(7))))
    );
    assert_eq!(options.root, Some(spec(&["button", "Save", "nth", "2"])));
    assert_eq!(options.png.unwrap().to_str(), Some("shot.png"));
    assert!(
        matches!(command(&["snap", "--rows", "3-"]), Verb::Snap(options) if options.rows == Some((3, None)))
    );
}

#[test]
fn parses_target_forms_and_rejects_bad_qualifiers() {
    assert_eq!(spec(&["e5"]), TargetSpec::Ref("e5".into()));
    assert_eq!(spec(&["e1x"]), TargetSpec::Ref("e1x".into()));
    assert_eq!(
        spec(&["Save"]),
        TargetSpec::Name {
            name: "Save".into(),
            role: None,
            qualifier: None
        }
    );
    assert_eq!(
        spec(&["button", "Save"]),
        TargetSpec::Name {
            name: "Save".into(),
            role: Some(RoleWord::Button),
            qualifier: None
        }
    );
    assert_eq!(
        spec(&["Edit", "nth", "2"]),
        TargetSpec::Name {
            name: "Edit".into(),
            role: None,
            qualifier: Some(Qualifier::Nth(2))
        }
    );
    assert_eq!(
        spec(&["Edit", "in", "Row text"]),
        TargetSpec::Name {
            name: "Edit".into(),
            role: None,
            qualifier: Some(Qualifier::In("Row text".into()))
        }
    );
    assert_eq!(
        spec(&["link", "Reply", "after", "Message text"]),
        TargetSpec::Name {
            name: "Reply".into(),
            role: Some(RoleWord::Link),
            qualifier: Some(Qualifier::After("Message text".into()))
        }
    );
    assert_eq!(
        spec(&["menu", "File > Export > PDF"]),
        TargetSpec::Menu(["File", "Export", "PDF"].map(str::to_owned).to_vec())
    );
    for words in [
        vec!["Save", "nth"],
        vec!["Save", "nth", "0"],
        vec!["widget", "Save"],
        vec!["e1", "in", "X"],
        vec!["menu", "File > "],
    ] {
        let words: Vec<_> = words.into_iter().map(str::to_owned).collect();
        assert_eq!(target::parse(&words).unwrap_err().code, "usage");
    }
    for role in [
        "button",
        "link",
        "textbox",
        "checkbox",
        "radio",
        "switch",
        "select",
        "slider",
        "stepper",
        "tab",
        "menuitem",
        "disclosure",
        "row",
        "cell",
        "item",
    ] {
        assert!(target::role(role).is_ok(), "{role}");
    }
}

#[test]
fn parses_action_verbs_and_flags() {
    assert!(
        matches!(command(&["click", "e5", "--right", "--double"]), Verb::Click { target, right: true, double: true } if target == spec(&["e5"]))
    );
    assert!(
        matches!(command(&["fill", "textbox", "Title", "New title"]), Verb::Fill { target, text } if target == spec(&["textbox", "Title"]) && text == "New title")
    );
    assert!(
        matches!(command(&["type", "Text"]), Verb::Type { target: None, text } if text == "Text")
    );
    assert!(
        matches!(command(&["type", "e5", "Text"]), Verb::Type { target: Some(target), text } if target == spec(&["e5"]) && text == "Text")
    );
    assert!(
        matches!(command(&["select", "e5", "Very large"]), Verb::Select { target, option } if target == spec(&["e5"]) && option == "Very large")
    );
    assert!(matches!(command(&["check", "e5"]), Verb::Check(target) if target == spec(&["e5"])));
    assert!(
        matches!(command(&["uncheck", "row", "Item"]), Verb::Uncheck(target) if target == spec(&["row", "Item"]))
    );
    assert!(
        matches!(command(&["press", "cmd+s"]), Verb::Press { key, target: None } if key == "cmd+s")
    );
    assert!(
        matches!(command(&["press", "return", "e5"]), Verb::Press { key, target: Some(target) } if key == "return" && target == spec(&["e5"]))
    );
    assert!(
        matches!(command(&["scroll", "down", "--until", "Stop"]), Verb::Scroll { direction: ScrollDirection::Down, until: Some(text), to_end: false } if text == "Stop")
    );
    assert!(matches!(
        command(&["scroll", "up", "--to-end"]),
        Verb::Scroll {
            direction: ScrollDirection::Up,
            until: None,
            to_end: true
        }
    ));
    assert!(
        matches!(command(&["scroll", "e5"]), Verb::Scroll { direction: ScrollDirection::Into(target), .. } if target == spec(&["e5"]))
    );
    assert!(
        matches!(command(&["scroll", "down", "in", "Files"]), Verb::Scroll { direction: ScrollDirection::DownIn(label), .. } if label == "Files")
    );
    assert!(
        matches!(command(&["scroll", "up", "in", "Recent files", "--to-end"]), Verb::Scroll { direction: ScrollDirection::UpIn(label), to_end: true, .. } if label == "Recent files")
    );
}

#[test]
fn parses_hyphenated_options_keys_and_wait_scroll_values() {
    assert!(
        matches!(command(&["select", "e5", "-new"]), Verb::Select { option, .. } if option == "-new")
    );
    assert!(matches!(command(&["press", "-"]), Verb::Press { key, .. } if key == "-"));
    assert!(
        matches!(command(&["press", "-Home", "e5"]), Verb::Press { key, .. } if key == "-Home")
    );
    assert!(
        matches!(command(&["wait", "--text", "-ready"]), Verb::Wait(WaitSpec::Text(text)) if text == "-ready")
    );
    assert!(
        matches!(command(&["wait", "--gone", "-saving"]), Verb::Wait(WaitSpec::Gone(text)) if text == "-saving")
    );
    assert!(
        matches!(command(&["wait", "--window", "-dialog"]), Verb::Wait(WaitSpec::Window(text)) if text == "-dialog")
    );
    assert!(
        matches!(command(&["scroll", "down", "--until", "-stop"]), Verb::Scroll { until: Some(text), .. } if text == "-stop")
    );
}

#[test]
fn parses_find_read_wait_and_do() {
    assert!(
        matches!(command(&["find", "Some text", "--role", "cell"]), Verb::Find { text, role: Some(RoleWord::Cell) } if text == "Some text")
    );
    assert!(matches!(command(&["read"]), Verb::Read(None)));
    assert!(
        matches!(command(&["read", "e5"]), Verb::Read(Some(target)) if target == spec(&["e5"]))
    );
    assert!(
        matches!(command(&["wait", "--text", "Ready"]), Verb::Wait(WaitSpec::Text(text)) if text == "Ready")
    );
    assert!(
        matches!(command(&["wait", "--gone", "Saving"]), Verb::Wait(WaitSpec::Gone(text)) if text == "Saving")
    );
    assert!(
        matches!(command(&["wait", "--window", "Dialog"]), Verb::Wait(WaitSpec::Window(text)) if text == "Dialog")
    );
    assert!(
        matches!(command(&["wait", "--ref", "button", "Save", "--state", "enabled"]), Verb::Wait(WaitSpec::State { target, state }) if target == spec(&["button", "Save"]) && state == "enabled")
    );
    assert!(matches!(command(&["do"]), Verb::Do(steps) if steps.is_empty()));
    for words in [
        ["wait", "--ref", "e5"],
        ["wait", "--state", "enabled"],
        ["click", "--double", "--right"],
    ] {
        assert!(Cli::try_parse_from(std::iter::once("deskref").chain(words)).is_err());
    }
    assert!(
        Cli::try_parse_from(["deskref", "wait", "--text", "Ready", "--gone", "Saving"]).is_err()
    );
    assert!(
        Cli::try_parse_from(["deskref", "scroll", "down", "--until", "Stop", "--to-end"]).is_err()
    );
}

#[test]
fn script_handles_line_forms_comments_and_quoted_literals() {
    let source = r#"
    # comment
    open "Editor"
    snap
    click button "Save"
    fill e5 "--right"
    type ""
    select e5 "Very large"
    check e5
    uncheck e5
    press cmd+s
    scroll up
    find "text"
    read
    wait --text "Ready"
    note "keep \"this\""
    note --clear
    hover "e5"
    focus e5 --app "Other"
    drag button "from" to "to"
"#;
    let steps = script::parse(source).unwrap();
    let names: Vec<_> = steps.iter().map(|step| step.verb.name()).collect();
    assert_eq!(
        names,
        [
            "open", "snap", "click", "fill", "type", "select", "check", "uncheck", "press",
            "scroll", "find", "read", "wait", "note", "note", "hover", "focus", "drag"
        ]
    );
    assert_eq!(steps[0].line, 3);
    assert!(matches!(&steps[3].verb, Verb::Fill { text, .. } if text == "--right"));
    assert!(matches!(&steps[4].verb, Verb::Type { text, .. } if text.is_empty()));
    assert!(matches!(&steps[13].verb, Verb::Note(Some(text)) if text == "keep \"this\""));
    assert!(matches!(&steps[14].verb, Verb::Note(None)));
    assert!(matches!(&steps[15].verb, Verb::Hover(TargetSpec::Name { name, .. }) if name == "e5"));
    assert_eq!(steps[16].app.as_deref(), Some("Other"));
    assert!(matches!(&steps[17].verb, Verb::Drag { to, .. } if to == &spec(&["to"])));
}

#[test]
fn script_refuses_bad_lines_with_original_line_numbers() {
    for bad in [
        "click",
        "note",
        "do",
        "drag e1 e2",
        "fill e1 \"unterminated",
        "wait --state ready",
    ] {
        let error =
            script::parse(&format!("note 'first'\n\n# comment\n{bad}\nnote 'last'\n")).unwrap_err();
        assert_eq!(error.code, "usage");
        assert!(error.message.starts_with("line 4:"), "{}", error.message);
    }
}

#[test]
fn snap_accepts_all_with_an_explicit_row_range() {
    let Verb::Snap(options) = command(&["snap", "--all", "--rows", "4-6"]) else {
        panic!("expected snap");
    };
    assert!(options.all);
    assert_eq!(options.rows, Some((4, Some(6))));
}

#[test]
fn pointer_is_a_global_flag_even_after_typed_text() {
    for words in [
        ["type", "--pointer", "textbox", "Password", "secret"],
        ["type", "textbox", "Password", "secret", "--pointer"],
        ["fill", "--pointer", "textbox", "Password", "secret"],
        ["--pointer", "fill", "textbox", "Password", "secret"],
    ] {
        let (verb, _) = error_context(&words);
        let args =
            Cli::try_parse_from(std::iter::once("deskref".into()).chain(text_args(&words, verb)))
                .unwrap();
        assert!(args.pointer, "{words:?}");
        let typed = match args.command.verb().unwrap() {
            Verb::Type { text, .. } | Verb::Fill { text, .. } => text,
            other => panic!("{other:?}"),
        };
        assert_eq!(typed, "secret", "{words:?}");
    }
    let plain = Cli::try_parse_from(["deskref", "type", "secret"]).unwrap();
    assert!(!plain.pointer);
}

#[test]
fn a_do_step_scrolls_a_labelled_block_and_a_quoted_down_stays_a_control() {
    let steps =
        script::parse("scroll down in \"Recent files\"\nscroll \"down\" in \"Files\"\n").unwrap();
    assert!(
        matches!(&steps[0].verb, Verb::Scroll { direction: ScrollDirection::DownIn(label), .. } if label == "Recent files")
    );
    assert!(matches!(
        &steps[1].verb,
        Verb::Scroll {
            direction: ScrollDirection::Into(_),
            ..
        }
    ));
}
