# Heartcore Viewer

A small Second Life viewer built around **RLVa**, in Rust on Vulkan.

Heartcore is a modified version of
[Aurora Viewer](https://github.com/Aurora-Viewer/Aurora-Viewer) (started from
its sources of 24 December 2026) and follows
[Firestorm](https://www.firestormviewer.org) for features and RLVa. It keeps
Aurora's renderer and drops most of what Aurora added on top of a Second Life
viewer.

- **RLVa first**: always on, with its own menu for the restrictions,
  exceptions, locks and console. What is
  implemented: [docs/RLVA.md](docs/RLVA.md).
- **Time lock** (Me › Time lock): a text in a file that nobody can open before
  its date, not even you. How it works, and what it cannot do:
  [docs/TIMELOCK.md](docs/TIMELOCK.md).
- **The picture stays**: ray tracing, FSR, LOD fading, GPU culling, PBR.
- **The rest is small**: one way to do each thing. What was kept, removed and
  why: [docs/SCOPE.md](docs/SCOPE.md).

Heartcore is not made, endorsed or supported by the Aurora Viewer team, Linden
Lab or the Firestorm project. Please do not report its problems to them.

## Download

Windows 10 or 11, 64-bit, and a graphics card with Vulkan: the zip of the
[releases page](https://github.com/PycakeSL/Heartcore-Viewer/releases). Unzip
it where you like and start `heartcore-viewer.exe`; there is no installer and
no automatic update: Heartcore says when a new version is out, and its button
opens that page.

This software is not provided or supported by Linden Lab, the makers of Second
Life. What it sends, to whom, and what it keeps on your computer:
[PRIVACY.md](PRIVACY.md). Problems go to the
[issues](https://github.com/PycakeSL/Heartcore-Viewer/issues), security ones as
[SECURITY.md](SECURITY.md) says.

To remove it: Preferences › Language and links › "Remove Heartcore from this
computer", then delete its folder.

## Build

Windows 10 or 11, [Rust](https://rustup.rs) (rustup installs the version
`rust-toolchain.toml` names), the Visual Studio C++ tools and a graphics card
with Vulkan. Linux: [docs/LINUX.md](docs/LINUX.md). macOS:
[docs/MACOS.md](docs/MACOS.md).

```powershell
cargo build --release -p aurora-viewer -p aurora-unlock
./target/release/aurora-viewer.exe
```

The crates and the built executable keep the name `aurora-viewer`, so that
fixes from Aurora can still be merged; `./scripts/package.ps1` makes a folder
to keep or share, where it is called `heartcore-viewer.exe`. `aurora-unlock` is the Unlocker of
the time locks, `heartcore-unlock.exe` in that folder. The window, the
login, the settings and the logs say Heartcore, and none of its files are
shared with an Aurora installed on the same computer.

### Try it without Second Life

```powershell
$env:AURORA_DEMO = "1"
cargo run -p aurora-viewer -- --title "Test"
```

The demo simulates a region on your computer. Its switches are in
[docs/TESTING.md](docs/TESTING.md).

### Versions

The Git tag is the version: `v0.1.0` gives `0.1.0`, and `0.1.0+7.gabcdef123`
means seven commits later. Without a tag the build calls itself `0.0.0`.

`./scripts/release.ps1 -Version 0.1.0` builds the Windows download of a
version (a zip and its SHA-256, in `.scratch/release/`): it leaves the folders
of your computer out of the executable, and publishes nothing.

To publish a version: commit everything, tag the commit (`git tag v0.1.0`), run
that script, unzip the result and try it, push `main` and the tag, then make a
release of the tag on GitHub with the zip and its `.sha256` file.

## Working on it

- [AGENTS.md](AGENTS.md): the rules for AI agents
- [ARCHITECTURE.md](ARCHITECTURE.md): the crates and the modules
- [docs/BRANDING.md](docs/BRANDING.md): the rules of the interface
- `./scripts/check.ps1`: formatting, lint and tests

## Licence

Copyright © 2026 the Aurora Viewer contributors and the Heartcore Viewer
contributors.

Free software under the [GNU General Public License](LICENSE), version 3 or
any later version. Parts are ported from the Second Life viewer, Firestorm and
Alchemy (originally LGPL 2.1): [NOTICE.md](NOTICE.md) has the authors and the
third-party licences.

"Aurora Viewer" and its wolf logo belong to the Aurora Viewer team
([TRADEMARKS.md](TRADEMARKS.md)); Heartcore uses neither as its own. Second
Life® is a trademark of Linden Research, Inc.
