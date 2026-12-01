# Engine ⇄ surface contract, deskref 2.0

Status: DRAFT v19.1 (2026-12-01). Owner: the 2.0 orchestrator. Changes go through the orchestrator only;
each change bumps `CONTRACT_VERSION` and is announced to every lead.

## 0. What 2.0 is

- A macOS tool for agents that run on small local models. The reference model is Ouro-2.6B, 4-bit MLX on
  an 8 GB M2 Air, decoding about 11 tokens/s. Its trained budget is 10,240 tokens per step, so every
  token in a view is waiting time.
- One command language with tabref: the same verbs, the same view grammar (`[e5 button "Save"]`), the same
  delta rules. A model that drives tabref drives deskref.
- The binary and the usage text are named `deskref`, like the npm package; the helper is `deskref-macos-helper`.
  2.0 drops the `agent-desktop` command name, so a 1.x script fails with "command not found" instead of
  meeting the new grammar. State lives under `~/.deskref` (`DESKREF_HOME`), and environment variables are
  `DESKREF_*`, so a 1.x install and 2.0 never share refmaps or sessions.
- Web page content belongs to tabref. deskref reads native apps, including a browser's own UI (menus,
  sheets, dialogs, permission prompts).
- Windows, Linux, the C ABI and the CDP web surface stay on `release/1.x` (cut from main `5af9c310e`).
  They leave `feat/deskref-2` at gate 10.4. Launching a debuggable Chromium is tabref's job now. 1.6.x patches
  ship from `release/1.x` with its own `release.yml`; the 2.0 branch's release workflow never fires on 1.x tags.
  The 1.6.x binary is the compatibility path for models
  trained on today's output; 2.0 carries no legacy format.

Step budget on the reference model (agent-data-gen, Ouro tokenizer, v3 rows): 10,240 tokens per step
(training cut; memory on the Air is not the limit) = system prompt 452 + history p90 at step 10 669 + template
and reply ~94 + view. About 9,000 tokens remain for a view, so the p90 target below leaves room for longer tasks.

Targets that gate the 2.0 release (measured on the Mac dev-set apps, Ouro tokenizer):

| Measure | 1.6 today | 2.0 target |
|---|---|---|
| View tokens per step on the Mac fixture set (R1), p50 / p90 | measured by R1 (SFT views, 87% web pages through AX: 2,987 / 9,240; native GNOME: 570 / 1,149) | ≤ 1,200 / ≤ 4,000, and ≤ 0.5x 1.6 on every fixture except where the 2.0 view prints content 1.6 omitted (each exception named in its PR) |
| Usage text the model reads | 9.6 KB skills | ≤ 1.5 KB, printed by `deskref` with no args |
| MCP tools / tools/list bytes | 68 / 44,050 | ≤ 14 / ≤ 6,000 |
| Commands | 61 | ≤ 14 |
| Rust lines on the branch (every tracked `.rs`, tests included) | 476K | ≤ 235K |
| macOS release binary | measured first on the macOS runner | smaller than 1.6.0's; 15 MB cap stays |
| Calls per task on the dev set | 27 | ≤ 14, pass rate not lower |

## 1. The seam

- **Engine** (`crates/macos`, plus the engine half of the resident process): reads apps through AX,
  keeps the app model, acts, waits, records changes. Never prints output and never assigns a ref.
- **Surface** (`src/`): command grammar, view rendering, ref numbering, budgets and cut markers, the
  resident-process protocol, usage text, MCP.
- **Contract types** live in a new `agent_desktop_core::contract` module. Both sides depend on it.
- One trait, `Engine`, with two implementations: `LegacyEngine`, an adapter over today's
  `PlatformAdapter` that is built first so the surface lead works from day 1, and `ResidentEngine`,
  which keeps AX elements and AXObserver subscriptions alive in the resident process. Selected by
  `DESKREF_ENGINE=legacy|resident`; the default flips after gate 10.5, then the legacy adapter is deleted.
- A non-macOS stub `Engine` in core's `engine/` domain (every call `PLATFORM_NOT_SUPPORTED`) keeps `src/` building and the replay
  tests running on Linux CI and on worker VMs.
- Every contract type is `serde`. It crosses the socket, and the surface is tested by replaying recorded
  JSON with no app running.

## 2. Identity

- `NodeId(u64)`: one per (pid, AX element), assigned by the engine. The key is the element's remote-token
  bytes, with `CFHash` + `CFEqual` as the fallback. The high 24 bits are a random salt per engine instance, so
  an id from an earlier instance never names an element of a later one; an unknown id is refused as
  `stale_ref` before anything is delivered. A
  sheet or Open/Save panel served by another pid is keyed by that pid.
