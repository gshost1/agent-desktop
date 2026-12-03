### Bug Fixes

* Scan deferred macOS list rows for locator evidence and hydrate only rows that can affect uniqueness or search results.
* Fail closed when locator scan evidence is incomplete, including truncated chrome outside deferred rows.
* Keep scoped locators, check/select role reads, wait --gone refusals, and scroll --until visibility checks correct on scan-backed reads.
