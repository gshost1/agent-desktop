use std::fmt::Write;

use crate::AppWindows;

use super::literal;

pub(crate) fn render(apps: &[AppWindows]) -> String {
    if let [app] = apps
        && app.window_pending
    {
        return format!(
            "{}: window pending; next: deskref snap\n",
            literal::label(&app.app.name)
        );
    }
    let mut out = String::from("apps (frontmost first):\n");
    for app in apps {
        let _ = write!(out, "  {}: ", literal::label(&app.app.name));
        match &app.windows {
            None => {
                let code = app
                    .error
                    .as_ref()
                    .and_then(|error| error["code"].as_str())
                    .unwrap_or("internal");
                let _ = write!(out, "windows not read ({code})");
            }
            Some(windows) if windows.is_empty() => out.push_str("no windows"),
            Some(windows) => {
                for (index, window) in windows.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    let title = literal::plain_label(&window.title);
                    let title = if title.is_empty() {
                        "(untitled)".into()
                    } else {
                        literal::quote(&title)
                    };
                    let _ = write!(out, "window {} {title}", index + 1);
                    if window.focused {
                        out.push_str(" (front)");
                    }
                }
            }
        }
        out.push('\n');
    }
    out
}
