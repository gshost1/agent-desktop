### Bug Fixes

* LegacyEngine retries macOS accessibility surface timeouts when the read budget allows and returns the identified app when its first window is still pending.
* Targeted typing and key presses can suggest `--pointer` when the interaction policy denies focus fallback.

### Testing

* Set `DESKREF_ENGINE_TIMING=1` to log engine phase and retry durations and remaining deadlines to stderr during smoke runs.
