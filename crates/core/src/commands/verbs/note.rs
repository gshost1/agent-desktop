use crate::{MAX_NOTES, NoteReply, Reply, VerbError, view::render::literal};

use super::context::VerbContext;

pub fn execute(ctx: &mut VerbContext<'_>, note: Option<&str>) -> Result<Reply, VerbError> {
    let receipt = if let Some(note) = note {
        let dropped = (ctx.session.notes().len() >= MAX_NOTES)
            .then(|| ctx.session.notes().into_iter().next())
            .flatten();
        let count = ctx.session.add_note(note)?;
        let mut receipt = format!("ok note ({count} of {MAX_NOTES})");
        if let Some(dropped) = dropped {
            receipt.push_str(&format!(
                "; dropped {}",
                literal::quote(&literal::one_line(&dropped))
            ));
        }
        receipt
    } else {
        ctx.session.clear_notes();
        format!("ok note (0 of {MAX_NOTES})")
    };
    Ok(Reply::Note(NoteReply {
        receipt,
        notes: ctx.session.notes(),
    }))
}
