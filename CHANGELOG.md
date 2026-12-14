# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/upwell-rs/vetter/compare/v0.2.0-pre.1...v0.2.0) - 2026-12-14

Includes the changes of 0.2.0-pre.1.

### Added

- [**breaking**] validate through one violations walk and stream async violations ([#23](https://github.com/upwell-rs/vetter/pull/23))
- *(async)* [**breaking**] stream violations as checks finish ([#18](https://github.com/upwell-rs/vetter/pull/18))
- *(core)* [**breaking**] validate through one violations walk ([#15](https://github.com/upwell-rs/vetter/pull/15))

### Other

- *(deps)* replace the yanked serde 1.0.229 in the lockfile ([#21](https://github.com/upwell-rs/vetter/pull/21))
- *(async)* keep fail-fast and collect-all futures linear in the number of checks ([#20](https://github.com/upwell-rs/vetter/pull/20))
- *(bench)* split the benches into timing, alloc and overview, with baseline tooling ([#16](https://github.com/upwell-rs/vetter/pull/16))

## [0.2.0-pre.1](https://github.com/upwell-rs/vetter/compare/v0.1.0...v0.2.0-pre.1) - 2026-12-14

### Added

- *(async)* [**breaking**] stream violations as checks finish ([#18](https://github.com/upwell-rs/vetter/pull/18))
- *(core)* [**breaking**] validate through one violations walk ([#15](https://github.com/upwell-rs/vetter/pull/15))

### Other

- *(deps)* replace the yanked serde 1.0.229 in the lockfile ([#21](https://github.com/upwell-rs/vetter/pull/21))
- *(async)* keep fail-fast and collect-all futures linear in the number of checks ([#20](https://github.com/upwell-rs/vetter/pull/20))
- *(bench)* split the benches into timing, alloc and overview, with baseline tooling ([#16](https://github.com/upwell-rs/vetter/pull/16))

## [0.1.0](https://github.com/upwell-rs/vetter/releases/tag/v0.1.0) - 2026-12-07

### Added

- add the derive feature and the support code its expansion calls
- *(macros)* add the vetter-macros proc-macro crate
- *(macros)* add the vetter-macros-core crate and its attribute model
- *(async)* add async validators, ValidateAsync and runtime-free joins
- *(forward)* validate through references, pointers, Option, sequences and maps
- *(error)* add PathKey for map keys in paths
- *(rule)* add the pattern rule behind the regex feature
- *(rule)* add the range, length, one_of, non_empty and custom rules
- *(measure)* add Len and Compare for owned and borrowed values
- add the Validate and RuleTable traits
- *(error)* add paths, ValidationError and ValidationErrors
- add the Rule, Validator and Resolve contracts
- *(error)* add error kinds, codes, constraints and error sets

### Other

- *(release)* release through release-flow from release branches ([#11](https://github.com/upwell-rs/vetter/pull/11))
- add an example that walks through validating an order ([#10](https://github.com/upwell-rs/vetter/pull/10))
- add compile-fail cases for each #[validate] misuse
- set up the vetter workspace, tooling and CI
- add the validation-core plan and design notes
- init
