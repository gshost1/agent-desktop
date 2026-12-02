### Features

* Action, wait, `do`, note, and error replies print deskref 2.0 text instead of JSON; errors print on stdout with pinned hints, candidate control tokens, and the picture the caller is missing.
* Action replies print receipts, settle lines, opened and closed surface records, capped deltas and full-view reasons with stable ref numbering.
* `do` stops at the first failed step, prints each step's reply in order, and reports `failed_step` and `steps_done` in `--json` error details.
