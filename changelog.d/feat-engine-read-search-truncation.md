### Features

* Engine contract v19: `search` returns `SearchOut { hits, truncated }` and `read` returns `ReadOut { text, truncated }`, so a partial answer (for example after a CoreGraphics stall) carries the same truncation the model does; recordings are bumped to contract 19
* An action's settle reports `deadline` when the caller's deadline ended it before the engine's 5 s cap (`capped`), and a wait reports the net change set from the model it started at to the one that met it

### Bug Fixes

* `find` and `read` print a `not read:` note and carry `truncated` in JSON when the engine returns a partial answer, and the post-action hard cap stays at 5 s when the caller's deadline is longer
* `scroll --until` retries only an empty search whose partial read cannot rule out a match; a hidden hit keeps scrolling, and a deadline error names the incomplete read that was observed instead of always blaming CoreGraphics
