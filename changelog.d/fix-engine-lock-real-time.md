### Testing

* LegacyEngine waits for a state-file lock on the real clock, so a lock briefly held by another process (a test forking a child) no longer times out at once under a frozen test clock; this fixes the intermittent `app_only_press_settles_on_the_selected_window_when_none_is_focused` failure
