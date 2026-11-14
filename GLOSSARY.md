# Glossary

**Rule**
One architectural check with a stable ID. Given the same project, it always reports the same violations.

**Source**
The published reference a rule is based on, such as a GDQuest guide or a page of the official Godot docs. Every rule cites at least one source.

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
