use crate::{MAX_NOTES, NoteReply, Reply, VerbError};

use super::context::VerbContext;

pub fn execute(ctx: &mut VerbContext<'_>, note: Option<&str>) -> Result<Reply, VerbError> {
    let receipt = if let Some(note) = note {
        let count = ctx.session.add_note(note)?;
        format!("ok note ({count} of {MAX_NOTES})")
    } else {
        ctx.session.clear_notes();
        format!("ok note (0 of {MAX_NOTES})")
    };
    Ok(Reply::Note(NoteReply {
        receipt,
        notes: ctx.session.notes(),
    }))
}
