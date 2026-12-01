# deskref output format 2.0: desktop appendix

Status: DRAFT 2 (2026-12-01). Owner: the deskref 2.0 surface lead. Changes go through the 2.0 orchestrator.

deskref prints the shared core of tabref's format spec, Part A of `spec/format-0.3.md` in gshost1/tabref, and this
appendix. The appendix plays the role tabref's Part B plays for the web: it says only what the desktop adds,
fills the core's placeholders and lists the desktop's own codes. Where this file and Part A disagree, Part A wins
and this file is the defect.

Core pin (draft): `gshost1/tabref spec/format-0.3.md @ 71ff568d0` (PR #136); re-pinned to the merged commit when #136 merges.
References below as §A<n> are to that file.

Every example here is a golden (§D9). Until the R1 Mac capture lands, examples are hand-written; R1 replaces them
with recorded ones.

## D1. Placeholders

| Core placeholder | deskref |
|---|---|
| `{tool}` | `deskref` |
| `{see}` | `deskref snap` |
| `{find <text>}` | `deskref find <text>` |
| `{rows N-}` | `deskref snap --rows N-` |
| `{cap}` (§A7.2) | `5s` |
| {subject} (§A6) | the app |
| tab, in §A2 and §A11 | app |
| version in `--json` (§A13) | `"2.0"` |

## D2. Usage text

`deskref` with no arguments prints exactly this text and exits 0. It is the only documentation the model reads.
Budget: at most 1,500 bytes (this text: 1,219 bytes, 354 Ouro tokens). agent-data-gen trains on it verbatim, so any
change bumps this spec's version.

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

Fourteen verbs. All but `open` keep tabref's meaning and reply shapes (§A1, §A7).

| Verb | Arguments | Reply |
|---|---|---|
| `open` | `[APP] [--window N]` | no APP: the app list (§D6). APP: starts or brings it forward, then its view |
| `snap` | `[--app A] [--window N] [--from N] [--to N] [--rows N-M] [--root T]` | view |
| `click` | `T [--double] [--right]` | action |
| `fill` | `T TEXT` | action; replaces the value |
| `type` | `[T] TEXT` | action; inserts at the caret, or in the focused field without T |
| `select` | `T OPTION` | action |
| `check`, `uncheck` | `T` | action; on a disclosure or outline row they expand and collapse |
| `press` | `KEY [T]` | action; `KEY` is `cmd+s`, `shift+tab`, `return`, `escape`, ... |
| `scroll` | `down\|up\|T [--until TEXT] [--to-end]` | action |
| `find` | `TEXT [--role R]` | find (§A12) |
| `read` | `[T]` | plain text of the window, block or element |
| `wait` | `--text X \| --gone X \| --window X \| --ref T --state S` | `ok wait …`, or `wait_timeout` (§A11) |
| `do` | heredoc on stdin; also the `note` step (§A10) | each step's reply in order; stops at the first error |

The current app: `--app A` when given, else the app of the last view printed to this caller, else the frontmost
app. A ref from another app fails `ref_other_app` (§D7).

Not in 2.0: tabref's `upload`, `js`, `connect`, `tabs`, `tab`; agent-desktop 1.6's other 47 commands.

### D3.1 Names

The binary is `deskref` (no `agent-desktop` alias); its macOS helper is `deskref-macos-helper`. State lives under
`~/.deskref`, moved by `DESKREF_HOME`; the resident process's socket sits there. Environment variables are
`DESKREF_*` only, with no `AGENT_DESKTOP_*` aliases: `DESKREF_SESSION` selects the session when `--session` is not
given (contract v11).

## D4. View

```
app "TextEdit" window "deskref fixture.txt"
menubar: TextEdit File Edit Format View Window Help
toolbar: [e1 select Paragraph style = "Body"] [e2 select Font = "Helvetica"] [e3 button Bold] [e4 button Italic]
[e5 textbox Document = "deskref 2.0 fixture document. This file exists so the capture has a text view with…" (focused)]
-- 2 lines, 247 chars, all shown
```

- **Header line 1:** `app "<name>" window "<title>"`; a window with no title prints `window (untitled)`. With more
  than one window, ` · window 1 of 3` follows.
- **Header line 2:** `menubar: ` and the top-level menu titles, space separated, no refs, no Apple menu. An app with
  no menubar prints no line. Menu items are reached with a menu target (§D5).
- **Notes line** (§A10) follows the header.
- **Modal blocks** (§A4) print before the body. Desktop kinds: `sheet`, `alert`, `dialog`, `popover`, `menu`. An
  alert's message prints as text lines in its block. An open menu prints one item per control in menu order:
  `[e40 menuitem Font >]` has a submenu, `[e41 menuitem Bold (cmd+b)]` shows its shortcut in `press` syntax,
  `[e42 menuitem Show Ruler (checked)]`. Separators print nothing.

```
sheet "Save":
  [e30 textbox Save As = "deskref fixture.txt"] [e31 textbox Tags]
  [e32 select Where = "Documents" options: Desktop | Documents | Downloads]
  [e33 select File Format = "Plain Text"] [e34 button Cancel] [e35 button Save]
```

- **Block kinds** without a label print as `toolbar:`, `list:`, `table:`, `tabs:`, `sidebar:`, `web:` (an AX web area
  inside a native app); a plain group prints no line (§A4).
- **Outline rows** print with their depth as indentation: `- [e50 row Documents (expanded)]`,
  `  - [e51 row Projects (collapsed)]`.
- **Off-screen** controls do not print in the body. A scroll area with more content prints the §A5 marker where
  it is cut: `… 40 more rows below: deskref scroll down in "Files"` (the block's label; the main area needs no
  `in`).
- **Engine truncation** (`AppModel.truncated`) prints, before the footer,
  `… not read: <N> nodes (app too large); deskref snap --root <T> reads one part`.
- **Print budget:** set from the R1 fixtures so that p50 ≤ 1,200 and p90 ≤ 4,000 Ouro tokens and every fixture
  prints at most half its 1.6 `--lines` tokens (contract §0). First value: 8,000 characters.

### D4.1 Role words

The engine maps platform roles to the core's role words (§A3); the view never prints a platform role name.

| Word | Native elements |
|---|---|
| `button` | push, toolbar, menu and pop-down buttons |
| `link` | links; Part B's `-> address` form is web-only, so a link prints `[e7 link Next]` |
| `textbox` | text fields, text areas, search fields, secure fields (`"••••"`) |
| `checkbox`, `switch`, `radio` | check boxes, switches, radio buttons |
| `select` | pop-up buttons, combo boxes |
| `slider`, `stepper` | sliders, steppers; the value is the number |
| `tab` | tab buttons |
| `row`, `cell` | table and outline rows and cells that take input |
| `menuitem` | menu items, and menubar items while a menu is open |
| `disclosure` | disclosure triangles not tied to a row |
| `item` | any other element that takes input |

## D5. Targets

The core grammar (§A14) plus:

- `scroll down|up in "<block label>"`: scrolls the scrollable block with that label (blocks carry no ref). The
  surface finds the label among the current view's scrollable blocks, exact then ignoring case. None:
  `error locate_scope_not_found: no scrollable block "<label>"; scrollable: "Files", "Sidebar"`. Several:
  `error locate_ambiguous: 2 scrollable blocks are labelled "<label>": list "Files", table "Files"` and
  `hint: scroll a control inside the one you want: deskref scroll e12 down`. `scroll down` with no `in` scrolls the
  window's main scrollable area.
- `menu "File > Export > PDF"`: a path from the menubar. Each segment matches the live menu's item title exactly,
  then ignoring case, then ignoring a trailing `…`. A missing or disabled segment fails before anything is pressed
  (`menu_path_not_found` in §D7, `element_disabled` in §A11).

## D6. App list

`deskref open` with no app:

```
apps (frontmost first):
  TextEdit: [1] "deskref fixture.txt" (front) [2] "Untitled"
  Finder: [1] "Applications"
  Safari: no windows
```

## D7. Action replies and errors: desktop rows

Receipts (§A7.1), settle lines (§A7.2), delta lines (§A8), the cap (§A9) and full-view reasons (§A6) are the core's,
`no visible page change` and `page changed: full view` included, so a model trained on tabref reads the same cues.
Desktop records map as follows:

| Contract record | Line |
|---|---|
| `WindowOpened`, `MenuOpened` (and a sheet, alert or popover) | `opened <kind> "<label>":` + the block in full (§A6) |
| `WindowClosed`, `MenuClosed` | `closed <kind> "<label>"` |
| `Title` | `~ title "Untitled" -> "report.txt"` |
| `Focus` inside the app | `~ [e9 textbox Name (focused)]` (a States line, §A8) |
| Focus moved to another app | `~ now in app "Finder" window "Downloads"`; the next `deskref snap` reads that app |
| `Gone` | `page changed: full view`: the resident process restarted or its history passed the cap |

Desktop error codes, added to §A11's table:

| Code | Line(s) |
|---|---|
| `ref_other_app` (surface) | `error ref_other_app: e12 belongs to app "Finder", not "TextEdit"` + `hint: deskref open "Finder"` |
| `menu_path_not_found` | `error menu_path_not_found: no "Export" in menu "File"; it has: New, Open…, Save, Save As…, Close` |
| `app_not_found` | `error app_not_found: no app named "Txt Edit"; running: TextEdit, Finder, Safari` |
| `window_not_found` | `error window_not_found: TextEdit has no window 3; it has 2` + `hint: deskref open "TextEdit"` |
| `perm_denied` | `error perm_denied: Accessibility is off for this terminal` + `hint: System Settings > Privacy & Security > Accessibility` |
| `app_unresponsive` | `error app_unresponsive: TextEdit did not answer in 5s` + `hint: deskref wait --window "<title>"` |

## D8. Rare flags (`deskref help more`)

`click T --double`, `click T --right`, `do` steps `hover T`, `focus T`, `drag T to T2`, `snap --png FILE`
(screenshot), `--json` and `--timeout MS` on every verb, `--session ID` (or `DESKREF_SESSION`), and
`deskref --stop-resident` (§D11).

## D11. Resident process control

One resident process per state root (`DESKREF_HOME`, default `~/.deskref`), listening on `<root>/resident.sock`.
- It writes its pid to `<root>/resident.pid` once its socket is listening and removes both files when it exits.
- `SIGTERM` to that pid makes it drop every AXObserver, close the socket and exit within 1 s.
- `deskref --stop-resident` does that for the current root and waits for the exit: `ok stopped resident process
  (pid 4120)`, or `ok no resident process` when none runs (exit 0 either way). It is not one of the 14 verbs and
  appears only in `deskref help more`.
- `DESKREF_RESIDENT=off` makes every command run in-process and never start one.
- Idle exit after 10 minutes without a command (contract §8).

## D9. Goldens

As §A15, under `tests/golden-2.0/<name>.json` (a `Recording` of engine calls, the command line and session state)
and `<name>.txt` (expected stdout), replayed through `ReplayEngine` with no app. The required set is §A15's plus
every row of §D4, §D6 and §D7, from the R1 fixtures: TextEdit document, Format menu and Save sheet, Finder
/Applications, Calculator, System Settings, Font Book, Activity Monitor, Safari window chrome, an alert, an Electron
app and the fixture app.

## D10. Open

1. Settled (contract v12, pending): deskref prints §A11's core codes for locate and element refusals
   (`locate_not_found`, `locate_ambiguous`, `locate_nth_out_of_range`, `locate_scope_not_found`,
   `element_disabled`, `element_hidden`, `element_readonly`, `element_zero_size`, `element_not_pressable`,
   `deadline_before_send`, `ref_malformed`, `stale_ref`) and keeps its own only for desktop cases: §D7's rows plus
   `platform_not_supported`, `action_failed`, `timeout`, `invalid_args`, `policy_denied`, `internal`.
   `ref_other_app` is a surface code, never sent by the engine.
2. Settled: the core adds tool-neutral `option_unavailable`, `option_ambiguous` and `not_editable` (contract v12);
   deskref prints them with the core's lines. `ref_other_tab` stays in the core for tabref; deskref prints
   `ref_other_app` (§D7).
3. `(verified: …)` in receipts (Part C point 3): left out, `--json` only, unless agent-data-gen asks for it.
4. Scrolling a block: decided for deskref as `scroll down|up in "<block label>"` (§D5). Proposed to tabref's core
   as the shared form; if the core picks another, deskref follows it.
