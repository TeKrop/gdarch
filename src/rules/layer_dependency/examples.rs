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

pub(super) const ALSO_USE: &str = r#"[[rules.layer-dependency.layers]]
name = "ui"
paths = ["ui"]

[[rules.layer-dependency.layers]]
name = "gameplay"
paths = ["gameplay"]
also_use = ["ui"]

[[rules.layer-dependency.layers]]
name = "data"
paths = ["data"]
"#;

pub(super) const ALSO_USE_DIAGRAM: &str = r#"flowchart TB
    subgraph ui["Layer ui"]
        menu["ui/pause_menu.gd"]:::script
    end
    subgraph gameplay["Layer gameplay, also_use ui"]
        level["gameplay/level.gd"]:::script
    end
    subgraph data["Layer data"]
        save["data/save.gd"]:::script
    end
    level compile1@-->|preload| menu
    save compile2@-.->|"preload (flagged)"| menu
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
    subgraph ui["Layer ui"]
        hud["ui/hud.gd"]:::script
    end
    subgraph debug["Layer debug"]
        overlay["ui/debug/overlay.gd"]:::script
    end
    hud compile1@-->|preload| overlay
    overlay compile2@-.->|"class-ref (flagged)"| hud
"#;
