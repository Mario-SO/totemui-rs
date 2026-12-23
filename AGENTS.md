# Notes for coding agents

Follow [CONTRIBUTING.md](CONTRIBUTING.md). It has the commands and the recipe for porting a component. [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) says which internal module does what, and [docs/PORTING.md](docs/PORTING.md) how React ideas translate.

- Look GPUI's API up in the pinned source under `~/.cargo/registry/src/*/gpui-0.3.0`. It changes between releases, and older examples do not compile.
- Several agents may port components at once. Stay in the files of your component. The shared ones you may touch are `internal/`, where you only add, and one line each in `tests/components/main.rs`, `CHANGELOG.md` and the checklist.
- Look at a screenshot before you call a component done.
