# deskref output format 2.0: desktop appendix

Status: DRAFT 1 (2026-12-01). Owner: the deskref 2.0 surface lead. Changes go through the 2.0 orchestrator.

This file pins every text deskref prints. The shared format core is tabref's format spec
(`spec/format-0.3.md` in gshost1/tabref), pinned below by commit. This appendix holds only what native apps add
or change. Lines marked **(core)** restate the core for the reader; the core wins where they differ. Until the core
is published, the (core) lines are deskref's proposal to tabref and may change with it.

Core pin: `tabref spec/format-0.3.md @ <commit pending>` (branch `docs/format-0.3`, draft PR into `feat/mirror-0.3`).

Every example in this file is a golden test (§11). An example that the binary does not print byte for byte is a
defect in one of the two. Until the R1 Mac capture lands, the examples are hand-written; R1 replaces them with
recorded ones.

## 1. Usage text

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

`deskref help more` prints the rare flags (§9). `deskref <verb> --help` prints that verb's flags.

## 2. Commands

Fourteen verbs. The first eleven are tabref's, with tabref's meaning.

| Verb | Arguments | Prints |
|---|---|---|
| `open` | `[APP] [--window N]` | no APP: the app list (§7). APP: starts or focuses it, then its full view |
| `snap` | `[--app A] [--window N] [--from N] [--to N] [--root T]` | the view (§3) |
| `click` | `T [--double] [--right]` | receipt + delta (§5) |
| `fill` | `T TEXT` | receipt + delta; replaces the field's value |
| `type` | `[T] TEXT` | receipt + delta; inserts at the caret, or in the focused field without T |
| `select` | `T OPTION` | receipt + delta |
| `check`, `uncheck` | `T` | receipt + delta; a disclosure or outline row expands and collapses with these |
| `press` | `KEY [T]` | receipt + delta; `KEY` is `cmd+s`, `shift+tab`, `return`, `escape`, ... |
| `scroll` | `down\|up\|T [--until TEXT] [--to-end]` | receipt + delta |
| `find` | `TEXT [--role R]` | matches (core find format), off-screen ones marked |
| `read` | `[T]` | plain text of the window, block or element |
| `wait` | `--text X \| --gone X \| --window X \| --ref T --state S` | `ok` line, or `error timeout` with the view |
| `do` | heredoc on stdin | each step's own output, in order; stops at the first error **(core)** |

The app a command acts on: `--app A` when given, else the app of the last view printed in this session, else the
frontmost app. A ref names its app by itself (§4), so `--app` never changes what a ref means.

Not in 2.0: tabref's `upload`, `js`, `connect`, `tabs`, `tab`, `daemon`, `skill`; agent-desktop 1.6's other 47
commands. Rare actions are flags or `do` steps (§9).

## 3. The view

A view is a header, optional modal blocks, the window body and a footer.

```
app "TextEdit" window "deskref fixture.txt"
menubar: TextEdit File Edit Format View Window Help
toolbar: [e1 select Paragraph style = "Body"] [e2 select Font = "Helvetica"] [e3 button Bold] [e4 button Italic]
[e5 textbox Document = "deskref 2.0 fixture document. This file exists so the capture has a…" (focused)]
-- 4 lines, 0.4k chars, all shown
```

### 3.1 Header

- Line 1: `app "<name>" window "<title>"`. A window with no title prints `window (untitled)`. More than one window:
  ` · window 1 of 3` follows; `deskref open` lists them.
- Line 2: `menubar: ` and the top-level menu titles, space separated, no refs, no Apple menu. Menus are reached with a
  menu target (§6). An app with no menubar prints no line.

### 3.2 Modal blocks first

A sheet, alert, dialog, popover or open menu prints before the window body, because it takes the input first
(tabref prints `dialog` blocks on top the same way).

```
sheet "Save":
  [e30 textbox Save As = "deskref fixture.txt"] [e31 textbox Tags]
  [e32 select Where = "Documents" options: Desktop | Documents | Downloads]
  [e33 select File Format = "Plain Text"] [e34 button Cancel] [e35 button Save]
```

- Kinds: `sheet`, `alert`, `dialog`, `popover`, `menu`. A title is quoted after the kind; none prints the kind alone.
- An alert's message prints as text lines inside its block.
- An open menu prints its items, one per control, in menu order:
  `menu "Format":` then `[e40 menuitem Font >]` (has a submenu), `[e41 menuitem Bold (cmd+b)]`,
  `[e42 menuitem Show Ruler (checked)]`, `[e43 menuitem Copy Style (disabled)]`. Separators print nothing.
  A shortcut prints in `press` syntax so the model can use it directly.

### 3.3 Body

