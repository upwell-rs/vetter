# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.0.0](https://github.com/upwell-rs/vetter/releases/tag/v0.0.0) - 2026-12-07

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
