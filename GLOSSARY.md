# Glossary

**Rule**
One architectural check with a stable ID. Given the same project, it always reports the same violations. A rule is either a built-in rule or a project rule.

**Source**
The published reference a built-in rule is based on, such as a GDQuest guide or a page of the official Godot docs.

**Preset**
A named bundle of rules, with default settings, that a user can enable in one line.

**Threshold**
A number a rule compares against, such as a maximum fan-out. Each rule has a default and the user can override it.

**Violation**
One place in the project where a rule's check fails.

**Suppression**
A note placed next to a violation in the user's code that tells the tool to ignore that one violation of that one rule.

**Baseline**
A recorded snapshot of a project's existing violations. Violations in the baseline don't fail a check, and new ones do.

**Built-in rule**
A rule that ships with the tool and cites at least one source.

**Project rule**
A rule a user writes for their own project. It carries examples of code it must and must not flag, and the tool checks those examples. It cites no source.
