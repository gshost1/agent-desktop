### Bug Fixes

* Menu paths open and hydrate each ancestor menu before matching the next segment, so lazily materialized nested items resolve instead of reading the closed menu's partial item list, and a disabled nested segment is refused before delivery.
* Text anchors treat a labelled block and its direct label text as one anchor, removing false `LocateAmbiguous` refusals in scoped locator queries.
* macOS launches that request activation verify the process becomes frontmost and retry activation past transient system focus before reporting the open.
* Window-level scrolls scan the window’s live scroll areas and choose the largest visible one that can still move in the requested direction, refusing honestly when every area is clamped, while explicitly targeted scrolls keep their own scroll container.