**(core)** Blocks print as `label:` lines with their items indented two spaces; a block with one line of items
prints on one line (`toolbar: [e1 …] [e2 …]`). Controls next to each other share a line up to 110 characters.
Lists print `N items:` then `- ` rows; tables print `table N rows: Col | Col` then rows with ` | ` between cells.
Text prints as plain lines.

Desktop additions:
- Block labels come from the engine's `Block.label`; an unlabeled block of a known kind prints its kind (`toolbar`,
  `list`, `table`, `tabs`, `sidebar`, `group`). An unlabeled `group` with one line of items prints no label.
- Outline rows print with their depth as indentation and their disclosure state:
  `- [e50 row Documents (expanded)]`, `  - [e51 row Projects (collapsed)]`.
- Off-screen controls are not printed in the body; the footer counts them (§3.5).

### 3.4 Controls

**(core)** `[eN role name = "value" (states) options: A | B | C]`. The name is unquoted; the value is quoted and cut
at 80 characters with `…`. `options:` prints only when the engine read them (`ControlState.options` is `Some`).

Roles are a small fixed set. The engine maps platform roles to these words (`Control.role` holds one of them; this
needs a contract line), so the view never prints a platform role name:

| Word | Covers |
|---|---|
| `button` | push buttons, toolbar buttons, menu buttons (`(menu)` state) |
| `link` | links |
| `textbox` | text fields, text areas, search fields, secure fields (value printed as `"••••"`) |
| `checkbox`, `switch`, `radio` | check boxes, switches, radio buttons |
| `select` | pop-up buttons, combo boxes |
| `slider`, `stepper` | sliders, steppers (value is the number) |
| `tab` | tab buttons |
| `row`, `cell` | table and outline rows and cells that act |
| `menuitem` | menu items, including menubar items when a menu is open |
| `disclosure` | disclosure triangles not tied to a row |
| `item` | an actionable element of any other role |

States, in this order when several apply: `focused`, `selected`, `checked`, `mixed`, `expanded`, `collapsed`,
`disabled`, `required`, `menu`. A control with no name prints its role alone: `[e7 button]`.

### 3.5 Footer and cuts

**(core)** The last line is `-- N lines, X.Xk chars, all shown`, or a cut footer with an outline of what was left
out and the commands that reach it. Desktop additions to the cut reasons:
- `N off-screen` with the scroll command that reaches them: `… 40 more rows below: deskref scroll e12 down`.
- `engine budget` when the engine's own read stopped (`AppModel.truncated`): `-- … not read: 120 nodes (engine
  budget); deskref snap --root e12 reads one part`.

The print budget is 8,000 characters by default, to be set from the R1 fixtures so that p50 ≤ 1,200 and
p90 ≤ 4,000 Ouro tokens and every fixture prints at most half its 1.6 `--lines` tokens.

## 4. Refs

- **(core)** `eN`. One counter per session, across all apps, from `e1`, grow-only, kept on disk with the session.
  A number is never given to two elements. A ref is numbered when it is first printed, so printed refs stay dense.
- A ref names one element of one app. Used while another app is current, it acts on its own app.
- A ref whose element is gone: `error stale_ref: e12 is gone (button Save)` and then the app's current view.
- An element the engine `rebound` (contract §2) keeps its ref.

## 5. Action replies

A reply is a receipt line, then the delta. It never replaces the view; the full view is one `snap` away
**(core)**.

### 5.1 Receipt

| Outcome | Line |
|---|---|
| Verified | `ok click e35 button Save (verified: sheet closed)` |
| Delivered | `ok click e35 button Save` |
| Uncertain | `sent click e35 button Save, result unknown (code): read the view before you retry` |
| NotDelivered | `error code: <message>` (§8) |
| fill, type, select with readback | `ok fill e30 textbox Save As = "report.txt"` (the value read back) |
| Settle cap | an extra line after the receipt: `settle: cap 5s, still changing` **(core)**; a cap set by the command's deadline has its own fixed line, text from the core |

Verified signals print as short phrases: `value read back`, `sheet closed`, `window opened`, `menu opened`,
`state changed`, `focus moved`.

### 5.2 Delta

**(core)** One line per change, in model order. The action's own changes come first; ids in `ChangeSet.churn`
(changed in 2 of the last 8 versions: clocks, progress bars) fold into one closing line,
`~ N controls keep changing (e3, e9, …)`.

| Change | Line |
|---|---|
| Added | `+ [e44 button Export]`, or `+ in "Toolbar": [e44 button Export]` when the parent is not the window body |
| Removed | `removed e12 button "Edit…"` (the item as it was, from `Removed.item`) |
| Text | `~ "3 items" -> "4 items"` |
| Value | `~ e9 textbox Name = "a" -> "ab"` |
| States | `~ e5 checkbox Bold (checked)` (the new states) |
| Moved, many in one list | `~ list e30 reordered` |
| Title | `~ window "Untitled" -> "report.txt"` |
| Focus | `~ focus: [e9 textbox Name]` |
| Nothing | `no visible change` |
| Over the cap (40 lines or 2,000 chars) | the first 40 lines, then `… N more changes: deskref snap` |
| Gone (engine restarted, history past its cap) | `app restarted: full view` and the full view |
| Overflow, or the delta is longer than the view | `too many changes: full view` and the full view |

Desktop additions:
- **Opened = first look.** A window, sheet, dialog, alert, popover or menu the action opened prints as
  `opened sheet "Save":` followed by its full block (§3.2), not as `+` lines.
- `closed sheet "Save"`, `closed window "report.txt"`, `closed menu "Format"`: one line each.
- Focus moving to another app: `~ app: "Finder" window "Downloads"`; the next `snap` reads that app.

## 6. Targets

**(core)** `T` is a ref (`e5`), a quoted name (`"Save"`), a role and name (`button "Save"`), with `nth N`,
`in "<text>"` (inside the block or row holding the text), `after "<text>"`. A name that matches several controls
fails `ambiguous_target` and lists them with refs.

Desktop additions:
- `menu "File > Export > PDF"`: the menu path from the menubar. Each segment is matched against the live menu. A
  missing, repeated or disabled segment fails before anything is pressed: `error element_not_found: no "Export"
  in menu "File"; it has: New, Open…, Save, Save As…, Close`.
- Segment text matches the menu item's title exactly, then case-insensitively, then with a trailing `…` ignored.

## 7. App list

`deskref open` with no app:

```
apps (frontmost first):
  TextEdit: [1] "deskref fixture.txt" (front) [2] "Untitled"
  Finder: [1] "Applications"
  Calculator: [1] "Calculator"
  Safari: no windows
