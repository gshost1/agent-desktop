### Bug Fixes

* Action and settle window reads reserve enough of the caller's deadline for verification and state persistence, and non-menu actions no longer spend that budget reading the menubar.
* Ref-targeted actions on platforms with live element tokens resolve the saved token directly instead of re-reading the whole window before delivery.
