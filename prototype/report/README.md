# Report prototype, never merged

Throwaway page for [#34](https://github.com/TeKrop/gdarch/issues/34). The verdict is in that issue: layout B, "Workbench".

teklondike's repository is private, so its data and the built page are left out. To build the page again:

```sh
GDARCH_DUMP=$PWD/prototype/report/teklondike.json cargo run -- check ~/workspace/teklondike
python3 prototype/report/build.py
```

Then open `prototype/report/gdarch-report.html`. The arrow keys switch between the three layouts.

`src/prototype_dump.rs` writes the analyzed project as JSON. `vendor/` holds Cytoscape.js 3.35.0 and cytoscape-dagre 4.1.0, both MIT.