- `LegacyEngine` persists its token-to-NodeId table under the state root, so refs keep their meaning across
  CLI calls and resident-process restarts.
- Rebinding: an app that hands out a new element on every read keeps the NodeId when exactly one element with
  the same `StableKey` appears under the same parent. The engine marks it `rebound` (visible in `--json`).
- `StableKey(String)`: bundle id, window role and subrole, role, accessible name, and a structural path
  of named anchors (window, toolbar, list, row), not indexes alone. It may collide; a colliding key is
  marked `ambiguous`, never guessed. Shown only in `--json`.
- Refs: the surface maps `NodeId` to `eN` with one counter per session across all apps, starting at `e1`.
  The first element seen gets the next number, and a ref keeps meaning the same element for the session.
  The counter only grows, is kept on disk, and is never reused across apps or restarts.
  Every actionable control gets a ref; the engine names an unnamed control from its content or label, and a
  control that stays unnamed still gets a ref with its role.
  Every desktop control is addressable in the core format's sense (§A2 `addressable`): it can be named in a
  command by its ref, and a control the view prints always has one. No snapshot id appears in a ref. A ref whose element is gone
  fails `stale_ref` with the current view attached.
- Application-agnostic rule from AGENTS.md stands: identity comes from roles, ownership and process, never
  from an app's name or layout.

## 3. App model

```
AppModel    { app: AppId, version: u64, windows: Vec<WindowModel>, menubar: Option<Block>,
              focused: Option<NodeId>, truncated: Option<Truncation> }
AppId       { pid, bundle_id: Option<String>, name, started_ms }   (process start time; a reused pid is another app)
WindowModel { id: NodeId, kind: WindowKind, title, on_screen: bool, body: Block }
WindowKind  = Window | Sheet | Dialog | Alert | Popover | Menu
Block       { id: NodeId, kind: BlockKind, label: Option<String>, items: Vec<Item>,
              rows_below: Option<u32> }   (list/table rows the engine knows exist but did not read)
Item        = Text(TextItem) | Control(Control) | Block(Block)
TextItem    { id: NodeId, text: String }
Control     { id: NodeId, stable: StableKey, role: RoleWord, name, value: Option<String>, state: ControlState }
RoleWord    = button | link | textbox | checkbox | switch | radio | select | slider | stepper | tab | row | cell
            | menuitem | disclosure | item
ControlState { states: Vec<String>, options: Option<Vec<String>>, actions: Vec<String>, visible: bool }
```

- A control that holds other controls (a disclosure with its rows, a popup with its items) is followed directly by
  a `Block { kind: Held { owner: <control id> } }` with what it holds, so `snap --root eN` can render the control
  and its contents; `Control` itself carries no child links.
- The engine elides structure that carries no meaning: an unnamed container with no text, no actions
  and one child is replaced by its child. Named groups, lists, tables, toolbars, tabs and landmarks stay
  as blocks. This keeps both the model and the change records small.
- The engine maps platform roles to `RoleWord` (table in `spec/format-2.0.md`); no platform role name crosses
  the seam.
- Secure fields (AXSecureTextField or the secure subrole): the engine never sends their real value. `value` is
  the core format's fixed mask (`"••••••••"`, eight bullets whatever the length, tabref's format-0.3) when
  non-empty, `None` when empty or when the length can't be read (the value itself is never read to
  find out), `states` carries `secure`, and a fill or type readback on one is
  masked the same way. Text and `--json` output therefore mask with no surface rule to get wrong.
- `options` is `None` when reading them would mean opening a menu or popup.
- `menubar` holds the top-level menu titles only; a menu's items appear when it opens (`MenuOpened`).
- Web areas inside native apps (Electron, embedded web views) are part of the model under the engine's node
  budget. "Web belongs to tabref" means deskref has no CDP channel, not that it skips AX web areas.
- `visible` is the element's on-screen state. Printing order and cuts are the surface's job.
- `truncated` reports what the engine's own budget left unread. Print budgets belong to the surface.

## 4. Changes

