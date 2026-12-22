# Zellij Tab Bar Next-Generation

[![Lint](https://github.com/fulldecent/zellij-tab-bar-ng/actions/workflows/lint.yml/badge.svg)](https://github.com/fulldecent/zellij-tab-bar-ng/actions/workflows/lint.yml) [![Build and test](https://github.com/fulldecent/zellij-tab-bar-ng/actions/workflows/build-test.yml/badge.svg)](https://github.com/fulldecent/zellij-tab-bar-ng/actions/workflows/build-test.yml)

A drop-in replacement for Zellij’s default `tab-bar` plugin. Ribbon tabs on the active Zellij theme. The goal is to become the default tab bar.

Zellij Tab Bar Next-Generation offers:

* Ribbon tabs, a session placard, and a `+` button
* Fully responsive across all terminal widths
* Click a tab to switch to it. Click `+` to open a tab. Double-click a tab to rename it. Double-click empty space to open a tab. Drag a tab to move it
* A nested or ascended session dims the row, as the stock tab bar does

![Ribbon tabs on the default theme: session placard, three tabs, plus button](screenshot.svg)

This is a [Zellij](https://zellij.dev/) plugin and supports Zellij 0.46 or newer.

## Upstream

This plugin compiles against `zellij-tile` 0.46.1. The stock tab bar it follows is Zellij 0.46.1, commit [`af1cb35679f933382fd846325babe1a080508c5c`](https://github.com/zellij-org/zellij/commit/af1cb35679f933382fd846325babe1a080508c5c), at [`default-plugins/bars`](https://github.com/zellij-org/zellij/tree/v0.46.1/default-plugins/bars/src/tab_bar). Current released Zellij is 0.46.1. Unreleased `main` is [`d4dbd0aa3d5de689b466cd35e05f78411162cee0`](https://github.com/zellij-org/zellij/commit/d4dbd0aa3d5de689b466cd35e05f78411162cee0).

A [Nerd Font](https://www.nerdfonts.com/) is required for the slants `` (U+E0BA) and `` (U+E0BC).

## Try it out

1. Select the latest wasm release and install to your plugins folder:

   ```sh
   name="com.github.fulldecent.zellij-tab-bar-ng.wasm"
   base="https://github.com/fulldecent/zellij-tab-bar-ng/releases/latest/download"
   mkdir -p ~/.config/zellij/plugins
   curl -fL -o ~/.config/zellij/plugins/"$name" "$base/$name"
   curl -fL -o ~/.config/zellij/plugins/"${name}.sigstore.jsonl" "$base/${name}.sigstore.jsonl"
   ```

   If you have the `gh` command, verify the file build attestation:

   ```sh
   gh attestation verify ~/.config/zellij/plugins/"$name" \
     -R fulldecent/zellij-tab-bar-ng \
     --bundle ~/.config/zellij/plugins/"${name}.sigstore.jsonl"
   ```

2. Start a new session (or tab if already in Zellij):

   ```sh
   zellij --layout-string 'layout {
       pane size=1 borderless=true {
           plugin location="file:~/.config/zellij/plugins/com.github.fulldecent.zellij-tab-bar-ng.wasm"
       }
       pane
       pane size=1 borderless=true {
           plugin location="status-bar"
       }
   }'
   ```

   Grant `ReadApplicationState`, `ChangeApplicationState`, and `RunActionsAsUser` when Zellij asks. Click that row and press `y`.

3. Click a tab. Click `+`. Double-click a tab to rename it, and double-click empty space to open a tab. Narrow the terminal and watch the hidden tabs become `← +N` and `+N →`.

## Installation

Use [Try it out](#try-it-out) to download the plugin (this also confirms permissions).

Open your `~/.config/zellij/config.kdl` and replace the existing `tab-bar` line with:

```kdl
tab-bar location="file:~/.config/zellij/plugins/com.github.fulldecent.zellij-tab-bar-ng.wasm"
```

Quit and reopen Zellij to load your new tab bar!

If you already have `layouts/default.kdl`, keep `plugin location="tab-bar"` on the top row.

To upgrade: repeat [Try it out](#try-it-out) > step 1, then start a new session.

## Usage

The top row keeps the session placard (`Zellij` and the session name) and a `+` button. Tabs that do not fit collapse to `← +N` / `+N →`. A tab that still does not fit shrinks its name with `…`. Click a tab to switch to it. The switch waits until the double-click window has closed, so the second press still reaches that tab. Click `+` to open a tab. Double-click a tab to rename it. Double-click empty space on the row to open a tab. An overflow chip (`← +N` or `+N →`) switches on the first click. Double-clicking it does not rename a hidden tab. `double_click_tab "none"` turns the rename off. `double_click_empty "none"` turns the new tab off. Any other value, or leaving the key out, keeps the action.

The bar, the session placard, the tab ribbons, and the `+` button come from the session’s existing theme on `ModeUpdate`. An active tab uses the selected ribbon. An inactive tab uses the unselected ribbon. Hover on an inactive tab, or on `+`, uses `ribbon_hover_style()`: the fill is `background` and the text is `base`. When the theme leaves `ribbon_hover` out, the fill stays `ribbon_unselected.emphasis_1` and the text stays `ribbon_unselected.base`. There is no color config in this plugin.

80 columns:

![Ribbon tabs at 80 columns](screenshot.svg)

Mouse over `+`, 80 columns:

![Mouse over the plus button at 80 columns](shots/hover.svg)

Eight tabs, 80 columns. Five names fit. The other three collapse to `+3 →`:

![Eight tabs at 80 columns](shots/overflow.svg)

### Responsive display

A wide terminal keeps every name and the `+` button. A narrower one drops neighbors into `← +N` / `+N →`, then shortens those counts, then shrinks the active name. The visible width never exceeds the screen.

20 columns:

![This tab bar at 20 columns](shots/w20.svg)

40 columns:

![This tab bar at 40 columns](shots/w40.svg)

100 columns:

![This tab bar at 100 columns](shots/w100.svg)

Widths 1 through 100 are covered by `tests/widths.rs`. The pictures are SVG from [Zellij Plugin Snapshot](https://github.com/fulldecent/zellij-plugin-snapshot). The same scenes are in the [gallery](README-RESPONSIVE-GALLERY.md).

### Uninstall

Edit your `~/.config/zellij/config.kdl` again and replace the `tab-bar` line with:

```kdl
tab-bar location="zellij:tab-bar"
```

## Development

Thank you for taking an interest in improving Zellij Tab Bar Next-Generation.

You will need Git, your platform's native build tools and the Rust tooling described in [rust-toolchain.toml](rust-toolchain.toml). We recommend rustup to manage your rust tooling, but install it using your system package manager rather than the dangerous methods on the rustup website ([ref](#references)).

### Linux

On Ubuntu 22.04+ or Debian 12+:

```sh
sudo apt update
sudo apt install git build-essential rustup
```

On Fedora:

```sh
sudo dnf install git gcc rustup
```

If your distribution has no `rustup` package, follow [other rustup installation methods](https://rust-lang.github.io/rustup/installation/other.html).

### macOS

```sh
xcode-select --install
brew install git rustup
```

Homebrew's `rust` formula is a standalone compiler. It does not honor `rust-toolchain.toml`. Use `rustup` instead.

### Windows

```powershell
winget install --exact --id Git.Git
winget install --exact --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install --exact --id Rustlang.Rustup
```

Clone the project and build. On Linux and macOS:

> [!NOTE]
> If you do not require cross compilation, remove the `DYLD_LIBRARY_PATH="..."` part of all commands in this README.

```sh
git clone https://github.com/fulldecent/zellij-tab-bar-ng.git
cd zellij-tab-bar-ng
rustup show
cargo_bin=$(rustup which cargo)
export PATH="$(dirname "$cargo_bin"):$PATH"
export DYLD_LIBRARY_PATH="$(cd "$(dirname "$cargo_bin")/../lib" && pwd)" # macOS only; omit on Linux
cargo check --locked
cargo build --locked
```

In PowerShell:

```powershell
git clone https://github.com/fulldecent/zellij-tab-bar-ng.git
Set-Location zellij-tab-bar-ng
rustup show
$cargo = rustup which cargo
if (-not $cargo) { exit 1 }
$bin = Split-Path $cargo
$env:PATH = "$bin;$env:PATH"
cargo check --locked
cargo build --locked
```

Run this directly with:

```sh
zellij --layout layout/dev.kdl
```

### Testing

```sh
rustup show
cargo_bin=$(rustup which cargo)
export PATH="$(dirname "$cargo_bin"):$PATH"
export DYLD_LIBRARY_PATH="$(cd "$(dirname "$cargo_bin")/../lib" && pwd)" # macOS only; omit on Linux
cargo test --locked --target "$(rustc -vV | sed -n 's/^host: //p')"
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked
```

`cargo test` runs the Rust tests in `src/` and `tests/widths.rs`. The target in [.cargo/config.toml](.cargo/config.toml) is `wasm32-wasip1`, and that wasm cannot run these tests. [tests/snapshot.sh](tests/snapshot.sh) builds the release wasm, runs every script in [shots/](shots/), and exits non-zero unless those bytes match the committed `shots/*.ansi.txt` files. SVG is traced. `diff` does not compare it. The 80-column picture is committed as [screenshot.svg](screenshot.svg) at the repository root. The other pictures are committed beside their YAML scripts.

The host is [Zellij Plugin Snapshot](https://github.com/fulldecent/zellij-plugin-snapshot) 0.2.2. Install that published crate once. `cargo install` compiles it and puts `zellij-plugin-snapshot` on `PATH`. `[dependencies]` and `[dev-dependencies]` link a library into the plugin wasm or into `cargo test`. This host is a command, so those fields leave it uninstalled.

```sh
rustup show
cargo_bin=$(rustup which cargo)
export PATH="$(dirname "$cargo_bin"):$PATH"
export DYLD_LIBRARY_PATH="$(cd "$(dirname "$cargo_bin")/../lib" && pwd)" # macOS only; omit on Linux
cargo install zellij-plugin-snapshot --version 0.2.2 --locked
sh tests/snapshot.sh
```

```sh
npx prettier@latest --check . --write
npx markdownlint-cli@latest "**/*.md" --fix
```

### Releases

Use `fix:`, `feat:` or `BREAKING CHANGE:` in your commit messages. When you push commits to `main`, the release workflow will create a pull request which bumps the version and kicks off a release when you merge.

The [release workflow](.github/workflows/release.yml) uses Release Please's `rust` release type. That pull request bumps the version in [Cargo.toml](Cargo.toml) and [Cargo.lock](Cargo.lock). The package name is `plugin`. `include-component-in-tag: false` keeps the tag `vMAJOR.MINOR.PATCH`. A tag shaped `plugin-v1.2.3` does not pass the publish step.

The released binary is named `com.github.fulldecent.zellij-tab-bar-ng.wasm`.

### Maintenance

The project administrator completes these maintenance tasks each month.

1. Identify external Actions in [.github/workflows](./.github/workflows) and update them when it is safe.
1. Review the Rust toolchain in `rust-toolchain.toml`.
1. Review [zellij-plugin-snapshot](https://github.com/fulldecent/zellij-plugin-snapshot) releases. Update every `cargo install zellij-plugin-snapshot --version` line. Regenerate each `shots/*.ansi.txt` and its SVG when the host output changes. Commit [screenshot.svg](screenshot.svg) at the repository root. Commit the other SVG files beside their YAML scripts.

## Project scope

This tab bar is intended to replace the built-in Zellij tab bar ([`default-plugins/bars` at v0.46.1](https://github.com/zellij-org/zellij/tree/v0.46.1/default-plugins/bars/src/tab_bar)). In this interest, we limit this project only to the following features which we consider to be the highest priority.

* Ribbon tabs, with the active tab kept on screen
* Responsive display that never exceeds the screen
* Theme colors from the active Zellij session for the bar, the placard, the ribbons, and the `+` button

Out of scope:

* No separate color scheme file
* No format-string language or extra widgets
* It does not replace the status bar
* Layouts do not point at an HTTPS plugin URL

## References

1. We use "Title Case" only for proper nouns, this includes the name of our project.
1. We use a workaround so that rustup works without replacing your system Rust programs ([issue](https://github.com/rust-lang/rustup/issues/5025#issuecomment-6869331794)).
1. This project is built based on [best practices documented in zellij-plugin-template](https://github.com/fulldecent/zellij-plugin-template), release v0.5.0.
1. This project is built based on [best practices documented in rust-template](https://github.com/fulldecent/rust-template/), release v1.1.1.
1. This project is built based on [best practices documented in project-template](https://github.com/fulldecent/project-template), release v1.4.1.
1. Zellij offers another installation method that points your layout configuration to an HTTPS URL. We consider that feature wrong and deprecated.
1. We speak of the official rustup installation recommendation as ugly. [Reported upstream](https://github.com/rust-lang/rust/issues/163468).
1. Render snapshots follow [Zellij Plugin Snapshot](https://github.com/fulldecent/zellij-plugin-snapshot) 0.2.2. [tests/snapshot.sh](tests/snapshot.sh) compares every `shots/*.yaml` against `shots/{name}.ansi.txt`. [screenshot.svg](screenshot.svg) is the picture in this README. Other SVG files stay beside their YAML scripts.
1. The fitting rule follows [Zellij’s `default-plugins/bars` tab bar](https://github.com/zellij-org/zellij/tree/v0.46.1/default-plugins/bars/src/tab_bar) at tag `v0.46.1` (MIT): keep the active tab, add neighbors toward the shorter side, and collapse the rest to `← +N` / `+N →`. Column width uses [`unicode-width`](https://docs.rs/unicode-width), as that tab bar does.
1. Zellij 0.45.1 expands `~` in a `file:` plugin location. [Confirmed while shipping zellij-status-bar-ng](https://github.com/fulldecent/zellij-status-bar-ng).
1. Release Please's [`rust` release type](https://github.com/googleapis/release-please/blob/main/docs/customizing.md) bumps [Cargo.toml](Cargo.toml) and [Cargo.lock](Cargo.lock). [`include-component-in-tag: false`](https://github.com/googleapis/release-please/blob/main/docs/manifest-releaser.md) keeps the GitHub tag `vMAJOR.MINOR.PATCH`.
1. The Rust ignore rules in [.gitignore](.gitignore) come from [GitHub's Rust gitignore](https://github.com/github/gitignore/blob/main/Rust.gitignore).
1. This project is released under the [MIT license](./LICENSE.md).
