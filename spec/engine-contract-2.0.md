# Engine ⇄ surface contract, deskref 2.0

Status: DRAFT v2 (2026-12-01). Owner: the 2.0 orchestrator. Changes go through the orchestrator only;
each change bumps `CONTRACT_VERSION` and is announced to every lead.

## 0. What 2.0 is

- A macOS tool for agents that run on small local models. The reference model is Ouro-2.6B, 4-bit MLX on
  an 8 GB M2 Air, decoding about 11 tokens/s. Its trained budget is 10,240 tokens per step, so every
  token in a view is waiting time.
- One command language with tabref: the same verbs, the same view grammar (`[e5 button "Save"]`), the same
  delta rules. A model that drives tabref drives deskref.
- Web page content belongs to tabref. deskref reads native apps, including a browser's own UI (menus,
  sheets, dialogs, permission prompts).
- Windows, Linux, the C ABI and the CDP web surface stay on `release/1.x` (cut from main `5af9c310e`).
  They leave `feat/deskref-2` at gate 10.4. Launching a debuggable Chromium is tabref's job now. 1.6.x patches
  ship from `release/1.x` with its own `release.yml`; the 2.0 branch's release workflow never fires on 1.x tags.
  The 1.6.x binary is the compatibility path for models
  trained on today's output; 2.0 carries no legacy format.

Targets that gate the 2.0 release (measured on the Mac dev-set apps, Ouro tokenizer):

| Measure | 1.6 today | 2.0 target |
|---|---|---|
| View tokens per step, p50 / p90 | 2,987 / 9,240 | ≤ 1,200 / ≤ 4,000 |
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
- A non-macOS stub `Engine` (every call `PLATFORM_NOT_SUPPORTED`) keeps `src/` building and the replay
  tests running on Linux CI and on worker VMs.
- Every contract type is `serde`. It crosses the socket, and the surface is tested by replaying recorded
  JSON with no app running.

## 2. Identity

- `NodeId(u64)`: one per AX element per app process, assigned by the engine from element equality
  (`CFEqual` on the retained element), never reused while the resident process lives.
- `StableKey(String)`: bundle id, window role and subrole, role, accessible name, and a structural path
  of named anchors (window, toolbar, list, row), not indexes alone. It may collide; a colliding key is
  marked `ambiguous`, never guessed. Shown only in `--json`.
- Refs: the surface maps `NodeId` to `eN`. The first element seen gets the next number, and a ref keeps
  meaning the same element for the session. No snapshot id appears in a ref. A ref whose element is gone
  fails `STALE_REF` with the current view attached.
- Application-agnostic rule from AGENTS.md stands: identity comes from roles, ownership and process, never
  from an app's name or layout.

## 3. App model

```
AppModel    { app: AppId, version: u64, windows: Vec<WindowModel>, menubar: Option<Block>,
              focused: Option<NodeId>, truncated: Option<Truncation> }
AppId       { pid, bundle_id: Option<String>, name }
WindowModel { id: NodeId, kind: WindowKind, title, on_screen: bool, body: Block }
WindowKind  = Window | Sheet | Dialog | Alert | Popover | Menu
Block       { id: NodeId, kind: BlockKind, label: Option<String>, items: Vec<Item> }
Item        = Text(String) | Control(Control) | Block(Block)
Control     { id: NodeId, stable: StableKey, role, name, value: Option<String>, states: Vec<String>,
              options: Vec<String>, actions: Vec<String>, visible: bool }
```

- The engine elides structure that carries no meaning: an unnamed container with no text, no actions
  and one child is replaced by its child. Named groups, lists, tables, toolbars, tabs and landmarks stay
  as blocks. This keeps both the model and the change records small.
- `visible` is the element's on-screen state. Printing order and cuts are the surface's job.
- `truncated` reports what the engine's own budget left unread. Print budgets belong to the surface.

## 4. Changes

```
ChangeSet { from: u64, to: u64, records: Vec<Change>, overflow: bool }
Change    = Added { parent: NodeId, after: Option<NodeId>, item: Item } | Removed { id: NodeId }
          | Text { id, old, new } | Value { id, old, new } | States { id, added, removed }
          | Moved { id, parent, after } | Title { window: NodeId, old, new }
          | WindowOpened { window: WindowModel } | WindowClosed { id } | Focus { from, to }
          | MenuOpened { menu: Block } | MenuClosed { id }
```

- `changes_since(app, version)` returns the ChangeSet, or `Gone` when the engine no longer holds that
  version (process restarted, history past the cap of 2,000 records). On `Gone` or `overflow` the surface
  prints the full view.
- `model(v_from) + records == model(v_to)` holds exactly; a conformance test replays recorded streams.
- Per-caller "last looked" versions live in the surface.
- Output rules shared with tabref and agent-data-gen: a delta never replaces the view. The first look at
  an app or window is the full view. A reply to an action is a receipt plus the delta, with the full view
  one command away. A pinnable notes line exists. Exact texts live in `spec/format-2.0.md`, which tracks
  tabref's format spec.

## 5. Actions

