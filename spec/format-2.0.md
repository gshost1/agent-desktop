# deskref output format 2.0: desktop appendix

Status: 2.0 draft 8 (2026-12-01), core pinned. Owner: the deskref 2.0 surface lead. Changes go through the 2.0
orchestrator.

deskref prints the shared core of tabref's format spec, Part A of `spec/format-0.3.md` in gshost1/tabref, and this
appendix. The appendix plays the role tabref's Part B plays for the web: it fills the core's placeholders, says
what the desktop adds and lists the desktop's own codes. Where this file and Part A disagree, Part A wins and this
file is the defect.

Core pin: `gshost1/tabref spec/format-0.3.md @ 549ae9e6` (feat/mirror-0.3, PR #212 merged, DRAFT 22). Later core
changes arrive as separate tabref PRs and are re-pinned here. References below as §A<n> are to that file; `[C§n]`
points to `spec/engine-contract-2.0.md`.

Every example here is a golden (§D10). Until the view renderer lands they are hand-written; its goldens replace them
with output recorded from the R1 Mac captures. §D11 lists what the appendix pins that the binary does not do yet.

## D1. Placeholders and sessions

| Core placeholder | deskref |
|---|---|
| `{tool}` | `deskref` |
| `{see}` | `deskref snap` |
| `{find TEXT}` | `deskref find TEXT` |
| `{rows A-}` | `deskref snap --rows A-` |
| `{all}` | `deskref snap --all` (the view with no print budget) |
| `{full}` | `deskref read` (the full text of what was shortened) |
| `{scroll}` | `deskref scroll` |
| `{cap}` | `5s` |
| `{subject}` | `app` |
| tab, in §A2 and §A11 | app |
| version in `--json` (§A13) | `"2.0"` |

Sessions (for §A2): a deskref session is one session id under one state root (§D3.1); the id is `--session`, else
`DESKREF_SESSION`, else `default`. The core's "caller" is the session: cursors, the current app and notes are kept
per session. A session starts with the first command that uses its id and lasts until its folder
`<root>/sessions/<id>/` is removed; resident-process restarts and idle exits do not end it. A harness starts each
task with a fresh id or a fresh `DESKREF_HOME`, so the task's refs start at `e1`. Two agents that drive deskref at the same
time without their own ids share `default`: they share the current app, so `click "Save"` acts on whichever app the
other last used, they share ref numbering, notes and the session lock, and each one's deltas (§A2) are computed
against the other's last look. Each agent passes its own `--session` (or `DESKREF_SESSION`); the usage text says so
in one line.

Addressable (§A2): every control the engine reports is addressable on the desktop (contract §2), so every control
prints with a ref.

## D2. Usage text

`deskref` with no arguments prints exactly this text and exits 0. It is the only documentation the model reads.
Budget: at most 1,500 bytes (this text: 1,219 bytes, 354 Ouro tokens). agent-data-gen trains on it verbatim, so any
change bumps this spec's version. The binary's copy is `tests/golden-2.0/replay/usage.txt`.

```
deskref: use Mac apps through their accessibility tree. One command per step.
Start with `deskref open "App"`, then read the whole output.

Read
  deskref snap            the app's view: [e5 button Save], [e9 select Size = "M" options: S | M | L]
  deskref find TEXT       controls and text, off-screen ones too
  deskref read [T]        all text of a window, block or field
  deskref open            running apps and their windows

Act. T is a ref (e5) or what the view shows: "Save", button "Save", "Edit" nth 2,
"Edit" in "<row text>", "Reply" after "<text>", menu "File > Export > PDF".
  click T   fill T TEXT (replaces)   type [T] TEXT (adds)   select T OPTION
  check T   uncheck T   scroll down|up|T   press KEY [T] (cmd+s, return, escape)
Each action prints ok or an error, then what changed. A window, sheet or menu it
opened prints in full. Snap only if you need something the output did not show.

Also
  deskref open "App" [--window N]          start or bring forward an app or window
  deskref wait --text X | --gone X | --window X
  deskref do <<'EOF'                       known steps, one per line, stops at an error
  Quit an app: press cmd+q. stale_ref: the element is gone; use the view it printed.
```

`deskref help more` prints the rare flags (§D8). `deskref <verb> --help` prints that verb's flags.

## D3. Commands

Fourteen verbs. Global flags, on every verb and every `do` step: `--app A`, `--json`, `--timeout MS` (one budget for
the whole command, waiting for the session lock included), `--session ID`.

| Verb | Arguments | Reply (§A1) |
|---|---|---|
| `open` | `[APP] [--window N]` | no APP: the app list (§D6). APP: starts or brings it forward, then its view (as `snap`), or `window pending` (§D6) |
| `snap` | `[--window N] [--from N] [--to N] [--rows A-B] [--root T] [--all]` | view; `--from`/`--to` print only those body lines, `--rows` picks list or table rows (§A4), `--root T` prints control T and the items of its `held` block (contract v18), or control T alone when it holds nothing |
| `click` | `T [--double] [--right]` | action |
| `fill` | `T TEXT` | action; replaces the value |
| `type` | `[T] TEXT` | action; inserts at the caret, or in the current app's focused field without T (nothing is brought forward) |
| `select` | `T OPTION` | action |
| `check`, `uncheck` | `T` | action; on a `disclosure` or `row` they expand and collapse |
| `press` | `KEY [T]` | action; `KEY` is `cmd+s`, `shift+tab`, `return`, `escape`, ...; with no T the keys go to the current app's process, frontmost or not, and nothing is brought forward |
| `scroll` | `down\|up [T \| in "<label>"] [--until TEXT] [--to-end]`, or `T` | action; `down eN` scrolls the container that holds control eN (§A5), `in "<label>"` the block with that label, plain `down` the window's main area; `scroll T` alone brings control T into view |
| `find` | `TEXT [--role R]` | find (§A12) |
| `read` | `[T]` | text lines of the window, or of control T and the items of its `held` block (the usage text's "block or field"; blocks take no ref, §A2), escaped (§A4), with a footer (§A5) |
| `wait` | `--text X \| --gone X \| --window X \| --ref T --state S` | `ok wait …` (§A7.1), or `wait_timeout` (§A11); `--text`/`--gone` take text, `--ref` a target |
| `do` | `STEP` as arguments (one step, e.g. `deskref do scroll e5`), or steps on stdin one per line; steps are verb lines plus `note "TEXT"` / `note --clear` (§A10), `hover T`, `focus T`, `drag T to T2` | each step's reply in order; stops at the first error |

The current app: `--app A` when given, else the app of the last view printed to this caller, else the frontmost
app. A ref from another app fails `ref_other_app` (§D7).

Not in 2.0: tabref's `upload`, `js`, `connect`, `tabs`, `tab`; agent-desktop 1.6's other 47 commands.

### D3.0 The real pointer

deskref acts through accessibility actions and never moves the real pointer unless the command allows it. `hover`,
`drag`, and `click --double` / `click --right` on an element that offers no accessibility action for them need the
pointer: by default they fail before anything is sent, with
`error policy_denied: hover moves the real pointer` + `hint: add --pointer to let this command move it`; the JSON
error carries `"details": {"needs": "pointer"}` (`details.cause.needs` when a `do` step failed), and the hint keys on
that, never on the message. The global flag `--pointer` (or `DESKREF_POINTER=1`) allows it for that command only; the pointer is not put back
afterwards.

### D3.1 Names

The binary is `deskref` (no `agent-desktop` alias); its macOS helper is `deskref-macos-helper`. State lives under
`~/.deskref`, moved by `DESKREF_HOME`. Environment variables are `DESKREF_*` only: `DESKREF_SESSION` selects the
session when `--session` is not given.

## D4. View

```
app "TextEdit" window "deskref fixture.txt"
menubar: TextEdit · File · Edit · Format · View · Window · Help
toolbar:
  [e1 select Paragraph style = "Body"] [e2 select Font = "Helvetica"] [e3 button Bold] [e4 button Italic]
[e5 textbox Document = "deskref 2.0 fixture document. This file exists so the capture has a text view wi…" (focused)]
-- 3 lines, 233 chars, all shown
```

- **Header line 1:** `app "<name>" window "<title>"`; a window with no title prints `window (untitled)`. With more
  than one window, ` · window 1 of 3` follows. The header is not a body line (§A5 counts body lines).
- **Header line 2:** `menubar: ` and the top-level menu titles joined by ` · `, no refs, no Apple menu. An app with no
  menubar prints no line. Menu items are reached with a menu target (§D5); menubar titles never take refs.
- **Notes line** (§A10) follows the header.
- **Controls share a line** (§A3): consecutive controls of at most 40 printed characters each in one block print on
  one line up to 110 printed characters, indent included, separated by one space, whatever their role, so toolbars,
  button rows and menus stay compact. Text items join a line only in §A4's form-item runs (a run with a form
  control); prose keeps its own lines. A text item equal to the name of the
  control printed immediately before or after it in the same block does not print (§A4). Below, `e30` (45
  characters) and `e32` print alone, so `e31` does too; the `menu "Format"` line wraps before `e43` at 110. Header lines are not items and never share a line; a
  block line (`toolbar:`, `sheet "Save":`) takes its items only when all of them fit on it (§A4). Above, `toolbar:`
  and its items would be 112 characters, so they go on the next line.
- **Title echoes:** a text item in a window's or modal's own body whose text equals that window's or modal's title
  (trimmed) does not print; its header line already carries the title. The same text under another header prints.
- **Modal blocks** (§A4) print before the body. Kinds come from the window's `WindowKind` [C§3]: `sheet`, `alert`,
  `dialog`, `popover`, `menu`; an untitled one prints `<kind>:`. An alert's message prints as text items in its block (§A4).
  An open menu prints its items as `menuitem` controls in menu order, with no shortcut or submenu mark (the contract
  carries neither); a submenu item shows `(collapsed)`/`(expanded)`; separators print nothing.

```
sheet "Save":
  [e30 textbox Save As = "deskref fixture.txt"]
  [e31 textbox Tags]
  [e32 select Where = "Documents" options: Desktop | Documents | Downloads]
  [e33 select File Format = "Plain Text"] [e34 button Cancel] [e35 button Save]
```

```
menu "Format":
  [e40 menuitem Font (collapsed)] [e41 menuitem Bold] [e42 menuitem Show Ruler (checked)]
  [e43 menuitem Copy Style (disabled)]
```

- **Blocks** [C§3 `BlockKind`] print as §A4 prints them:

  | BlockKind | Prints as |
  |---|---|
  | `group` | `<label>:`; no label: no line of its own |
  | `list` | `list "<label>" N items:` / `N items:`, then `- ` lines |
  | `outline` | as `list`; each level of nesting indents its `- ` lines two more spaces |
  | `table` | `table "<label>" N rows: Col | Col` / `table N rows: Col | Col`, then rows |
  | `row` | one `- ` line inside a list or outline, one row inside a table |
  | `toolbar` | `toolbar "<label>":` / `toolbar:` |
  | `tab_group` | `tabs "<label>":` / `tabs:` |
  | `web_area` | `web "<label>":` / `web:` |
  | `menu` | a modal block, above |
  | `held` (contract v18, `owner`) | no line of its own and its label never prints; the owning control ends its line, and the held items print on the lines directly under it, indented two more spaces, sharing lines as the items of one block (§A4) |
  | `other(<word>)` | `<word> "<label>":` / `<word>:` |

- **Unloaded rows** (`Block.rows_below` [C§3]) print §A5's marker: by label, by the last addressable control printed
  inside the block, or with no command.
- **Engine truncation** (`AppModel.truncated` [C§3]) prints one line before the footer:
  `not read: part of the app past the engine budget (2,400 nodes read); deskref find <text> searches all of it`.
- **Desktop structural prefixes** (§A4): besides the core's, a line whose first characters come from the app and
  start like `app `, `menubar:`, `window `, `sheet `, `menu `, `popover `, `apps `, `opened ` or `closed ` prints
  with a `\` in front.
- **Secure fields:** a control in the `secure` state [C§3] prints `"••••••••"` or `""` (§A3); `secure` itself never
  prints, in text or as a state.
- **Line windows:** `snap --from A --to B` prints body lines A to B; the footer counts the lines printed and adds
  `cut: N lines; more: deskref snap --from <B+1>` when lines follow (`--from A` alone runs to the budget).
- **Print budget:** set from the R1 fixtures so that p50 ≤ 1,200 and p90 ≤ 4,000 Ouro tokens and every fixture prints
  at most half its 1.6 `--lines` tokens (contract §0). Dense tables also get a row budget (§A5 row cut markers).

### D4.1 Role words

The engine maps native roles to the core's role words (§A3); the view never prints a native role name.

| Word | Native elements |
|---|---|
| `button` | push, toolbar, menu and pop-down buttons |
| `link` | links; Part B's `-> address` form is web-only, so a link prints `[e7 link Next]` |
| `textbox` | text fields, text areas, search fields, secure fields |
| `checkbox`, `switch`, `radio` | check boxes, switches, radio buttons |
| `select` | pop-up buttons, combo boxes |
| `slider`, `stepper` | sliders, steppers; the value is the number |
| `tab` | tab buttons |
| `row`, `cell` | table and outline rows and cells that take input |
| `menuitem` | items of an open menu |
| `disclosure` | disclosure triangles not tied to a row |
| `item` | any other element that takes input |

## D5. Targets

The core grammar (§A14), block scrolling included (`scroll down in "<label>"`, exact label), plus:

- `menu "File > Export > PDF"`: a path from the menubar, for `click` only. Each segment matches the live menu's item
  titles exactly, then ignoring case, then ignoring a trailing `…`. Before anything is pressed, refusals name menu
  items by their path, never by ref (a closed menu's items have none):
  - missing: `error menu_path_not_found: no "Export" in menu "File"; it has: New, Open…, Save, Save As…, Close`;
  - disabled: `error element_disabled: menu item "File > Export" is disabled`;
  - two items with the title: `error locate_ambiguous: 2 items "Export" in menu "File"`.

  Another verb given a menu path fails `target_kind` (§D7).

## D6. App list

`deskref open` with no app:

```
apps (frontmost first):
  TextEdit: window 1 "deskref fixture.txt" (front), window 2 "Untitled"
  Finder: window 1 "Applications"
  Safari: no windows
```

An app whose windows could not be read prints `Mail: windows not read (app_unresponsive)`.

`open APP` that started the app or brought it forward but ran out of time reading its window prints that app's line,
`TextEdit: window pending; next: deskref snap` (JSON: the app list with `"window_pending": true`), and makes it the
current app: the open itself succeeded, so it is not a `timeout`. Any other refusal of that first read is the error.

## D7. Action replies and errors: desktop rows

Receipts (§A7.1), settle lines (§A7.2), delta lines (§A8), the cap (§A9) and full-view reasons (§A6) are the core's,
`no visible page change` and `page changed: full view` included, so a model trained on tabref reads the same cues.
The cap's summary line is `… 182 more changes (150 text, 30 added, 2 removed): deskref snap`. Outside the cap
(never counted, never cut) are §A9's lines, an `opened <kind>` block in full and a `closed <kind>` line included,
plus, on the desktop, `page changed: app quit`.

Desktop receipts, beside §A7.1's:

| Outcome | Receipt |
|---|---|
| `click --double`, `click --right` | `ok double-click [e12 row Report.pdf]`, `ok right-click [e12 row Report.pdf]` |
| `type` with no target | `ok type in [e3 textbox Search]` (the focused field); no focused field read back: `ok type` |
| Scroll readback [C§5 `Readback::Scroll`] | moved: `ok scroll down` / `ok scroll down: at end`; did not move: `ok scroll down: did not move` / `ok scroll down: did not move, at end` (no pixel count) |
| `NotDelivered` (effect already present) | `ok check [e8 checkbox Terms (checked)]; already so` |

Desktop records [C§4]:

| Record | Line |
|---|---|
| `WindowOpened`, `MenuOpened` | `opened <kind> "<label>":` (untitled: `opened <kind>:`) + the block in full (§A6) |
| `WindowClosed`, `MenuClosed` | `closed <kind> "<label>"`, kind and label from the model at the delta's start; without that model, `closed window` / `closed menu` |
| `WindowMeta` | `~ <kind> "<title>" now on screen` / `now off screen`; a kind change prints the new kind; past the cap it counts as `changed` (§A9) |
| `Title` | `~ title "Untitled" -> "report.txt"` |
| `Focus` to another control | `~ [e9 textbox Name (focused)]` (a States line, §A8); focus landing on the action's own target prints no line (the receipt shows it) |
| `Truncated` | the §D4 `not read:` line when the engine starts cutting; nothing when it stops |
| `Gone` | `page changed: full view`: the resident process restarted or its history passed the cap |
| The action quit its own app (e.g. `press cmd+q`) | after the receipt, `page changed: app quit` and no view; the current app falls back to the frontmost one, so the next `deskref snap` shows it (the desktop form of the core's `page changed: tab closed`) |
| The action closed the window the view showed, and the app has another | `closed window "<title>"`, then the app's current window in full under `page changed: full view` |
| The app could not be read after a delivered action | the core's `page changed: view unavailable` (receipt kept, cursor not moved) |

Desktop error codes, added to §A11's table. `usage` (surface) is a command line the CLI could not parse (exit 2);
`invalid_args` is the engine refusing well-formed arguments (exit 1).

| Code | Line(s) |
|---|---|
| `ref_other_app` (surface) | `error ref_other_app: e12 belongs to app "Finder", not "TextEdit"` + `hint: deskref open "Finder"` |
| `target_kind` (surface, §A11) | `error target_kind: fill takes a control, not a menu path` (`<verb> takes a control, not a menu path / a block`); with what the verb expects, as §A11: `error target_kind: select takes a select, not a button`; `check` and `uncheck` take a checkbox, switch, checkable menu item, `disclosure` or `row`: `error target_kind: check takes a checkbox, switch, menu item, disclosure or row, not a button`; a refusal while resolving `snap --root T` names `snap` (the core's `{see}`). The desktop prints no `; not checked:` suffix (§A7): the engine reports no coverage gaps |
| `menu_path_not_found` | `error menu_path_not_found: no "Export" in menu "File"; it has: New, Open…, Save, Save As…, Close` |
| `app_not_found` | `error app_not_found: no app named "Txt Edit"; running: TextEdit, Finder, Safari` |
| `window_not_found` | `error window_not_found: TextEdit has no window 3; it has 2` + `hint: deskref open "TextEdit"` |
| `perm_denied` | `error perm_denied: Accessibility is off for this terminal` + `hint: System Settings > Privacy & Security > Accessibility` |
| `app_unresponsive` | `error app_unresponsive: TextEdit did not answer in 5s` + `hint: deskref wait --window "<title>"` |
| `action_not_supported` | `error action_not_supported: [e9 item Preview] takes no expand` |
| `action_failed` | `error action_failed: TextEdit refused the press on [e3 button Bold]` |
| `timeout` | `error timeout: the time limit ran out while reading TextEdit` (a read, search or observe ran out; an action that ran out before sending is §A11's `deadline_before_send`). A busy session: `error timeout: another command of this session holds its lock` + `hint: another command of this session is still running; wait for it, or raise --timeout` |
| `wait_timeout` (surface, §A11) | `--text`: `error wait_timeout: "Saved" did not appear in 10s`; `--gone`: `error wait_timeout: "Saving…" was still shown after 10s`; `--window`: `error wait_timeout: no window "Export" appeared in 10s`; `--ref --state`: `error wait_timeout: [e5 button Save] was not enabled after 10s`; each + the delta since the wait began |
| `invalid_args` | `error invalid_args: <the engine's message>` |
| `policy_denied` | `error policy_denied: hover moves the real pointer` + `hint: add --pointer to let this command move it` (§D3.0); other policy refusals: `error policy_denied: <the engine's message>` |
| `platform_not_supported` | `error platform_not_supported: <verb> needs macOS` |
| `internal` | `error internal: <message>` |

## D8. Rare flags (`deskref help more`)

`open APP --window N`; `snap --window N`, `--root T`, `--from A --to B`, `--rows A-B`, `--all`, `--png FILE`
(screenshot); `click T --double`, `click T --right`; `scroll ... --until TEXT`, `--to-end`; `find TEXT --role R`;
`wait --ref T --state S`; `do` steps `hover T`, `focus T`, `drag T to T2`; global `--pointer` (§D3.0), `--app A`, `--json`,
`--timeout MS`, `--session ID` (or `DESKREF_SESSION`); and `deskref --stop-resident` (§D9).

## D9. Resident process control

One resident process per state root (`DESKREF_HOME`, default `~/.deskref`; with the default root that is one per
user, as contract §8 says), listening on `<root>/resident.sock`.
- It writes its pid to `<root>/resident.pid` once its socket is listening and removes both files when it exits.
- `SIGTERM` to that pid makes it drop every AXObserver, close the socket and exit within 1 s.
- `deskref --stop-resident` does that for the current root and waits for the exit: `ok stopped resident process`,
  or `ok no resident process` when none runs (exit 0 either way). It is not one of the 14 verbs.
- `DESKREF_RESIDENT=off` makes every command run in-process and never start one.
- Idle exit after 10 minutes without a command.

## D10. Goldens

As §A15, under `tests/golden-2.0/<name>.json` (a `Recording` of engine calls, the command line and session state)
and `<name>.txt` (expected stdout), replayed through `ReplayEngine` with no app. The required set is §A15's plus every
row of §D4, §D6 and §D7, from the R1 fixtures: TextEdit document and Save sheet, Finder /Applications, Calculator,
System Settings, Font Book, Activity Monitor, Safari window chrome, the fixture app, and, once captured, an open
menu, an alert and an Electron app.

## D11. Pinned here, not built yet

The binary on `feat/deskref-2` does not yet do these; each lands with the action-reply renderer or the resident
process: text for action replies (receipts, settle lines, deltas and the §A9 cap) and for errors (the §D7 texts,
`target_kind` and the menu-path refusals included; views, `find`, `read` and the app list already print as text),
`do STEP` as arguments, the role check before `select`, `check` and `uncheck` send (today a wrong kind ends in the
engine's refusal, such as `action_not_supported`, not `target_kind`), `scroll down|up eN`, `deskref --stop-resident`
and `DESKREF_RESIDENT`, the resident process itself, and a failed `do`'s `--json` details as §A11 pins them
(`failed_step`, `steps_done`; the binary sends `steps`, including the failed step).

## D12. Settled points

1. Codes: §A11's core codes for locate and element refusals; desktop codes only in §D7 (contract v17).
   `ref_other_tab` stays in the core for tabref; deskref prints `ref_other_app`.
2. Option and editability refusals print the core's `option_unavailable`, `option_ambiguous` and `not_editable`.
3. `verified` stays in `--json` only (Part C).
4. Block scrolling, its errors and the unloaded-rows marker are core (§A14, §A11, §A5), fed by `Target::Block`
   and `Block.rows_below`. Alerts are windows on the desktop (`WindowKind::Alert`), so no block kind is needed.
