### Bug Fixes

* A scroll area, group or table that carries a ref only to scroll now projects as a block that keeps its ref and its text, so static text inside it shows in the model and `wait --text` finds it
* A text item whose label and value differ (a status readout) shows `label: value`, so `read` prints both and `wait --text` matches either
