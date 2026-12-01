### Bug Fixes

* `scroll … in "<label>"` now finds labelled tables and outlines, using the same scrollable-block rule as the window's main scroll area
* A scroll now reports whether its area moved and whether it reached its end (macOS reads the area before and after, again briefly when an animated page has not started), so `scroll --until` keeps going while the area moves and `--to-end` stops at the end instead of failing on the last refused page
