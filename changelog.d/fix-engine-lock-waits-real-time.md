### Testing

* File-lock and process-lease waits pause on the real clock through one shared helper, as the LegacyEngine state lock does, so a lock briefly held by another thread or process no longer times out at once under a frozen test clock
