use super::menu_delivery::after_input;
use super::menu_open_gate::{MenuOpenStep, missing_submenu_is_leaf, next_step};
use super::menu_open_outcome::OpenOutcome;
use super::menu_open_state::MenuOpenState;
use super::menu_path_errors as errors;
use agent_desktop_core::{AdapterError, Deadline};
use std::time::{Duration, Instant};

pub(crate) const OPEN_POLL: Duration = Duration::from_millis(25);
pub(crate) const OPEN_WAIT: Duration = Duration::from_millis(1_500);

pub(crate) struct OpenTarget {
    pub(crate) menu_bar_item: bool,
    pub(crate) parent_index: usize,
}

/// Opens one menu level, resolving its menu element fresh on every poll because macOS can vend or
/// rebuild that element while the menu opens.
pub(crate) fn wait_for_open<T>(
    target: OpenTarget,
    deadline: Deadline,
    mut resolve_submenu: impl FnMut() -> Result<Option<T>, AdapterError>,
    mut read_state: impl FnMut(Option<&T>) -> Result<MenuOpenState, AdapterError>,
    mut press: impl FnMut() -> Result<bool, AdapterError>,
) -> Result<OpenOutcome, AdapterError> {
    let started = Instant::now();
    let mut pressed = false;
    loop {
        let menu = resolve_submenu().map_err(|error| after_input(error, pressed))?;
        if missing_submenu_is_leaf(target.menu_bar_item, pressed) && menu.is_none() {
            return Ok(OpenOutcome {
                readable: false,
                input_sent: pressed,
            });
        }
        let state = read_state(menu.as_ref()).map_err(|error| after_input(error, pressed))?;
        match next_step(
            state,
            menu.is_some(),
            pressed,
            open_wait_expired(started, deadline),
        ) {
            MenuOpenStep::ReadItems => {
                return Ok(OpenOutcome {
                    readable: true,
                    input_sent: pressed,
                });
            }
            MenuOpenStep::Press => {
                if !press()? {
                    return Ok(OpenOutcome {
                        readable: false,
                        input_sent: pressed,
                    });
                }
                pressed = true;
            }
            MenuOpenStep::Wait => pause(deadline).map_err(|error| after_input(error, pressed))?,
            MenuOpenStep::Refuse => {
                if started.elapsed() >= OPEN_WAIT {
                    return Err(errors::menu_open_timeout(target.parent_index, pressed));
                }
                return Err(after_input(deadline.timeout_error(), pressed));
            }
        }
    }
}

fn open_wait_expired(started: Instant, deadline: Deadline) -> bool {
    started.elapsed() >= OPEN_WAIT || deadline.remaining() <= OPEN_POLL
}

fn pause(deadline: Deadline) -> Result<(), AdapterError> {
    std::thread::sleep(deadline.remaining_slice(OPEN_POLL)?);
    Ok(())
}

#[cfg(test)]
#[path = "menu_open_wait_tests.rs"]
mod tests;
