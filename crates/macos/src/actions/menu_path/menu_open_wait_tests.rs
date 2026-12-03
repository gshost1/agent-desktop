use super::{OpenTarget, wait_for_open};
use crate::actions::menu_path::menu_open_state::MenuOpenState;
use agent_desktop_core::Deadline;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Menu(u32);

fn target(menu_bar_item: bool) -> OpenTarget {
    OpenTarget {
        menu_bar_item,
        parent_index: 0,
    }
}

#[test]
fn a_lazily_vended_menu_bar_menu_is_pressed_then_polled_until_complete() {
    let menus = RefCell::new(VecDeque::from([None, None, Some(Menu(7))]));
    let resolves = Cell::new(0);
    let presses = Cell::new(0);
    let opened = wait_for_open(
        target(true),
        Deadline::standard().unwrap(),
        || {
            resolves.set(resolves.get() + 1);
            Ok(menus.borrow_mut().pop_front().flatten())
        },
        |menu| {
            if menu.is_some() {
                Ok(MenuOpenState::Open)
            } else if presses.get() == 0 {
                Ok(MenuOpenState::Closed)
            } else {
                Ok(MenuOpenState::Unknown)
            }
        },
        || {
            presses.set(presses.get() + 1);
            Ok(true)
        },
    )
    .unwrap();

    assert!(opened.readable);
    assert!(opened.input_sent);
    assert_eq!(presses.get(), 1);
    assert_eq!(resolves.get(), 3);
}

#[test]
fn a_rebuilt_menu_element_is_resolved_fresh_between_polls() {
    let menus = RefCell::new(VecDeque::from([Some(Menu(3)), None, Some(Menu(4))]));
    let seen = RefCell::new(Vec::new());
    let presses = Cell::new(0);
    let opened = wait_for_open(
        target(false),
        Deadline::standard().unwrap(),
        || Ok(menus.borrow_mut().pop_front().flatten()),
        |menu| {
            seen.borrow_mut().push(menu.map(|menu| menu.0));
            Ok(match menu {
                Some(menu) if menu.0 == 4 => MenuOpenState::Open,
                Some(_) => MenuOpenState::Closed,
                None => MenuOpenState::Unknown,
            })
        },
        || {
            presses.set(presses.get() + 1);
            Ok(true)
        },
    )
    .unwrap();

    assert!(opened.readable);
    assert!(opened.input_sent);
    assert_eq!(presses.get(), 1);
    assert_eq!(seen.into_inner(), vec![Some(3), None, Some(4)]);
}

#[test]
fn a_nested_item_without_a_menu_element_is_not_pressed_as_a_guessed_submenu() {
    let opened = wait_for_open(
        target(false),
        Deadline::standard().unwrap(),
        || Ok(None::<Menu>),
        |_| panic!("a leaf has no menu state to read"),
        || panic!("a leaf must not be pressed"),
    )
    .unwrap();

    assert!(!opened.readable);
    assert!(!opened.input_sent);
}

#[test]
fn a_read_failure_after_the_open_press_is_delivery_uncertain() {
    let menus = Cell::new(0);
    let presses = Cell::new(0);
    let error = wait_for_open(
        target(true),
        Deadline::standard().unwrap(),
        || {
            menus.set(menus.get() + 1);
            if menus.get() == 1 {
                Ok(None::<Menu>)
            } else {
                Err(
                    agent_desktop_core::AdapterError::internal("menu read failed")
                        .with_disposition(agent_desktop_core::DeliverySemantics::not_delivered()),
                )
            }
        },
        |_| Ok(MenuOpenState::Closed),
        || {
            presses.set(presses.get() + 1);
            Ok(true)
        },
    )
    .unwrap_err();

    assert_eq!(presses.get(), 1);
    assert_eq!(
        error.disposition,
        agent_desktop_core::DeliverySemantics::uncertain()
    );
}

#[test]
fn a_read_failure_before_the_open_press_remains_not_delivered() {
    let error = wait_for_open(
        target(true),
        Deadline::standard().unwrap(),
        || {
            Err::<Option<Menu>, _>(
                agent_desktop_core::AdapterError::internal("menu read failed")
                    .with_disposition(agent_desktop_core::DeliverySemantics::not_delivered()),
            )
        },
        |_| Ok(MenuOpenState::Closed),
        || panic!("the read failure happens before any press"),
    )
    .unwrap_err();

    assert_eq!(
        error.disposition,
        agent_desktop_core::DeliverySemantics::not_delivered()
    );
}
