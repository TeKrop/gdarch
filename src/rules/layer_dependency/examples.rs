//! The configs and diagrams of the examples on the rule's page.

pub(super) const STACK: &str = r#"[[rules.layer-dependency.layers]]
name = "ui"
paths = ["ui"]

[[rules.layer-dependency.layers]]
name = "gameplay"
paths = ["gameplay"]

[[rules.layer-dependency.layers]]
name = "data"
paths = ["data"]
"#;

pub(super) const STACK_DIAGRAM: &str = r#"flowchart TB
    accDescr: Three layers from top to bottom: ui, gameplay and data. ui/hud.gd names gameplay/player.gd, and player.gd names data/stats.gd, which passes. stats.gd naming player.gd, a layer above it, is flagged.
    subgraph ui["Layer ui"]
        hud["ui/hud.gd"]:::script
    end
    subgraph gameplay["Layer gameplay"]
        player["gameplay/player.gd"]:::script
    end
    subgraph data["Layer data"]
        stats["data/stats.gd"]:::script
    end
    hud compile1@-->|class-ref| player
    player compile2@-->|class-ref| stats
    stats compile3@-.->|"class-ref (flagged)"| player
"#;

pub(super) const INDEPENDENT: &str = r#"[[rules.layer-dependency.layers]]
name = "features"
paths = ["features/*/"]
independent = true

[[rules.layer-dependency.layers]]
name = "shared"
paths = ["shared"]
"#;

pub(super) const INDEPENDENT_DIAGRAM: &str = r#"flowchart TB
    accDescr: The independent layer features holds shop.gd and inventory.gd, and both name shared/money.gd, which passes. shop.gd naming inventory.gd, its neighbor in the independent layer, is flagged.
    subgraph features["Layer features, independent"]
        shop["features/shop/shop.gd"]:::script
        inventory["features/inventory/inventory.gd"]:::script
    end
    subgraph shared["Layer shared"]
        money["shared/money.gd"]:::script
    end
    shop compile1@-->|class-ref| money
    inventory compile2@-->|class-ref| money
    shop compile3@-.->|"class-ref (flagged)"| inventory
"#;

pub(super) const DEEPEST: &str = r#"[[rules.layer-dependency.layers]]
name = "ui"
paths = ["ui"]

[[rules.layer-dependency.layers]]
name = "debug"
paths = ["ui/debug"]
"#;

pub(super) const DEEPEST_DIAGRAM: &str = r#"flowchart TB
    accDescr: Layer ui holds ui/hud.gd and layer debug holds ui/debug/overlay.gd, a deeper folder. hud.gd preloading overlay.gd passes, and overlay.gd naming hud.gd is flagged.
    subgraph ui["Layer ui"]
        hud["ui/hud.gd"]:::script
    end
    subgraph debug["Layer debug"]
        overlay["ui/debug/overlay.gd"]:::script
    end
    hud compile1@-->|preload| overlay
    overlay compile2@-.->|"class-ref (flagged)"| hud
"#;
