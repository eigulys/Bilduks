# Contributing

## Commits

- **Format**: [Conventional Commits](https://www.conventionalcommits.org/), `type(scope): summary`, with `!` after the type for a breaking change.
- **Types**: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, `style`, `revert`.
- **Scope and body**: a short scope (a crate or area). A body only when the why is not obvious, wrapped at 72 columns.
- **Checked**: by the `conventional` check. Versions and release notes are generated from the commits.

## Branches and pull requests

- **Work**: on `feature/<name>`, one worktree per branch in `.claude/worktrees/<name>`.
- **Into `dev`**: a pull request, squash-merged. Its title is the Conventional Commit.
- **Drafts**: longer work opens as a draft pull request, marked ready once its testing is done. Short work goes from a local branch straight to a ready pull request.
- **Issues**: for features, bug reports and work spanning several pull requests or repos. The pull request links it with `Closes #N`.
- **No issue**: small fixes, docs, chores and dependency bumps go straight to a pull request with a conventional title.
- **Larger work**: one tracking issue with sub-issues or a checklist, in dreist-commons when it spans repos. No project board.
- **Rules**: `dev` and `main` take changes only through pull requests with green checks.
- **Dependabot**: targets `dev`. Patch and minor updates merge on their own when green, majors and submodule bumps wait for a review.
- **Actions**: pinned to a commit SHA with the version in a comment. Dependabot bumps both.
- **Dependency checks**: `cargo deny check` (deny.toml) runs on every pull request.

## Checks

Run them before pushing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/uigen/uigen.py --check
```

- **Python**: `python3 -m pip install -r scripts/requirements.txt` once, for the generated assets check.
- **CI**: pull requests into `dev` run `checks` and `linux-build` (builds, tests and bundles on Linux). The release pull request and the release also run `macos`.
- **Docs only**: a pull request that changes only Markdown skips the build and test jobs. A skipped job counts as passed.
- **CodeQL**: runs on every pull request into `dev` and `main`.
- **Goldens**: `commons/crates/*/tests/golden/` and `crates/dreist-editor/tests/golden/screens.txt` stay identical unless a change means to alter them.
- **Updating goldens**: `UPDATE_GOLDEN=1`, and say why in the commit.

## Development

```bash
scripts/build.sh                  # target/bundled/Dreist.{app,vst3,clap}; --debug, --install
cargo run -p dreist-plugin --features standalone --bin dreist-standalone --release
DREIST_UI=$PWD/assets/ui DREIST_RESOURCES=$PWD/assets/factory cargo test --manifest-path commons/Cargo.toml --workspace
```

- **Resources**: found through `DREIST_RESOURCES` / `DREIST_UI`, the bundle, then `assets/`.
- **Content**: tests that need the original's content packs skip without them (`DREIST_CONTENT` sets the location).
- **Code style**: `cargo fmt` (200 columns) and clippy clean.
- **Behaviour**: matches the original. Cite reverse-engineering evidence by `[re:xxxxxx]` tag.
- **Names**: no original product or vendor names outside README files.
- **Audio path**: does not allocate once warmed up (`realtime.rs`, `fx_realtime.rs`).
- **Files**: file code returns `Result` and degrades on damaged files.

## Behaviour changes

- **One concern**: a refactor, a behaviour change and a performance change stay in separate pull requests.
- **Characterise first**: render the project you are changing with the current build (`dreist-render`) and keep that WAV as the reference.
- **Refactor**: the new build nulls against the kept WAV (`dreist-nulltest`); any difference is a bug.
- **Intended change**: update the golden or the reference WAV, and say why in the commit.
- **Layer**: the crate that owns the decision takes the change (`dreist-formats`, then `dreist-dsp` / `dreist-engine`, then the editor, then the plugin); shared behaviour belongs in dreist-commons.
- **Performance**: record the baseline before touching the code (`--debug --debug-json --play` with `--fail-on-late 0`, `DREIST_GUI_STATS=1` for the editor) and compare on the same machine and load.

## UI

- **Generated**: everything in `assets/ui` comes from `scripts/uigen/uigen.py` (versions in `scripts/requirements.txt`).
- **Edits**: change the generator, never the generated files. `--check` fails when they are stale.
- **Look**: layouts, sizes and labels follow the original's skin. Graphics are Dreist's own vector art.

## Releases

- **Release**: when `dev` is ready, a pull request from `dev` into `main`, merged with a merge commit. Its `release-version` check shows the version it releases and sets the title to `chore(release): vX.Y.Z` (or `chore: sync dev into main (no release)`).
- **Version**: from the commits since the last tag: fix → patch, feat → minor, breaking → major (minor while on 0.x). `Release-As: X.Y.Z` in the release pull request or a commit sets it.
- **Releasable**: feat, fix, perf, refactor, revert, breaking and dependency commits. `ci`, `docs`, `test`, `style` and other commits alone release nothing.
- **Automatic**: the merge tags `vX.Y.Z`, builds macOS, Windows and Linux and publishes the GitHub release, with the changes since the last tag as its notes.
- **Changes**: on the [Releases](https://github.com/koeves/dreist/releases) page. There is no changelog file.
- **`dev` follows `main`**: after the merge, `dev` is fast-forwarded to `main` (the `DEV_SYNC_KEY` deploy key), or `main` is merged into `dev` when `dev` has moved on. A sync pull request opens only when that merge conflicts.
- **Versions in the repository**: `Cargo.toml` keeps `0.0.0`. Release builds take the tag's version, builds from `dev` the last tag and the commits since (`0.3.0+5`).
- **Rebuild assets**: `gh workflow run release.yml --ref <tag> -f tag=<tag> -f upload=true`.

## dreist-commons

- **Submodule**: the shared crates are at `commons`. Clone with `--recursive`.
- **Changes**: land in dreist-commons first, then bump the pointer here as `build: dreist-commons <sha or vX.Y.Z>`.
- **One app's behaviour**: stays behind its profile or opt-in style attributes. Run both apps' tests against the change.
- **Releases**: `commons` must be at a dreist-commons release tag. Release dreist-commons first.

## Builds

- **Signing**: `scripts/build.sh` signs ad hoc on macOS. `DREIST_SIGN_IDENTITY` (Developer ID) signs with the hardened runtime, `DREIST_NOTARY_PROFILE` also notarises.
- **Release builds**: unsigned on every system.
- **Third-party notices**: `THIRD_PARTY_NOTICES.md` is generated by `python3 scripts/notices.py`. CI runs `--check`.
