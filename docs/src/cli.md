# 💻 Command line

Each section is what `--help` prints.

## `gdarch`

<pre class="help"><span class="heading">Usage:</span> <span class="literal">gdarch</span> <span class="placeholder">[OPTIONS]</span>
       <span class="literal">gdarch</span> <span class="placeholder">&lt;COMMAND&gt;</span>

<span class="heading">Commands:</span>
  <span class="literal">check</span>  Check a project's architecture
  <span class="literal">init</span>   Write a starter `gdarch.toml` next to `project.godot`
  <span class="literal">rule</span>   List the built-in rules, or print one rule's page
  <span class="literal">help</span>   Print this message or the help of the given subcommand(s)

<span class="heading">Options:</span>
      <span class="literal">--schema-version</span>  Print the version of the `--format json` document's schema
  <span class="literal">-h</span>, <span class="literal">--help</span>            Print help
  <span class="literal">-V</span>, <span class="literal">--version</span>         Print version
</pre>

## `gdarch check`

<pre class="help">Check a project's architecture

<span class="heading">Usage:</span> <span class="literal">gdarch check</span> <span class="placeholder">[OPTIONS]</span> <span class="placeholder">[PATHS]...</span>

<span class="heading">Arguments:</span>
  <span class="placeholder">[PATHS]...</span>
          Files and folders to report on. The whole project is still analyzed

<span class="heading">Options:</span>
      <span class="literal">--config</span><span class="placeholder"> </span><span class="placeholder">&lt;CONFIG&gt;</span>
          The config file to use instead of `gdarch.toml`

      <span class="literal">--format</span><span class="placeholder"> </span><span class="placeholder">&lt;FORMAT&gt;</span>
          How to write the violations

          Possible values:
          - <span class="literal">concise</span>: One line per violation
          - <span class="literal">regular</span>: Each violation, then its related lines indented below
          - <span class="literal">full</span>:    Snippets with carets, and every dependency inside a tangle
          - <span class="literal">github</span>:  GitHub Actions annotations
          - <span class="literal">json</span>:    One versioned document, with baselined violations kept
          
          [default: regular]

  <span class="literal">-h</span>, <span class="literal">--help</span>
          Print help (see a summary with '-h')

Analyzes the whole project, then reports the violations that touch the given
paths, or every violation with no path. Exits 1 when a violation is an error,
and 2 when the check can't run.

<span class="heading">Examples:</span>
  <span class="literal">gdarch check</span>                   Check the project in the current folder
  <span class="literal">gdarch check scenes/player.gd</span>  Report only what touches one file
  <span class="literal">gdarch check --format github</span>   Write GitHub Actions annotations
</pre>

## `gdarch init`

<pre class="help">Write a starter `gdarch.toml` next to `project.godot`

<span class="heading">Usage:</span> <span class="literal">gdarch init</span> <span class="placeholder">[PATH]</span>

<span class="heading">Arguments:</span>
  <span class="placeholder">[PATH]</span>
          A path inside the project
          
          [default: .]

<span class="heading">Options:</span>
  <span class="literal">-h</span>, <span class="literal">--help</span>
          Print help (see a summary with '-h')

Writes `gdarch.toml` with `preset = "recommended"` next to the `project.godot`
that PATH is in. It never overwrites an existing file.

<span class="heading">Examples:</span>
  <span class="literal">gdarch init</span>             Write the config of the project in the current folder
  <span class="literal">gdarch init ../my-game</span>  Write the config of another project
</pre>

## `gdarch rule`

<pre class="help">List the built-in rules, or print one rule's page

<span class="heading">Usage:</span> <span class="literal">gdarch rule</span> <span class="placeholder">[ID]</span>

<span class="heading">Arguments:</span>
  <span class="placeholder">[ID]</span>
          The rule to print, such as `dependency-cycle`

<span class="heading">Options:</span>
  <span class="literal">-h</span>, <span class="literal">--help</span>
          Print help (see a summary with '-h')

Reads no project and no config, so the list holds only the built-in rules.

<span class="heading">Examples:</span>
  <span class="literal">gdarch rule</span>                   List the built-in rules
  <span class="literal">gdarch rule dependency-cycle</span>  Print the page of one rule

<span class="heading">Built-in rules:</span>
  rule                      family       presets              default
  allowed-autoloads         coupling     none                 off
  dependency-cycle          coupling     recommended, strict  error
  editable-children         node access  strict               off
  fan-in                    coupling     strict               off
  fan-out                   coupling     strict               off
  folder-cycle              coupling     recommended, strict  error
  foreign-node-access       node access  strict               off
  layer-dependency          boundaries   recommended, strict  error
  local-bus-signal          signals      strict               off
  long-node-path            node access  strict               off
  missing-resource-path     boundaries   recommended, strict  error
  node-path-leaves-scene    node access  recommended, strict  error
  node-search               node access  strict               off
  port-only-use             boundaries   recommended, strict  error
  private-member-access     boundaries   strict               off
  protected-use             boundaries   recommended, strict  error
  public-interface          coupling     strict               off
  root-node-access          node access  recommended, strict  error
  scene-inheritance-depth   coupling     strict               off
  script-inheritance-depth  coupling     strict               off
  signal-bubbling           signals      recommended, strict  error
  signal-by-name            signals      recommended, strict  error
  static-var                coupling     strict               off
  upward-node-access        node access  recommended, strict  error
</pre>
