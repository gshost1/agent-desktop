### Features

* Engine contract v19: `search` returns `SearchOut { hits, truncated }` and `read` returns `ReadOut { text, truncated }`, so a partial answer (for example after a CoreGraphics stall) carries the same truncation the model does; recordings are bumped to contract 19
* An action's settle reports `deadline` when the caller's deadline ended it before the engine's 5 s cap (`capped`), and a wait reports the net change set from the model it started at to the one that met it