```

## 8. Errors

**(core)** `error code: <message>`, one line, then a suggestion line when one applies, then the view when the
error leaves the agent without one. Codes are the contract's `RefusalCode` set, snake_case like tabref's (`stale_ref`, `ambiguous_target`).

Desktop lines:

| Code | Line |
|---|---|
| `app_not_found` | `error app_not_found: no app named "Txt Edit"; running: TextEdit, Finder, Safari` |
| `window_not_found` | `error window_not_found: TextEdit has no window 3; it has 2: deskref open "TextEdit"` |
| `perm_denied` | `error perm_denied: Accessibility is off for this terminal; turn it on in System Settings > Privacy & Security > Accessibility` |
| `app_unresponsive` | `error app_unresponsive: TextEdit did not answer in 5s; try again or deskref wait --window <title>` |
| `stale_ref` | §4 |
| `timeout` (wait) | `error timeout: "Saved" did not appear in 10s` and the view |

## 9. Rare flags (`deskref help more`)

`click T --double`, `click T --right`, `do` steps `hover T`, `focus T`, `drag T to T2`, `snap --png FILE`
(screenshot), `--json` on every verb, `--timeout MS` on every verb, `--session ID`.

## 10. `--json`

`{"version": "3.0", "ok": true, "command": "<verb>", "data": {...}}` or `"ok": false` with `"error": {code, message,
suggestion}`. `data` holds the contract types serialized as they cross the socket: `view` (the AppModel with refs
added), `outcome` (ActionOutcome), `changes`, plus the text the human-readable form would print as `text`.
`StableKey` and `rebound` appear only here.

## 11. Goldens

Every example above is a golden: a recorded contract value (AppModel, ChangeSet, ActionOutcome or error) plus the
command line in, the exact stdout out, replayed with no app running. The first set comes from the R1 Mac capture:
TextEdit document, TextEdit Format menu, TextEdit Save sheet, Finder /Applications, Calculator, System Settings,
Font Book, Activity Monitor, Safari window chrome, an alert, an Electron app, the fixture app.

## 12. Open with the tabref surface lead

Agreed (tabref contract #134, 9d33e311): refs are numbered at first print from one grow-only counter on disk; the
settle cap is 5 s in both tools, so one line serves both.

Open, exact text due in tabref's S0:
2. Delta line forms (§5.2) and agent-data-gen's ten §4 points: pinned `no visible change`, labels on removed and
   changed items, full-view reason lines, the 40-line cap, action changes before background ones, `reordered`.
4. Modal blocks on top (§3.2) as the general form of tabref's `dialog` lines.
5. The `Uncertain` receipt wording (§5.1), shared with tabref's PR #118/#120 rule.
