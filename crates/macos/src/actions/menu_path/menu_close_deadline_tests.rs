use super::close_deadline;
use agent_desktop_core::{CommandContext, Deadline};
use std::time::Duration;

#[test]
fn menu_close_keeps_its_own_budget_after_the_command_deadline_expires() {
    let inherited = Deadline::after(0).unwrap();
    let context = CommandContext::default().with_inherited_deadline(inherited);
    let _scope = context.command_scope("menu-close-test").unwrap();

    let cleanup = close_deadline().unwrap();

    assert!(!cleanup.is_expired());
    assert!(cleanup.remaining() > Duration::from_millis(200));
}
