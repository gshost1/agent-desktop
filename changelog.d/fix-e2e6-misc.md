### Bug Fixes

* Menu paths press a closed menu-bar item even when its menu element is materialized lazily, re-resolve rebuilt menu elements while opening, prove each ancestor menu is open before reading its items, and hydrate lazily materialized items before matching, so a closed menu's partial item list cannot satisfy a path and a disabled nested segment is refused before delivery.
* Menu-path resolution and final-item press failures after a menu-bar or nested submenu opener was pressed report uncertain delivery rather than a safe pre-delivery refusal, and menu cancellation uses its own bounded budget even when the command deadline is already spent.
* Text anchors treat a labelled block and its direct label text as one anchor, removing false `LocateAmbiguous` refusals in scoped locator queries.
* macOS launches that request activation verify the process becomes frontmost and retry rejected activation requests for the caller's full activation budget, so transient system focus does not end an open after 500 ms.
* Window-level scrolls scan the window's live scroll areas and choose the largest visible one that can still move in the requested direction, refusing honestly when every area is clamped, while explicitly targeted scrolls keep their own scroll container.
