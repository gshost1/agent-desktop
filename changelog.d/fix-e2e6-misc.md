### Bug Fixes

* Menu paths prove each ancestor menu is open before reading its items, skip pressing menus that are already open, and hydrate lazily materialized items before matching, so a closed menu's partial item list cannot satisfy a path and a disabled nested segment is refused before delivery.
* Text anchors treat a labelled block and its direct label text as one anchor, removing false `LocateAmbiguous` refusals in scoped locator queries.
* macOS launches that request activation verify the process becomes frontmost and retry activation past transient system focus before reporting the open.
