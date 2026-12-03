use agent_desktop_core::commands::verbs::{
    scroll_direction::ScrollDirection, target_spec::TargetSpec, verb::Verb, wait_spec::WaitSpec,
};

use super::{parse, script};
use crate::cli_args::target;

fn command(words: &[&str]) -> Verb {
    let args = parse(words.iter().map(Into::into).collect()).unwrap();
    super::verb(args.command, &[][..]).unwrap()
}

fn spec(words: &[&str]) -> TargetSpec {
    target::parse(&words.iter().map(|word| (*word).into()).collect::<Vec<_>>()).unwrap()
}

#[test]
fn do_accepts_one_step_as_trailing_arguments() {
    let Verb::Do(steps) = command(&["do", "scroll", "e5"]) else {
        panic!("expected do");
    };
    assert_eq!(steps.len(), 1);
    assert!(
        matches!(&steps[0].verb, Verb::Scroll { direction: ScrollDirection::Into(target), .. } if target == &spec(&["e5"]))
    );

    let Verb::Do(steps) = command(&["do", "wait", "--text", "Ready"]) else {
        panic!("expected do");
    };
    assert!(matches!(&steps[0].verb, Verb::Wait(WaitSpec::Text(text)) if text == "Ready"));

    let Verb::Do(steps) = command(&["do", "fill", "e5", "-5"]) else {
        panic!("expected do");
    };
    assert!(matches!(&steps[0].verb, Verb::Fill { text, .. } if text == "-5"));
}

#[test]
fn do_without_steps_reads_stdin_and_keeps_global_flags_after_the_command() {
    let args = parse(
        ["do", "--json", "--timeout", "200"]
            .iter()
            .map(Into::into)
            .collect(),
    )
    .unwrap();
    assert!(args.json);
    assert_eq!(args.timeout, Some(200));
    let verb = super::verb(args.command, "note one\n".as_bytes()).unwrap();
    let Verb::Do(steps) = verb else {
        panic!("expected do");
    };
    assert_eq!(steps.len(), 1);
    assert!(matches!(&steps[0].verb, Verb::Note(Some(text)) if text == "one"));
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
