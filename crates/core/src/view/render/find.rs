use std::fmt::Write;

use crate::{AppId, AppModel, BlockKind, RefNumber, SearchHit, SessionState};

use super::{
    index::Index,
    literal,
    numbers::{owner, remember},
    token,
};

const HIT_LIMIT: usize = 20;

pub(crate) fn render(
    search: &str,
    app: &AppId,
    hits: &[SearchHit],
    model: Option<&AppModel>,
    session: &mut dyn SessionState,
) -> (String, Vec<Option<RefNumber>>) {
    let query = literal::quote(&literal::one_line(search));
    if hits.is_empty() {
        return (format!("no match for {query}\n"), Vec::new());
    }
    let mut out = format!("{} for {query}", literal::count(hits.len(), "match"));
    let hidden = hits.iter().filter(|hit| !hit.visible).count();
    if hidden > 0 {
        let _ = write!(out, " ({hidden} hidden)");
    }
    out.push('\n');
    let index = model.map(Index::new);
    let mut refs = Vec::with_capacity(hits.len().min(HIT_LIMIT));
    for hit in hits.iter().take(HIT_LIMIT) {
        out.push_str("- ");
        let path: Vec<_> = hit
            .path
            .iter()
            .filter_map(|id| {
                let block = index.as_ref()?.blocks.get(id)?;
                if matches!(block.kind, BlockKind::Held { .. }) {
                    return None;
                }
                block.label.as_deref().map(literal::label)
            })
            .filter(|label| !label.is_empty())
            .collect();
        if !path.is_empty() {
            let _ = write!(out, "{} | ", path.join(" > "));
        }
        let mut number = None;
        if let Some(control) = hit.id.and_then(|id| index.as_ref()?.controls.get(&id)) {
            number = (hit.visible && control.state.visible)
                .then(|| session.number(&owner(app, control.id)));
            if let Some(number) = number {
                remember(session, number, control);
            }
            out.push_str(&token::control(control, number));
        } else {
            out.push_str(&literal::brackets(&literal::one_line(&hit.text)));
        }
        if !hit.visible {
            if let Some(expander) = hit
                .expander
                .and_then(|id| index.as_ref()?.controls.get(&id))
                .filter(|control| control.state.visible)
            {
                let new_number = session.number(&owner(app, expander.id));
                remember(session, new_number, expander);
                number = Some(new_number);
                let _ = write!(
                    out,
                    " (hidden; expand {})",
                    token::control(expander, number)
                );
            } else {
                out.push_str(" (hidden)");
            }
        }
        refs.push(number);
        out.push('\n');
    }
    if hits.len() > HIT_LIMIT {
        let remainder = hits.len() - HIT_LIMIT;
        let noun = if remainder == 1 { "match" } else { "matches" };
        let _ = writeln!(
            out,
            "… {remainder} more {noun}: deskref find \"<longer text>\""
        );
    }
    (out, refs)
}
