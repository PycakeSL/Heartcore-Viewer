# Heartcore Viewer on Linux

Heartcore publishes no Linux build: build it from its sources
([below](#building-from-source)). The code is Aurora Viewer's, which is tested
on Arch Linux and CachyOS; Heartcore's own changes are only tested on Windows.

## Requirements

- A 64-bit PC (x86-64) and a graphics card with a **Vulkan** driver.
- A recent distribution: the viewer is built on Ubuntu 24.04 and needs glibc
  2.39 or later (Arch, CachyOS, Manjaro, Fedora 40 or later, Ubuntu 24.04 or
  later, Debian 13…).
- X11 or Wayland, and PipeWire, PulseAudio or ALSA for the sound. When a
  PipeWire (with `pipewire-pulse`) or PulseAudio server runs, the viewer
  plays and records through it, so its own sinks and sources appear in
  Preferences; otherwise it uses ALSA directly. No extra package is needed.

## 1. Install the system packages

The viewer itself needs Vulkan, the sound and the windowing libraries. Web
pages, YouTube and video on media faces also need the libraries of the
built-in browser and **GStreamer** for video, as in the Legacy Viewer.

**Arch Linux, CachyOS, Manjaro**

```bash
sudo pacman -S --needed vulkan-icd-loader alsa-lib libxkbcommon wayland libx11 libxcursor libxrandr libxi \
  gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-plugins-ugly gst-libav \
  nss nspr at-spi2-core libcups libxcomposite libxdamage mesa pango cairo
```

**Debian, Ubuntu**

```bash
sudo apt install libvulkan1 libasound2t64 libxkbcommon0 libwayland-client0 libx11-6 libxcursor1 libxrandr2 libxi6 \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-plugins-ugly gstreamer1.0-libav \
  libnss3 libatk-bridge2.0-0t64 libcups2t64 libxcomposite1 libxdamage1 libgbm1 libpango-1.0-0 libcairo2
```

Plus the Vulkan driver of your graphics card if it is not there yet:
`vulkan-radeon` (AMD), `vulkan-intel` (Intel) or the NVIDIA driver on Arch;
`mesa-vulkan-drivers` or the NVIDIA driver on Debian and Ubuntu.

Optional: `zenity` draws the box that says the graphics card is not
responding, and the file picker when no desktop portal offers one. Without
it, no box opens: the viewer keeps waiting for the card, and the window's
close button still closes it.

## 2. Make the package

After the [build](#building-from-source), PowerShell 7 puts the viewer, its
desktop entry and icon, its licences and the README in one folder:

```bash
pwsh ./scripts/package.ps1 -Exe target/release/aurora-viewer -Out ~/.local/opt/heartcore-viewer
```

## 3. Start the viewer

```bash
~/.local/opt/heartcore-viewer/heartcore-viewer
```

The first start puts the viewer in your desktop's menu, with its icon in
the panel, the dock and the task switcher: it writes its desktop entry
(`~/.local/share/applications/heartcore-viewer.desktop`, with the viewer's
path) and its icon (`~/.local/share/icons/hicolor/scalable/apps/heartcore-viewer.svg`),
under `$XDG_DATA_HOME` instead of `~/.local/share` when you set that to an
absolute path.
If you move the folder, the next start points the entry to the new place,
and a deleted or outdated icon is put back. An `heartcore-viewer.desktop` you
installed yourself is left as it is (delete it to let the viewer manage
it); when a distribution's package installed later brings its own entry,
the viewer removes the one it wrote so the package's answers. Deleting the
two files does not take the viewer out of the menu for good: the next start
writes them again. To keep it out, put your own entry in place, which the
viewer never touches:

```bash
# the viewer ignores a relative XDG_DATA_HOME, as the XDG specification says
case "${XDG_DATA_HOME-}" in /*) data="$XDG_DATA_HOME" ;; *) data="$HOME/.local/share" ;; esac
mkdir -p "$data/applications"
entry="$data/applications/heartcore-viewer.desktop"
# an entry of your own is kept: add Hidden=true to it instead. A link to a
# missing file is yours too: remove the link and run this again
if { [ -e "$entry" ] || [ -L "$entry" ]; } && ! grep -qsE '^[[:space:]]*X-Heartcore-Managed=true[[:space:]]*$' "$entry"; then
  echo "Your own $entry is kept: add Hidden=true to it to hide the viewer (a broken link: remove the link and run this again)." >&2
else
  # a new file takes its place: a link is replaced, not the file it points to
  new="$(mktemp "$entry.XXXXXX")" &&
    printf '[Desktop Entry]\nType=Application\nName=Heartcore Viewer\nHidden=true\n' > "$new" &&
    chmod 644 "$new" && mv -fT "$new" "$entry"
fi
```

Avoid a `%` in the folder's path: GNOME and other GLib desktops refuse such
an entry. The archive still holds `heartcore-viewer.desktop` and
`heartcore-viewer.svg` for packagers. The window identifies itself as `heartcore-viewer` (Wayland app_id and X11
`WM_CLASS`), the name of the entry and its `StartupWMClass`: that is how
the desktop puts the window under the entry's icon. Compositor rules can
match it too (Hyprland: `class:^(heartcore-viewer)$`; KDE: window class
`heartcore-viewer`).

## Web pages and video

The first time a web page or a video needs them, the viewer asks before it
downloads the media plugins (about 200 MB), once; "Not now" leaves a
Download button in Preferences › Sound and voice › Media and where the page
would show, and the same row shows the progress. They go to
`~/.local/share/heartcoreviewer/media-plugins`.

- **Video does not play:** check that the GStreamer packages of step 1 are
  installed (`gst-libav` / `gstreamer1.0-libav` for H.264 and AAC).
- **A web page stays blank:** this command lists the browser libraries that
  are missing; install their packages.

  ```bash
  ldd ~/.local/share/heartcoreviewer/media-plugins/*/llplugin/libcef.so | grep "not found"
  ```

- The built-in browser runs without Chromium's sandbox, as in the Legacy
  Viewer, unless `chrome-sandbox` (in the same `llplugin` folder) belongs to
  root and has the setuid bit.

## Files

| What | Where |
|---|---|
| Settings | `~/.config/heartcoreviewer` |
| Cache | `~/.cache/heartcoreviewer` |
| Logs, media plugins | `~/.local/share/heartcoreviewer` |

None of them is shared with Aurora Viewer. Heartcore has no update check:
build a new version and replace the folder.

## Saved passwords

"Remember password" and the 30-day two-factor choice keep what they save in
your desktop's wallet, through the Secret Service: KWallet, GNOME Keyring,
KeePassXC with its Secret Service integration on, or any other provider of
`org.freedesktop.secrets`. If none answers the first time the viewer reaches
the wallet, which can be at the login itself, nothing is saved, in a file or
anywhere else, until the viewer restarts.

For a password, the chat says so after the login and "Remember password"
turns itself off: start a wallet, restart the viewer and turn it on again.
The two-factor choice gives no such message: the viewer asks for the code
again at the next login.

## Second Life links

Preferences › Language and updates › "Open SLURL and Hypergrid links in
Heartcore" makes Heartcore the handler of `secondlife://`, `hop://` and
`x-grid-location-info://` links for the current user. It writes a hidden
desktop entry, `~/.local/share/applications/heartcore-viewer-slurl.desktop`,
and makes it the default for the three schemes in `~/.config/mimeapps.list`;
the rest of that file is kept. Turning it off removes both. A link opened
while Heartcore runs goes to that viewer over the session bus instead of
starting a second one. Wayland does not let it bring its window to the
front, so the window stays where it is (X11 is not tested yet).

A desktop-specific list (`~/.config/<desktop>-mimeapps.list`, such as
`kde-mimeapps.list`) comes first: if it names another program for these
links, Preferences names that program instead.

`xdg-open` (from xdg-utils) cannot start a program whose path holds a
space or a symbol such as `'`, `&` or `(`: it then opens the link in
another viewer. Keep the viewer's folder path plain, or open links through
your desktop (GNOME, KDE and other GLib desktops read such paths).

## Mute when minimised

The "Mute when minimised" option (Preferences, Sound and voice page) works
on Wayland too. Firestorm mutes only when its window is minimised, which
Wayland does not report to a window; the viewer counts its window as not
shown when the compositor stops drawing it while the viewer does not have
the focus (neither its main window nor one of its windows outside has it):
minimised, or on another workspace. Whether a window that
another one covers entirely counts depends on the compositor: GNOME
(Mutter) and sway stop drawing it, so it counts; KWin keeps drawing it,
so the sound stays (seen under another program's maximised window in a
Plasma 6.8.3 session in a virtual machine with software graphics, and
with KWin 6.7.5 run nested). The sound stops once no frame of
the window has been drawn for about a second; where the compositor also
reports what it does with each picture (presentation feedback), three
pictures in a row that it discards stop it sooner, within a fraction of a
second. The sound comes back as soon as the compositor draws the window
again. While the sound is off this way the microphone is off too.

Screens asleep or switched off keep the sound. Firestorm mutes on a
minimise only, so what it does then depends on whether the system
minimises its window. A compositor also stops drawing the windows of a
screen it turns off, so when the drawing stops, the viewer reads the state
of the window's screen from the kernel (its connector, under
`/sys/class/drm`): asleep, off or unplugged, the sound stays; lit, the
window is hidden and the sound stops while the viewer does not have the
focus. A screen switched off at its own button keeps the sound either way:
the compositor goes on drawing on it, or its connector reads disconnected.
Where the screen's state cannot be read (some graphics drivers, a sandbox
without `/sys`, a nested or remote session), the sound stops only when the
viewer lost the focus just before the window stopped being drawn, as a
minimise or a workspace switch takes it: there a window hidden while
another program has the focus keeps its sound.

The sound does not stop this way either when the session locks, as
logind's `LockedHint` or a screen saver on the session bus tells it
(`org.freedesktop.ScreenSaver`, held by KDE's screen locker and by
hypridle, as seen with hypridle 0.1.8, or GNOME Shell's): the sound stays
on behind the lock screen on KDE, on GNOME and on Hyprland with hypridle.
A viewer already muted on another workspace stays muted through the lock,
and through the screens going to sleep. A screen saver that quits counts
as unlocked, and one that comes back is asked again. A screen locker that
tells neither (hyprlock started without hypridle, swaylock and the like)
is not seen: there the sound stops within about a second after the screen
locks, as for any window that is not drawn on a lit screen while the
viewer does not have the focus (the lock screen takes it).

With vsync on (`AURORA_PRESENT_MODE=fifo`), the mute was checked on
Hyprland 0.56 with the NVIDIA 610 driver: a hide mutes in 0.68 s, as with
vsync off. On a compositor without the fifo-v1 protocol (sway, labwc,
niri, COSMIC), the driver would wait for a hidden window without end; the
viewer waits itself, 50 ms at most, and skips its frames until the window
shows. Checked on sway without a screen, with a Radeon 610M and Mesa
26.3: the hidden window is found not drawn in about a second.

Under X11 the viewer reads the window manager's hidden state (X11 is not
tested yet).

## Not on Linux yet

- The crash window right after a crash: it opens at the next launch
  instead, and a native crash (a signal) leaves no trace in it.

## Building from source

```bash
sudo pacman -S --needed git base-devel rustup cmake clang pkgconf alsa-lib libxkbcommon wayland libx11 libxcursor libxrandr libxi vulkan-icd-loader
rustup default stable
cd Heartcore-Viewer   # your copy of the sources
cargo build --release -p aurora-viewer
./target/release/aurora-viewer
```

On Debian and Ubuntu, the build packages are `build-essential cmake clang
pkg-config libasound2-dev libudev-dev libxkbcommon-dev libwayland-dev`, with
Rust from [rustup.rs](https://rustup.rs).

For a viewer with NVIDIA DLSS, see [DLSS](DLSS.md).
