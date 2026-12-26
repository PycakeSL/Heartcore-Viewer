# Heartcore Viewer on macOS

Heartcore publishes no macOS build: build it from its sources
([below](#building-from-source)), for Apple Silicon Macs (M1 and later). It
draws through Metal, Apple's graphics API. The code is Aurora Viewer's;
Heartcore's own changes are only tested on Windows.

## Requirements

- A Mac with Apple Silicon (M1, M2, M3, M4 or later). Intel Macs are not
  supported.
- macOS 13 Ventura or later. The renderer draws every texture through
  Metal 3, which Apple ships from macOS 13 on: on macOS 12 Monterey the
  viewer cannot start, even on Apple Silicon. Every Apple Silicon Mac can
  be updated to a newer macOS, free of charge.

## Graphics defaults

On a Retina Mac the world is drawn at the display's logical resolution
(50% on a 2× display, 67% on 1.5×) and upscaled, while the interface and
HUDs stay sharp and saved photos keep their full resolution. This follows
the Legacy Viewer's `RenderHiDPI 0` default and is the setting that gains
the most frame rate on a Mac. Preferences › Graphics › Smoothness has the
**Match the display** switch; turn it off to choose the percentage. A new
Mac profile also starts from the Legacy Viewer's Mac Mid-High values (no
shadows or ambient occlusion, FXAA, manual reflection probes), shown as
"Mid-High (recommended for this Mac)" under the quality levels.

## Start the viewer

Build the application, move it to Applications and open it. The first time
voice chat opens the microphone, macOS asks whether Heartcore Viewer may use
it: allow it to speak in voice chat (you can change it later in **System
Settings › Privacy & Security › Microphone**).

## Game Mode

Heartcore Viewer declares itself as a game to macOS, so macOS turns on its
Game Mode automatically when the viewer is in native full screen on Apple
Silicon with macOS 14 Sonoma or later. To enter full screen, move the
pointer over the green button in the title bar and choose **Enter Full
Screen**, or press Control+Command+F; maximizing the window (double-clicking
the title bar, or the **Zoom** command) does not enter full screen. The Game
Mode notice and the game controller icon in the menu bar confirm that it is
on; the icon's menu also turns it off for the game. Game Mode gives the
viewer priority over background work and lowers the latency of Bluetooth
controllers and headphones.

Game Mode belongs to the installed application: running a bare
`aurora-viewer` executable from a terminal has no application bundle, so
macOS cannot offer it there.

## Low Power Mode and heat

Heartcore Viewer follows two things macOS tells it:

- **Low Power Mode** (System Settings › Battery on a MacBook): while it
  is on, the viewer draws 30 frames per second at most.
- **Heat** (experimental, off by default): when macOS reports that the Mac
  is running hot, the viewer draws 30 frames per second at most so that
  the Mac can cool down before macOS slows it, and 15 at most if the heat
  becomes critical. The limit stays for two more minutes while the Mac is
  still warm, so that the frame rate does not swing up and down.

Only the frame rate changes: the picture keeps the quality you chose. A
notification says so the first time each happens, and **Preferences ›
Graphics › Smoothness** has a switch and a rate for each ("Limit in Low
Power Mode", on by default, and "Limit when the computer runs hot", which
you turn on yourself). The line under them says when a limit is in force.

## Keyboard

Keyboard shortcuts follow the Legacy Viewer. **Command and Control both
trigger them** (Command+S and Control+S; Command+W and Control+W close the
front window; Command+Shift+W and Control+Shift+W close every window).
The mouse keeps the two keys apart: Control-click is not Command-click,
and Command does not change the camera wheel.

**Command-click on the world is a right click**, as in Firestorm and the
Second Life viewer: it opens the menus. Command-drag orbits the camera, as a
right-drag does in Heartcore. In the windows Command-click picks several rows of
a list, and the poser and the animation editor keep it while they are open. A
two-finger click is a right click everywhere.

A few shortcuts are labeled with the Control key (⌃), the same list as the
Legacy Viewer: Nearby Chat (⌃H), Conversations (⌃T), the World Map (⌃M),
Highlight Transparent (⌃⌥T), Save photo to disk (⌃`). Command runs those too,
except Nearby Chat and the World Map: macOS keeps Command+M for minimizing,
so the World Map stays Control+M. Command+H hides the application, as it
does in the Legacy Viewer, and Control+H opens Nearby Chat (or brings it
forward, or closes it when it is already in front). The others are labeled
with Command (⌘), then Option (⌥) and Shift (⇧).

The native **Window** menu holds the standard macOS actions: **Minimize**
(Command+M) minimizes the viewer to the Dock, and **Enter Full Screen**
(Control+Command+F) enters or leaves native full screen, the same as the
green button, as in the Legacy Viewer.

Text fields accept both keys for copy, paste, undo and the rest.
Select All is Command+A (or Control+A). Command+Shift+A still opens People,
as in the Legacy Viewer, even while a field is focused.
In the Conversations window, **Control+Tab** and **Control+Shift+Tab** go to
the next and previous conversation. Option+Left/Right moves by word in its
field, while Option+Up/Down still cycles conversations and Command+Left/Right
stays the start or end of the line.
**Command+Q** asks before quitting, like the close button of the window.
macOS takes Command+Q and Command+H before the viewer sees them. The Quit
item is answered here; Command+H stays Hide.

## Web pages and video

Web pages and video in the world need the media plugins, which are not part
of the application: the first time they are needed, the viewer asks before
it downloads Aurora Viewer's media plugins pack (about 335 MB) into the
`media-plugins` folder of its settings (table below), once. "Not now" leaves
a Download button in Preferences › Sound and voice › Media and where the page
would show. A Legacy Viewer installed on the Mac can
lend its plugins instead: in **Preferences › Media**, type the path of its
application (its `.app` in `/Applications`) as the plugins folder.

## Files

| What | Where |
|---|---|
| Settings, logs | `~/Library/Application Support/org.Heartcore.HeartcoreViewer` |
| Cache | `~/Library/Caches/org.Heartcore.HeartcoreViewer` |
| Saved passwords | the macOS keychain (Keychain Access) |

To see these folders in the Finder: **Go › Go to Folder…** (Cmd+Shift+G) and
paste the path.

## Not on macOS yet

- Opening `secondlife://` links from a web browser.
- The crash window.

## Building from source

Install Apple's command line tools and Rust, then build:

```bash
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cd Heartcore-Viewer   # your copy of the sources
cargo build --release --locked -p aurora-viewer -p aurora-unlock
./target/release/aurora-viewer
```

`AURORA_DEMO=1 ./target/release/aurora-viewer` starts the offline demo,
without the network. To build the application itself, run `pwsh ./scripts/package-macos.ps1 -Exe target/release/aurora-viewer -Out "Heartcore Viewer.app"`
(PowerShell 7: `brew install powershell`). The same PowerShell runs the local
checks: `pwsh -File ./scripts/check.ps1` (formatting, clippy, tests).
