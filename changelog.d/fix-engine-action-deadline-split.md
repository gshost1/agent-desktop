### Bug Fixes

* Action and settle window reads reserve enough of the caller's deadline for verification and state persistence, and non-menu actions no longer spend that budget reading the menubar.
* Ref-targeted actions on platforms with live element tokens resolve the saved token directly instead of re-reading the whole window before delivery.
* Action deadlines are split across target lookup, delivery, settle polling, and the final read so slow windows cannot consume the whole operation before input is sent.
* Actions that run out of time before input is sent now report `deadline_before_send` instead of the read-only `timeout` code.
* Multi-step snap and type commands reserve part of the caller's deadline for their later locate, screenshot, or action call.
* A snap root lookup that starts late now intersects its budget with the protected screenshot reserve.
* Renderer accessibility activation no longer depends on whether an action needs the menubar.
* Drag actions refresh their endpoints before delivery so moved controls cannot use stale screen coordinates.
* Settle reads skip unread list and table rows when the acted target is outside them.
* Browser row containers use the same settle row-reading classification as lists, tables, and outlines.
* Settle polls that skip list and table rows stay ephemeral, and a forced row-complete final read reports the action's real row changes exactly.
* Wait and read refreshes still observe newly opened menus while action-only reads skip the menubar.
* Settle final reads that leave rows unread keep those rows unknown, and a failed final read preserves the last committed post-action model with overflow instead of discarding it.