```
ChangeSet { from: u64, to: u64, records: Vec<Change>, churn: Vec<NodeId>, overflow: bool }
Change    = Added { parent: NodeId, after: Option<NodeId>, item: Item }
          | Removed { id: NodeId, item: Item }   (the item as it was, so the view can name it)
          | Replaced { id, item }                (a control's name, options, actions, visibility or identity flags)
          | BlockMeta { id, kind, label, rows_below } | WindowMeta { id, kind, on_screen } | Truncated { truncated }
          | Text { id, old, new } | Value { id, old, new } | States { id, added, removed }
          | Moved { id, parent, after } | Title { window: NodeId, old, new }
          | WindowOpened { window: WindowModel } | WindowClosed { id } | Focus { from, to }
          | MenuOpened { menu: Block } | MenuClosed { id }
```

- AXObserver notifications are hints that mark subtrees dirty. Records are the diff between the engine's
  previous elided model and a re-read of the dirty subtrees, so the identity below holds by construction. An
  elision flip appears as `Added` plus `Moved`. `Value` and `Text` records for one node coalesce before the cap.
- Freshness: the engine re-reads the target window after every action and before every look; a `model` call
  never answers from a model older than that.
- Net change over the range: per id at most one each of `Moved`, `Text`, `Value` and `States`, and a `Replaced`
  excludes the other three for that id; an element added then removed inside the range leaves no record.
  `apply` and `check_order` enforce this (as tabref's contract v3, #141). Order is fixed so recordings replay byte for byte:
  window-level records first (`WindowOpened`, `WindowClosed`, `WindowMeta`, `Title`, `MenuClosed`,
  `MenuOpened`, `Truncated`; a menu swap is the old menu's `MenuClosed` before the new one's `MenuOpened`); then element records in dependency order (any `Moved` out of a removed block's old
  subtree before that block's `Removed`; a parent's `Added` before anything placed in it), independent records in document order
  (`Removed` by the old model, everything else by the new) and, for one element, in variant order; `Focus` last.
  Applying a `Removed` checks its `item` against the model at the moment of removal (as tabref's contract v3).
  A `Removed` block takes its whole subtree, so a set never also removes a node inside it (rejected in either
  order as a nested removal, tabref #154). A node that leaves the removed block through a `Moved` in the same set,
  or sits under an ancestor that does, is not nested, so removing it is valid (tabref #156). At most one `Title` per window (tabref #152).
  A record placed `after` an anchor must precede a block's `Removed` only when that anchor is itself removed; an
  anchor that was moved out and survives creates no ordering tie (tabref #149).
- `churn`: ids that changed in at least 2 of the last 8 versions, so the surface prints the action's own changes
  first and folds background churn into one line.
- `changes_since(app, version)` returns the ChangeSet, or `Gone` when the engine no longer holds that
  version (process restarted, history past the cap of 2,000 records). On `Gone` or `overflow` the surface
  prints the full view.
- `model(v_from) + records == model(v_to)` holds exactly; a conformance test replays recorded streams.
- Per-caller "last looked" versions live in the surface.
- Output rules shared with tabref and agent-data-gen: a delta never replaces the view. The first look at
  an app or window is the full view. A reply to an action is a receipt plus the delta, with the full view
  one command away. A window, sheet, dialog or menu that an action opened counts as a first look: the reply
  carries its full view. A pinnable notes line exists. Exact texts live in `spec/format-2.0.md` (the shared format core is tabref's spec, pinned by version; this file adds the desktop appendix), which tracks
  tabref's format spec.

## 5. Actions

```
act(app, Target, Action, Deadline) -> ActionOutcome
Target  = Id(NodeId) | Locate(Locator) | Block(label)   (a list or region with no ref, by its label)
Locator = { name, role, text, within: Option<Anchor>, nth: Option<u32>, after: Option<Anchor> } | MenuPath(Vec<String>)
Anchor  = Id(NodeId) | Text(String)   (text anchors resolve in the engine with tabref's scope ranking:
          whole > words > substring over name or value; none -> locate_scope_not_found, a tie -> locate_ambiguous)
Action  = Click { count: u8, button } | Fill { text } | Type { text } | Select { option }
        | SetChecked(bool) | Expand(bool) | Press { key, in_target: bool } | Focus | Hover
        | Scroll(ScrollTo) | SelectText { text, before: Option<String>, after: Option<String> }
        | Drag { to: Target }
ActionOutcome { target: NodeId, delivery: Delivery, settle: Settle, changes: ChangeSet,
                readback: Option<Readback> }
Readback = Value { value } | Scroll { moved: bool, at_end: bool } | Focus { id: NodeId }
Delivery = Verified { signal } | Delivered | NotDelivered { signal } | Uncertain { code, message }
EngineError { code: RefusalCode, message, candidates: Vec<NodeId>, details: Option<Json> }
            (serde, crosses the socket; `candidates` lists the matches of an `ambiguous_target`)
Settle   = Quiet { ms } | Capped { ms } | Deadline { ms }
WaitOutcome { met: bool, version: u64, elapsed_ms: u64, changes: ChangeSet }
```

- The surface spells a menu target as `click menu "File > Export"`; there is no menu verb.
- `MenuPath` resolves each segment against the live menu and refuses a missing, duplicated or disabled
  segment before anything is pressed.
- `Verified` needs a postcondition read (today's `delivered_verified` rule). Once input was sent, the
  outcome is never `NotDelivered`; an error after delivery is `Uncertain`.
- A refusal before anything is delivered (stale or ambiguous target, disabled control, missing menu segment,
  app gone) is `Err(EngineError)`. `NotDelivered` means the effect was already present, so nothing was sent
  (today's `not_delivered` rule). An error after input was sent is `Ok` with `Uncertain`.
- `wait` that runs out of time is `Ok(WaitOutcome { met: false })`; `Err` is only for refusals.
  `changes` is the net change from the model version when the wait started to `version`, under §4's rules,
  so the surface can print what happened while it waited.
- `RefusalCode` is a closed snake_case enum. Locate and element refusals use the shared core table from tabref's
  format spec (`locate_not_found`, `locate_ambiguous`, `locate_nth_out_of_range`, `locate_scope_not_found`,
  `element_disabled`, `element_hidden`, `element_readonly`, `element_zero_size`, `element_not_pressable`,
  `not_editable`, `option_unavailable`, `option_ambiguous`, `deadline_before_send`, `ref_malformed`,
  `stale_ref`). Desktop-only codes stay in the deskref appendix: `app_not_found`, `window_not_found`,
  `menu_path_not_found`, `perm_denied`, `app_unresponsive`, plus `action_failed`, `action_not_supported`,
  `timeout`, `invalid_args`, `policy_denied`, `platform_not_supported`, `internal`. The surface prints
  `ref_other_app` itself. New codes only through the orchestrator.
- Contract enums are snake_case on the wire, pointer buttons included.

## 6. Queries

- `model(app, window: Option<NodeId>) -> AppModel` (fresh per §4's freshness rule).
- `observe(app, window, since: Option<u64>) -> Observation { model, changes: Option<ChangesSince> }`: the
  model and the changes since `since`, both at the same version, so the surface never races between two calls.
- `locate(app, locator) -> Vec<NodeId>`: every match of a locator under the engine's rules, so the surface never
  resolves names itself and one resolver decides for every verb.
  Zero matches is `Err(locate_not_found)` with the closest elements in `candidates`, never an empty `Ok`.
- `search(app, text, role) -> SearchOut { hits: Vec<Hit { id: Option<NodeId>, text, visible: bool,
  path: Vec<NodeId>, expander: Option<NodeId> }>, truncated: Option<Truncation> }`: `path` is the hit's block
  ancestors, `expander` the control that reveals it.
- `read(app, scope: Option<NodeId>) -> ReadOut { text: String, truncated: Option<Truncation> }`: the text
  content of a window, block or element.
- `truncated` on `search` and `read` has the same meaning as on the model (§3): what the engine could not read,
  for example windows missing after a CoreGraphics stall (`core_graphics_window_inventory_stalled`). The surface
  prints it as one note line, so an agent never takes a partial answer for a complete one.
- `screenshot(app, Option<NodeId>) -> Png`.
- `apps()`, `windows(app)`, `launch(name)`, `quit(app)`, `focus(window)`.

## 7. Settle

- Quiet: no change in the engine's model of the target window for `quiet_ms`, ignoring elements that changed
  repeatedly during the action (progress bars, clocks). A verified postcondition ends the wait early.
  `quiet_ms` is engine configuration: default 500 ms, provisional until a hardware rerun (probe rows D2-1..D2-9:
  250 ms is ruled out; changes arrived up to 356 ms apart, and the first change 1.0-2.8 s after the action).
- Quiet starts counting only after the first model change or a verified postcondition, so a slow app's first change
  is never mistaken for settled.
- A read right after launch or activation may be partial (probes: Safari, Settings and Activity Monitor grew between
  reads); the engine treats a first read as possibly incomplete and re-reads before answering.
- Hard cap per action: `min(5 s, time left in the deadline)`. When the 5 s cap ends the wait the outcome is
  `Capped`; when the caller's deadline ends it first the outcome is `Deadline`. The surface prints the fixed
  line pinned in the format spec for each.
- `wait` conditions (text, gone, window, focus, element state) are evaluated by the engine against its
  model, bounded by the deadline.

## 8. Resident process

- `Engine` is `Send + Sync` and takes `&self`; engines keep their tables behind interior mutability.
- `Deadline` is not serde: the socket carries the remaining milliseconds and the receiver rebuilds it.
- One per state root (so one per user with the default `~/.deskref`), on a unix socket under that root, started by the first command, exits after 10
  minutes idle. Builds on daemon mode (#308/#314).
- It checks its own grants. Without Accessibility it declines and the client runs the command in-process with
  `LegacyEngine`; without Screen Recording it declines only screenshots.
- The engine half lives in `crates/macos/src/resident/**` (an added layer folder; the architecture check's list
  changes with it); the host process lives in `src/daemon/**` (surface).
- It subscribes AXObserver notifications only for apps the caller has looked at.
  It also observes the panel-service process of an open/save panel the app shows (its elements carry that pid).

## 9. Ownership

| Area | Owns |
|---|---|
| Engine lead | `crates/macos/**`, `crates/core/src/{adapter,tree,actions,actionability,locator,wait,system}/**`, a new core `engine/` domain for the platform-free model, diff, elision and settle logic (testable on Linux) |
| Surface lead | `src/main.rs`, `src/{cli,cli_args,dispatch,mcp,batch,command_policy,daemon,diagnostic,visual_debug,tests}/**`, `crates/core/src/{commands,snapshot,refs,response,view}/**`, the socket protocol, `spec/format-2.0.md`, usage text, `skills/agent-desktop*/**`, golden CLI tests |
| Cut and gates lead | deletions of `crates/{windows,linux,ffi,web}/**` and their tests, probes, e2e harnesses and docs pages; `.github/**`, `.githooks/**`, `scripts/**`, `tests/e2e/**` (including its rewrite onto the 2.0 verbs, part of gate 3), `npm/**`, `tests/npm/**`, `apps/docs/**`, `bench/**` (the Mac bench harness from perf/speed-cost, brought onto the branch without private task files, plus the local-model arm), root docs except `AGENTS.md` and `CONCEPTS.md`, `release/1.x`, and macOS CI, e2e and perf runs on xnulinux (macOS on Linux, GCP), which replaces the hosted macOS jobs #326 turned off |
| Orchestrator | `crates/core/src/contract/**`, this file, every `Cargo.toml`, `AGENTS.md`, `CONCEPTS.md`, merges into `feat/deskref-2` |

Shared removals:
- The CDP web surface outside `crates/web` (core `system` CDP endpoint and download-dir code, `launch --cdp`,
  snapshot channel, CDP adapter methods, `main.rs` web channel) is removed by the lead who owns each file, as one
  stacked series the cut lead sequences with the crate deletion, so every step compiles.
- Platform-only skills (`skills/agent-desktop-{windows,linux,ffi,web}`) are deleted by the cut lead.
- The cut PR may carry the mechanical surface edits it needs to compile (platform arms in `src/main.rs`,
  the skills catalog, drift tests) when the surface lead reviews them.
- `crates/macos/build.rs` gains a non-Apple-host path (engine lead) so `cargo check` of the macOS crate runs on Linux.

CI lanes for `feat/deskref-2` (cut lead): Linux build, lint and replay tests; the macOS cross-check from Linux;
the self-hosted ARM macOS runner (`native-e2e.yml`, labels `self-hosted, macOS, agent-desktop-e2e`; no runner
is registered as of 2026-12-01, so it needs George) for tests and e2e on every PR into `feat/deskref-2`; hosted macOS by
dispatch only. xnulinux replaces the self-hosted queue only when it runs WindowServer and AX.

A change outside your area: ask the orchestrator; do not make it.

## 10. Gates

1. Every lead reviews this draft before any Devin session starts. agent-data-gen and the tabref surface
   lead check §2 and §4 against tabref's contract.
2. `core::contract` lands first: types, serde and the `Engine` trait, no behaviour.
3. `LegacyEngine` lands second; the new surface runs against it on macOS.
4. The cut lands right after gate 3 is green on macOS: hosted macOS CI and e2e dispatched on the PR head (the
   cut lead posts the run URLs) plus a real-Mac check control runs on the MacBook Air; the self-hosted runner
   joins when one is registered. Then Windows, Linux, FFI and web leave the branch (`release/1.x` exists).
5. `ResidentEngine` replaces the legacy one when the goldens and the Mac dev bench match or beat it.
6. `feat/deskref-2` merges to main only when the §0 targets are met and George says so.
