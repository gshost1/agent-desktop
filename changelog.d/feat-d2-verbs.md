### BREAKING CHANGES

* The command line is now deskref's 14 verbs (`open`, `snap`, `click`, `fill`, `type`, `select`, `check`, `uncheck`, `press`, `scroll`, `find`, `read`, `wait`, `do`) with tabref's target words (`e5`, `"Save"`, `button "Save"`, `nth N`, `in "<text>"`, `after "<text>"`) plus `menu "File > Export"`; the 61 agent-desktop commands, `batch`, the generic MCP server, the CDP web channel and `launch --cdp` are gone, and the 1.x binary stays the way to run them.

### Features

* `deskref` with no arguments prints a 1.2 KB usage text, the only documentation an agent needs; `deskref help more` lists the rare flags.