```
act(app, Target, Action, Deadline) -> ActionOutcome
Target  = Id(NodeId) | Locate(Locator)
Locator = { name, role, text, within: Option<NodeId> } | MenuPath(Vec<String>)
Action  = Click { count: u8, button } | Fill { text } | Type { text } | Select { option }
        | SetChecked(bool) | Expand(bool) | Press { key, in_target: bool } | Focus | Hover
        | Scroll(ScrollTo) | SelectText { text, before: Option<String>, after: Option<String> }
        | Drag { to: Target }
ActionOutcome { target: NodeId, delivery: Delivery, settle: Settle, changes: ChangeSet,
                readback: Option<String> }
Delivery = Verified { signal } | Delivered | NotDelivered { code } | Uncertain { code }
Settle   = Quiet { ms } | Capped { ms }
```

- `MenuPath` resolves each segment against the live menu and refuses a missing, duplicated or disabled
  segment before anything is pressed.
- `Verified` needs a postcondition read (today's `delivered_verified` rule). Once input was sent, the
  outcome is never `NotDelivered`; an error after delivery is `Uncertain`.
- Refusal codes are today's `ErrorCode` set. New codes only through the orchestrator.

## 6. Queries

- `model(app, window: Option<NodeId>) -> AppModel` (a memory read in the resident engine).
- `search(app, text, role) -> Vec<Hit { id: Option<NodeId>, text, visible: bool }>`.
- `read(app, scope: Option<NodeId>) -> String`: the text content of a window, block or element.
- `screenshot(app, Option<NodeId>) -> Png`.
- `apps()`, `windows(app)`, `launch(name)`, `quit(app)`, `focus(window)`.

## 7. Settle

- Quiet: no AX notification from the app for `quiet_ms` (default 250).
- Hard cap per action: `min(5 s, time left in the deadline)`. At the cap the outcome is `Capped`, and the
  surface prints the fixed line pinned in the format spec.
- `wait` conditions (text, gone, window, focus, element state) are evaluated by the engine against its
  model, bounded by the deadline.

## 8. Resident process

- One per user, on a unix socket under the state root, started by the first command, exits after 10
  minutes idle. Builds on daemon mode (#308/#314).
- It checks its own Accessibility and Screen Recording grants and declines when either is missing; the
  client then runs the command in-process with `LegacyEngine`.
- It subscribes AXObserver notifications only for apps the caller has looked at.

## 9. Ownership

| Area | Owns |
|---|---|
| Engine lead | `crates/macos/**`, `crates/core/src/{adapter,tree,actions,actionability,locator,wait}/**`, the engine half of the resident process |
| Surface lead | `src/{cli,cli_args,dispatch,mcp,batch,command_policy}/**`, `crates/core/src/{commands,snapshot,refs,response,view}/**`, the socket protocol, `spec/format-2.0.md`, usage text, `skills/agent-desktop*/**`, golden CLI tests |
| Cut and gates lead | deletions of `crates/{windows,linux,ffi,web}/**` and their tests, probes, e2e harnesses and docs pages; `.github/**`, `scripts/**`, `tests/e2e/**`, `apps/docs/**`, `release/1.x`, and macOS CI, e2e and perf runs on xnulinux (macOS on Linux, GCP), which replaces the hosted macOS jobs #326 turned off |
| Orchestrator | `crates/core/src/contract/**`, this file, every `Cargo.toml`, `AGENTS.md`, `CONCEPTS.md`, merges into `feat/deskref-2` |

Shared removals:
- The CDP web surface outside `crates/web` (core `system` CDP endpoint and download-dir code, `launch --cdp`,
  snapshot channel, CDP adapter methods, `main.rs` web channel) is removed by the lead who owns each file, as one
  stacked series the cut lead sequences with the crate deletion, so every step compiles.
- Platform-only skills (`skills/agent-desktop-{windows,linux,ffi,web}`) are deleted by the cut lead.
- `crates/macos/build.rs` gains a non-Apple-host path (engine lead) so `cargo check` of the macOS crate runs on Linux.

CI lanes for `feat/deskref-2` (cut lead): Linux build, lint and replay tests; the macOS cross-check from Linux;
the existing self-hosted ARM macOS queue for tests and e2e on every PR into `feat/deskref-2`; hosted macOS by
dispatch only. xnulinux replaces the self-hosted queue only when it runs WindowServer and AX.

A change outside your area: ask the orchestrator; do not make it.

## 10. Gates

1. Every lead reviews this draft before any Devin session starts. agent-data-gen and the tabref surface
   lead check §2 and §4 against tabref's contract.
2. `core::contract` lands first: types, serde and the `Engine` trait, no behaviour.
3. `LegacyEngine` lands second; the new surface runs against it on macOS.
4. The cut lands right after gate 3 is green on the self-hosted macOS queue: Windows, Linux, FFI and web leave
   the branch (`release/1.x` already exists).
5. `ResidentEngine` replaces the legacy one when the goldens and the Mac dev bench match or beat it.
6. `feat/deskref-2` merges to main only when the §0 targets are met and George says so.
