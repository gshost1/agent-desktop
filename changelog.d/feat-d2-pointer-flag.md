### Features

* The global `--pointer` flag, or `DESKREF_POINTER=1`, lets one command move the real pointer (hover, drag, pointer-only clicks and focus fallbacks); without it those fail with `policy_denied` before anything is sent.
* A `policy_denied` refusal whose details say `"needs": "pointer"` carries the hint `add --pointer to let this command move it`.

### Bug Fixes

* `open APP` no longer reports a timeout when it started the app or brought it forward but ran out of time reading its window; it reports the app with `window pending` and makes it the current app.
