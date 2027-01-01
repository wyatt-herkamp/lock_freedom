# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0](https://github.com/wyatt-herkamp/lock_freedom/compare/0.1.1...0.2.0) - 2027-01-01

### Added

- Expose Owned Alloc

### Fixed

- [**breaking**] Resolve Miri failures and soundness bugs ([#13](https://github.com/wyatt-herkamp/lock_freedom/pull/13))

### Performance

- Add more benchmarks

### Maintenance

- Readme update
- *(ci)* Publish master docs to GitHub Pages ([#14](https://github.com/wyatt-herkamp/lock_freedom/pull/14))
- *(ci)* Add cargo fmt
- *(ci)* More CI improvements
- Update to rust edition 2024
- Format toml files
- Rust Version Update and setup Release Plz

### Other

- Restore no_std builds and expose SPSC and MPSC with alloc ([#10](https://github.com/wyatt-herkamp/lock_freedom/pull/10))
- Upgrade Criterion

## [0.1.1] - 2025-11-19
- Initial Fork Release
