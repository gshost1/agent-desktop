### Bug Fixes

* LegacyEngine retries a window read that macOS reports as unstable, and answers a busy app with its window list marked truncated instead of an error.
* `open` waits for the app's first readable window within the command's deadline, and a name lookup right after launch reads the app again before reporting no match.
* An untargeted `press` goes to the app's focused window, and a press refused because focus cannot be confirmed reports `action_failed` with nothing sent instead of `stale_ref`.
* An untargeted `scroll` scrolls the focused window's main list, table or outline, and `wait --text` also matches control names, values and descriptions.
* `read` on a control includes what it holds, and search hits inside a held block name the control that holds them.
* LegacyEngine reports `policy_denied` with `details.needs` set to `pointer` when an action requires pointer input and the caller has disabled it.
* Engine state lives under `DESKREF_HOME` (absolute paths only, else `~/.deskref`) and old per-app state is pruned.

### Features

* Electron and Chromium apps that deskref did not launch get their renderer accessibility switched on, so their content is read.
* `LegacyEngine::with_pointer_input` lets a caller allow hover, drag and pointer-only clicks, which stay refused by default.
