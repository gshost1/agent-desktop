### Bug Fixes

* Action and settle window reads reserve enough of the caller's deadline for verification and state persistence, and non-menu actions no longer spend that budget reading the menubar.
* Ref-targeted actions on platforms with live element tokens resolve the saved token directly instead of re-reading the whole window before delivery.
* Action deadlines are split across target lookup, delivery, settle polling, and the final read so slow windows cannot consume the whole operation before input is sent.
* Actions that run out of time before input is sent now report `deadline_before_send` instead of the read-only `timeout` code.
* Multi-step snap and type commands reserve part of the caller's deadline for their later locate, screenshot, or action call.
* A snap root lookup that starts late now intersects its budget with the protected screenshot reserve.
* Renderer accessibility activation no longer depends on whether an action needs the menubar.
* Drag actions refresh their endpoints before delivery so moved controls cannot use stale screen coordinates.
* Wait and read refreshes still observe newly opened menus while action-only reads skip the menubar.
* A completed read after an action that started from a truncated model marks the change set as overflow instead of presenting unread pre-existing nodes as action-caused additions.
* Locator and block actions never treat a match in a truncated window read as unique; incomplete evidence fails before input instead of delivering to a possible duplicate.
* Ref entries captured from a window now survive later incomplete reads of that window and are evicted only after a complete read proves their elements absent.
* Tokened refs preserved beyond an incomplete window read now act through strict adapter resolution instead of failing stale only because the latest model is truncated.
* Truncated models no longer prove a wait target gone, prove a locator unique for waits or drag destinations, or stale a read scope; those cases remain unknown or fail before input.
