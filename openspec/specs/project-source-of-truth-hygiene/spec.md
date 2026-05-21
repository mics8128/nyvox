# project-source-of-truth-hygiene Specification

## Purpose
TBD - created by archiving change clean-recognition-docs-and-specs. Update Purpose after archive.
## Requirements
### Requirement: Current Source-of-Truth Text
The project source of truth SHALL NOT retain known-stale documentation, comments, or OpenSpec Purpose text that describes implemented behavior as future-only or leaves archived placeholder wording in active specs.

#### Scenario: Stale recognition documentation is found
- **WHEN** a standalone document conflicts with current implemented recognition behavior and is not referenced by active source-of-truth material
- **THEN** the document SHALL be removed instead of preserved as misleading guidance

#### Scenario: Archived spec purpose remains placeholder text
- **WHEN** an active OpenSpec capability spec contains generated archive placeholder Purpose text
- **THEN** the Purpose SHALL be replaced with a concise description of the capability's current responsibility

#### Scenario: Code comments describe implemented paths as future-only
- **WHEN** comments describe an implemented runtime integration path as future-only
- **THEN** the comments SHALL be refreshed to describe the current integration point without changing runtime behavior

