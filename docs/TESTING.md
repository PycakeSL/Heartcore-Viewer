# Test options and profiling

All the `AURORA_*` environment variables of the viewer: demo mode,
screenshots, test scenarios, forced settings and profiling. The command-line
arguments are in the [README](../README.md#command-line).

**Demo mode** simulates a server locally (a plaza, avatars, objects, chat,
notifications…): no connection, no account. It has its own settings and its
own cache (`…\config\demo`, `…\cache\demo`).
People and Conversations start closed in ordinary demos. Open either
from the toolbar, or choose a scenario that uses it. `AURORA_DEMO_UI=1`
opens both and the inventory.

**A variable is for its launch alone.** The viewer runs with the value it
gives, and settings.json keeps the user's own, whatever saves it; the next
launch without the variable is as before. A setting changed by hand
meanwhile (Preferences, a graphics level, Debug Settings) is saved, also one
the variable had changed. A capture's window is not remembered either
(`settings/test_hold.rs`). Many demo scenarios change settings while the
viewer runs, after the start: those still stay in the demo's own settings.

```powershell
$env:AURORA_DEMO = "1"
$env:AURORA_DEMO_MAP = "1"          # a scenario, if needed
cargo run -p aurora-viewer -- --title "Test my-task"
```

The logs are in `%LOCALAPPDATA%\Heartcore\HeartcoreViewer\data\logs\`.

For localisation, launch the same scenario with `--language en`, then
`--language fr`. `AURORA_DEMO_OPTIONS=1` opens the interface preferences,
with the language selector. Remove the argument to check the immediate
change and the choice saved at the next launch. The details of the
catalogues, dates and plurals are in [TRANSLATING.md](TRANSLATING.md).

**Unit tests**: always on the whole workspace, filtered by name if needed:
`cargo test --workspace render_thread`, never `cargo test -p <crate>`. A
single crate resolves the features of its dependencies on its own, so Cargo
builds a second copy of them (`cargo test -p aurora-render` alone: 67 s of
dependencies, then again for the next `--workspace` build). The viewer
crate's test executable is built without optimisation
(`[profile.test.package.aurora-viewer]` in the workspace `Cargo.toml`), to
build about three times faster; its tests take about 1.6 times longer to
run (21 s instead of 13 on an idle PC), and a failing test keeps files and
lines in its backtrace (`RUST_BACKTRACE=1`).

**Keyboard focus**: in demo mode, `AURORA_DEMO_OPTIONS=1` opens Preferences.
Click its search field, then use Tab and Shift+Tab: the focused field,
navigation entry, button or switch has a contrasting outline. Enter and
Space keep their usual actions; typing still edits the focused field.
Moving the pointer keeps the outline, pressing a mouse button hides it,
and the next Tab shows it again. Repeat in another floater and on the
login screen, with a larger interface scale and high contrast. A scrolled
control's outline stays inside its visible pane, a covering window remains
above it, and a hidden/disabled control or inactive native window has no
outline. Targeted regressions: `cargo test --workspace keyboard_focus`.
For an offline visual check without opening a native window or sending
desktop input, run `cargo test --workspace capture_controls_offscreen --
--ignored --nocapture`. It draws the real widgets and fonts into
`.scratch/keyboard-focus-captures/`, in dark and light palettes. Check the
field, navigation row, button, switch, clickable label and link, including
sized buttons and the height slider: the outline leaves every glyph
readable. Where a layout wrapper leaves no room for an outside outline,
a thin inset indicator remains visible inside the control's clipped bounds.

**Search/filter clear buttons**: type a query in People, Conversations and
Contacts, Places, the resource library, inventory destination/thumbnail
pickers, construction Contents, Appearance, scripts, group lists, land/region lists
and the toolbar editor. A cross appears inside every filled field; clicking it clears the
query, refreshes local results and keeps keyboard focus for the next query.
The field and its surrounding controls keep their size. A clear click inside
a font or environment popup keeps that popup open; a disabled field cannot
be cleared. Searches submitted with Enter or a Search button keep that rule.
The shared editor regression also covers custom ids, bare field faces,
Unicode queries, typing after clearing and keyboard deletion.
Choose a filtered result, then clear the entire query with the cross,
Ctrl+A/Delete and Ctrl+A/Backspace. The same row remains selected and comes
into view in the full list; its ancestor folders reopen when needed. Check
long lists, the resource library's grid and strip, and nested inventory
pickers. Duplicate assets must keep the exact inventory item that was
chosen. Fields whose choices immediately perform an action and close the
picker have no persistent selection to restore. Clearing an explicit server
search does not submit a new request. Shared headless regressions cover
ordinary, virtual, grid, horizontal and nested collapsible lists, plus selected
messages in both Conversations styles; the thumbnail picker regression
also covers nested folders and duplicate assets with all three clear actions.

**To add a variable**: one short line in the table of its topic (the name
alone in the first column, one sentence in the second). What a scenario does
frame by frame is in the comments of its source; for one that came with
Aurora, Aurora's own `docs/TESTING.md` describes it at length.

Contents: [Automated windows](#automated-test-windows-on-windows) ·
[Account in the title](#main-window-account-title) ·
[Windows SLurl handoff](#windows-slurl-handoff) ·
[General](#general) · [Screenshots](#screenshots) ·
[Camera, movement and pointer](#camera-movement-and-pointer) ·
[Objects and building](#objects-and-building) · [HUDs](#huds) ·
[Avatars and animations](#avatars-and-animations) ·
[Rendering and environment](#rendering-and-environment) ·
[Load and smoothness](#load-and-smoothness) · [Interface](#interface) ·
[Media and sound](#media-and-sound) ·
[Forced settings and diagnostics](#forced-settings-and-diagnostics) ·
[Profiling](#profiling) · [Fuzzing](#fuzzing)

## Automated test windows on Windows

For a test without human intervention, add
`[AUTOMATION - DO NOT TOUCH]` to the title and start the dashed yellow
outline. From the task's worktree, after the build:

```powershell
$env:AURORA_DEMO = '1'
$viewer = Start-Process -FilePath '.\target\debug\aurora-viewer.exe' -PassThru `
  -ArgumentList '--title "Test my-task [AUTOMATION - DO NOT TOUCH]"'
$borderScript = (Resolve-Path '.\scripts\automation-window-border.ps1').Path
$borderArgs = @(
  '-NoProfile', '-NonInteractive', '-STA', '-ExecutionPolicy', 'Bypass',
  '-File', ('"{0}"' -f $borderScript),
  '-ViewerProcessId', $viewer.Id
)
Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -ArgumentList $borderArgs
```

Use the PID of the viewer's executable, never that of `cargo`. The viewer
and the script must run in the same Windows session, on the interactive
desktop. The script uses Windows PowerShell 5.1 in STA mode.

The outline follows the position and size of the windows carrying the tag,
without taking the focus or intercepting clicks. It disappears when the
window is minimised, hidden or loses its tag, and the script stops when the
viewer's process closes. For a test with human intervention, keep the title
`Test <task>` without the tag.

End a test viewer gracefully when you can: `AURORA_DEMO_EXIT=quit`, or
`AURORA_CAPTURE_EXIT=1` for a screenshot. A demo viewer carrying the tag that
you stop from outside (`Stop-Process`, `Process.Kill`, `taskkill /F`: exit code
0xFFFFFFFF or 1) is no crash: its crash watcher deletes the session instead of
opening a crash window, so a harness that starts many test viewers does not
pile up dialogs. Only a viewer that was healthy until it was stopped is
treated so: its window answered, the watchdog saw no freeze (no time it
stopped answering for 5 s or more, even if it answered again; it looks once
a second, so a freeze barely longer than that can pass unseen) and it lost no
GPU. A crash (exception code, panic,
native or out-of-memory trace), a GPU stall or loss, a freeze, a window that
never answered, a session whose sign of life (`alive.txt`) is missing, and any
viewer without the tag or outside the demo, are reported as before.
One race remains: if another viewer starts with the same crash root at the
moment of the kill, and its recovery claims the session before the watcher
does, that viewer shows the crash window and the watcher leaves the session
alone. Whichever claims first owns the session, so this is expected, not a
regression; give each test viewer its own crash root (`AURORA_DEMO_CRASH_DIR`)
to avoid it.

## Main window account title

Inspect the native title bar or query the title of the viewer window by
process ID. A renderer capture contains the client area only. Use
`--title "Test account-title"` and the automation marker and outline above
when driving the window automatically.

- `AURORA_DEMO=1 AURORA_DEMO_LOGIN=connecting` stays generic while login is pending.
- `AURORA_DEMO=1 AURORA_DEMO_EXIT=logout` shows the synthetic account
  `Aurora Demo` after the custom title, with the build profile next to the
  version. At the automatic logout (frame 800), the title returns to its
  generic form.
- `AURORA_DEMO=1 AURORA_DEMO_GPU_LOST=600 AURORA_GPU_RECOVERY=1` recreates
  the native window. Check that the account and test title appear on
  the replacement window. Run the simulated loss separately from logout.

For a private grid check, sign in, verify the account name during loading
and in world, then log out and sign in to another account. The title is
generic between sessions and identifies only the newly authenticated account.

## Windows SLurl handoff

`cargo test --workspace slurl_handoff::windows` runs native Windows pipe and
access-check regressions on isolated names. It covers the elevated owner's
ACL with Administrators disabled in a duplicate client context, actual
low-integrity refusal, unrelated logons, restricted client rights, long
Unicode links, aborted connections, buffered links from clients that close before accept, native attribute-access requirements,
last-focus selection, closing windows, scoped demos and compatibility with
the old client and server. It does
not elevate a process, change URL associations or connect to a grid.

For the human check of #2402, start the built viewer with
`--title "Test slurl-windows-2402"`. From another shell of the same user,
run the same executable with the same title, followed by
`--url "secondlife://Test%20Region/128/128/20"`. Both launches must use the
same demo setting. On a grid, use a real SLurl chosen by the human in place
of this example. In the world, the existing viewer must show the place
details and its Teleport button; the sending process must exit without
opening another window. Before login, the existing login screen must take
the start location instead.

Repeat with the receiving viewer started as administrator and the sending
shell running normally under that same user's linked Windows account.
Also run two receiving viewers. Focus A, then B, then the sending shell:
only B must receive the next link. Focus A again and repeat: only A receives
it. Close the last focused receiver and repeat: the remaining one receives
it. Include a normal receiver and an administrator receiver.

This human runtime check supplements the ACL test. Finally, explicitly
choose this worktree's executable in Preferences as the user's SLurl
handler, then check a link opened from the browser. An existing registration
may still point at the installed release: a browser then starts that older
client, which may lack the rights needed to reach an elevated viewer. The
fix leaves valid existing associations under the user's control.
On Windows a launch with no `--title` selects the last focused online
receiver, including titled test windows. Explicitly titled senders select
only receivers with that title; offline demos never receive online links.
Actual grid login and teleporting are performed by the human.

## General

| Variable | Effect |
|---|---|
| `AURORA_DEMO=1` | Offline demo mode |
| `AURORA_DEMO_AVATAR_RENDER_SETTINGS=1\|empty` | Open the avatar display-exceptions editor |
| `AURORA_DEMO_POS="x,y"` | Start position |
| `AURORA_DEMO_TOD=0..5` | Time of day (5: the legacy midday) |
| `AURORA_DEMO_SUN=<azimuth>,<elevation>` | Sun direction for the lighting and the shadows, in degrees |
| `AURORA_DEMO_ALTITUDE=<m>` | Puts the whole demo location at this altitude |
| `AURORA_FPS_LIMIT=<n>` | Frames-per-second cap for tests (0: uncapped; 10–500) |
| `AURORA_WINDOW_SIZE="w,h"` | Window size for this launch |
| `AURORA_RENDER_SCALE=50..100` | World resolution percentage; turns "Match the display" off for the launch |
| `AURORA_TEXTURE_BUDGET_MB=256..32768` | Manual texture memory budget for this launch |
| `AURORA_MAX_TEXTURE_RES=512\|1024\|2048` | Overrides "Maximum texture resolution" (Graphics › Distance and detail) |
| `AURORA_DEMO_TEXTURE_RES=1` | Boards with 2048 px streamed textures, tinted by the resolution shown |
| `AURORA_TEST_NEUTRAL_POSE=1` | Local neutral-pose comparison in the online or demo Hover Height floater |
| `AURORA_LOG_NAME=<name>` | Name of the log file |
| `AURORA_EMOJI_FONT=<path>` | Uses another emoji font than the built-in one (PNG bitmaps: CBDT or sbix) |
| `AURORA_MAX_AVATARS`, `AURORA_MAX_COMPLEXITY`, `AURORA_AA`, `AURORA_PROJECTOR_SHADOWS` | Override these settings |
| `AURORA_SHADOWS=0..4` | Override the shadow quality, the Shadows switch with it (details below) |
| `AURORA_BLEND_ORDER=<0..5>` | Override the order of transparent surfaces: 0 sorted (Standard), 1 to 4 exact, from fast to full, 5 stochastic |
| `AURORA_LOCAL_LIGHTS=0..64` | Overrides "Maximum nearby lights" (Graphics › Light) |
| `AURORA_PROJECTOR_SHADOW_LIMIT=1..16` | Override the projector shadow budget (default 2) |
| `AURORA_HDR=0\|1` | Overrides "HDR and Emissive" (Graphics › Image) |
| `AURORA_SSR=0\|1` | Overrides the screen-space reflections |
| `AURORA_CAMERA_LIMITS=0\|1` | The camera's limits lifted (`0`) or kept (`1`) for this launch, whatever "Unrestricted camera" says (Preferences › Camera › Behavior): without them the camera goes under the ground |
| `AURORA_NORMAL_PRECISION=auto\|standard\|high` | Overrides "Reflection precision" (Graphics › Reflections) |
| `AURORA_GRAPHICS_PRESET=potato\|low\|medium\|high\|deluxe` | Applies a graphics level before the overrides above |

`AURORA_DEMO_AVATAR_RENDER_SETTINGS=1` opens World > Avatar render settings
with one nearby Always entry and two distant Never / Always entries.
Check live silhouette changes, filtering, Ctrl/Shift selection, changing full
detail, removing exceptions and adding residents from the shared picker.
`empty` starts with no exceptions. Both scenarios use only demo settings.

**Saved graphics presets (#1218).** `AURORA_DEMO_BARS=profiles` installs three
demo profiles, including two with identical quality; add
`AURORA_DEMO_OPTIONS=graphics` to inspect their editor. Use
`graphics:profiles-list` to open its dropdown with one bin per profile, or
`graphics:save-profile` to open the Save as name prompt. The name field exists
only in that dialog, starts focused and accepts Enter. A bin must ask for
confirmation without loading its profile, even when another is active; all bins
stay at the same right edge with long names. Cancel saves/deletes nothing, and
Save as with an existing name requires replacement confirmation. Only the
explicitly selected profile is highlighted, even with identical values. Editing
quality keeps that name and marks it modified; Save updates only that profile
without asking for a name. With no profile selected, Save is disabled and Save
as creates one. Both buttons stay beside the selector in narrow windows.
`AURORA_DEMO_BARS=fpspresets` also opens the actual FPS hover card after frame
300. Save a named profile, change quality, reload it from Preferences and from
the FPS hover card, and restart the demo to check persistence of the library
and selection. Choosing a built-in level clears the named selection; deleting
the selected profile does likewise without loading another profile. Check that
moving into the hover card keeps it clickable, that ordinary FPS clicks still
open Performance, and that the FPS cap toggle retains its numeric limit. Vsync,
background cap, hardware and environment are independent of profiles. Saving
while photo quality is boosted must save the user's quality; resetting
preferences must keep the named profile library.

`AURORA_DEMO_SUN=<azimuth>,<elevation>`: the direction towards the sun for
the lighting and the shadows (azimuth 0 east, 90 north), the sky keeping
its own sun. The demo camera looks east, so `0,12` puts a low sun in front
of it, which the times of day never do: the shadows come towards the
camera (the contact shadows of issue 988, see `AURORA_DEMO_FEET`).

The demo shows no sample offer or dialog by default. The fountain menu,
gift and teleport offer are restricted to `AURORA_DEMO_NOTIF=1`.
`AURORA_DEMO_DIALOG` adds only the requested dialog;
`AURORA_DEMO_INVENTORY=offer|offer-reject|offer-card…` adds only the received item.

`AURORA_TEST_NEUTRAL_POSE=1`: exposes "Neutral pose — local test" in
Appearance › Hover Height, initially off. Our avatar starts with normal
animations; enable the switch to display the exact shaped neutral skeleton
used by automatic hover height, including worn-mesh joint offsets.
Rigged meshes and rigid attachments follow the same neutral palette.
This is local only, not saved:
the motion controller and server animation signals continue normally, and
other avatars are unchanged. Use it online to compare the reported roughly
10 cm grounding discrepancy with/without the normal pose. The option is
absent from an ordinary launch.
Hover Height exposes a saved "Automatic height offset" in every launch
(default 0 m). Positive values raise the result, negative values lower it;
the offset applies again after each body attachment change, including removal
of the last foot attachment. Millimetre numeric entry and -3..3 m adjustment
match the height control. Dragging previews immediately from the cached
estimate without another vertex scan; release saves the preference and commits
the total height. With automatic mode disabled the offset slider is inactive.
The technical measurements and recalculation button have been removed.
Use the neutral-pose test switch when comparing shoes with the ground.
The sliders share Aurora's contrasting track, zero marker, accent fill and
solid rectangular handle over the normal blurred floater. While auto is on,
the manual slider/value and Lower/Reset/Raise buttons are grey but remain
interactive. Any manual change switches auto off immediately; Reset does so
even when the height already equals zero. The saved automatic offset stays
available when auto is enabled again. Merely displaying a computed height
must not round it or switch modes.
Two shared Aurora dividers separate manual height, automatic adjustment and
the common camera/pose switches. The automatic section also has
Lower/Reset/Raise buttons: they change the saved offset, retain automatic
mode and apply the cached estimate immediately. Reset restores zero offset;
steps match the manual buttons (1 cm, Alt 10 cm, Ctrl/Shift 1 mm).
The scene compares an attachment/skeleton signature each frame, but mesh
decoding and vertex scans run only after changes settle for 200 ms. HUD,
animation and ordinary movement changes do not trigger ongoing recalculation.
Body attachment, shape and newly available asset changes can invalidate the
estimate. Its virtual standing reference comes only from the shaped rest
skeleton (pelvis-to-foot length, shape hover and mesh pelvis fixup), even in
an empty world. Terrain, platforms, world position, simulator contact planes,
streamed physical size, flight, seating and animated palettes never enter the
measurement or trigger recalculation. A mesh with missing geometry or pending
declared skin metadata retains the previous height, including failed assets.
Changing the offset reuses the cached result. Numeric `auto hover estimate`
logs expose the reference, lowest point and raw result before server limits.

The frames-per-second limiter is enabled at **120 fps by default**. It can
be disabled or adjusted in Preferences › Graphics › Smoothness; preferences
already saved are kept.

`AURORA_DEMO_ALTITUDE`: terrain, objects and avatars are raised by that much
(0 to 4000 m). Used to see what single precision does to the frame at
height: between 2048 and 4096 m, a position only varies in steps of
0.24 mm, about one pixel in a close-up.

`AURORA_GRAPHICS_PRESET` writes the quality settings of a level of
Preferences › Graphics › Presets (`graphics_presets.rs`) at start, as a
click on it would, for that launch alone; the single overrides of the table
then still apply on top (`AURORA_AA=3` with a level reads as "Custom" in the
page).

`AURORA_HDR=0` turns "HDR and Emissive" off, as Potato and Low do (the
Second Life viewer's RenderDisableVintageMode), for that launch alone:
no automatic or manual exposure, no tone mapping nor sharpening, the opaque
and alpha-masked PBR faces and the PBR terrain without their emissive (the
blended ones and the HUDs keep it), reflection probes clamped to 1 in 8-bit
steps. Compare with `AURORA_HDR=1` at the same place: bright skies and
highlights clip to white instead of rolling off, emissive PBR objects go
dark, and in Preferences › Graphics › Image the tone mapping, its mix and
the sharpness are greyed (the exposure too, under Light).

`AURORA_AA`: 0 none, 1 FXAA, 2 to 4 MSAA 2x / 4x / 8x, 5 TAA, 6 SMAA, 7 AMD
FSR 3.1 (its mode from `AURORA_FSR_QUALITY`, see below). Without
it, the demo keeps the setting saved in its profile: 6 (SMAA) for a new
profile, 3 (MSAA 4x) for a profile created when that was the default. MSAA
has its own multisampled depth, filled by its own prepass (terrain and
opaque faces, see `AURORA_MSAA_PREPASS`); the other modes reuse the depth of
the single-sample prepass in the scene pass, masked faces included. A change
to the vertex shaders or to the passes is therefore checked with both,
`AURORA_AA=3` and `AURORA_AA=6`: it is with the second that the terrain let
the sky show through in patches
(`AURORA_DEMO_POS="60,128"`, `AURORA_DEMO_ALTITUDE=86`).

`AURORA_SHADOWS`: the shadow quality of Preferences › Graphics, 0 off, 1
low to 4 ultra (a higher value is held to 4, as in the settings file). The
Shadows switch follows it, as in Preferences: 0 turns it off, 1 to 4 on;
with the switch off no object or avatar casts a shadow, whatever the
quality. `AURORA_DEMO_SOFT_SHADOWS` comes after it: the scenario turns the
switch on and raises a lower quality to High (3), over `AURORA_SHADOWS=0`
too.

`AURORA_BLEND_ORDER`: the setting Preferences › Graphics › Image ›
Transparency, "Order of transparent surfaces" (a list of Standard, Exact
and Stochastic; the precision of Exact is chosen beside the list while
Exact is the choice). 0 is Standard (the
blended faces sorted object by object, the Potato and Low levels); 1 to
4 compose them in the true order of their fragments at each pixel, from
the lightest precision to the finest (1 fast, 2 balanced, 3 high, 4 full,
the default): a coarser level mixes the fainter layers (up to 25 %, 13 %,
6 % and 3 % of alpha) with their neighbours instead of placing them one by
one. Standard is drawn under MSAA and on a device without the depth test
before the shader. `AURORA_RIGGED_BLEND`, when set, chooses the order
instead of the setting, which then only gives the precision.

`AURORA_RENDER_SCALE`: the world's linear resolution percentage (50–100),
before spatial upscaling. HUDs, labels and controls stay at native
resolution. Preferences › Graphics › Smoothness › "Match the display"
follows the display's logical resolution instead (`100 / scale factor`: 50
on a 2× display, 67 on 1.5× and 100 on 1×), as the Legacy Viewer does on a
Mac with `RenderHiDPI 0`: on by default on macOS, off elsewhere, and
`AURORA_RENDER_SCALE` turns it off for the launch. Moving the window to a
display of another scale recomputes the percentage without a restart. With
FSR as the anti-aliasing, FSR's mode sets the world's size instead. RLVa's
resolution divisor takes precedence; saved photos ignore the user scale.
`AURORA_TEXTURE_BUDGET_MB` selects a manual texture budget (256–32768 MB).
Use `AURORA_DEMO=1` for isolated comparisons. A Retina comparison can use
`AURORA_WINDOW_SIZE=1440,900`, `AURORA_GRAPHICS_PRESET=high`,
`AURORA_DEMO_TEXTURES=9000`, `AURORA_DEMO_CROWD=20` and the same capture
frame, changing only `AURORA_RENDER_SCALE` between 100, 67 and 50. Without
`AURORA_RENDER_SCALE`, with "Match the display" on, the same command checks
the automatic scale: the log's `world resolution` line shows half the
window's physical size on a 2× display.

`AURORA_MAX_TEXTURE_RES` sets Preferences › Graphics › Maximum texture
resolution (the Second Life viewer's RenderMaxTextureResolution) for that
launch; another value takes the choice just below it. World textures load no
larger than that on their largest side, and those loaded larger are lowered
on the GPU within a few frames (the log tells each
change: `textures: maximum resolution 2048 -> 512 px`); our own bakes, HUDs,
the sky and the texture and profile picture windows keep their full size.
The demo's own textures are drawn, not streamed, and never pass 512 px:
`AURORA_DEMO_TEXTURE_RES=1` adds three boards east of the start position
(8, 4 and 2 m wide), whose 2048 px textures go through the streamer like
downloaded ones. Each level of their picture is tinted by its resolution:
2048 green, 1024 amber, 512 red, smaller blue-grey, so the colour is the
resolution the GPU shows. Walk up to the large board until it fills most of
the view (or `AURORA_DEMO_POS="146,138"`): green under 2048, amber within a
second of choosing 1024, red under 512, and green again when 2048 comes
back. The smaller boards, further away on screen, stay amber or red
whatever the setting. With the textures of a cache instead,
`AURORA_DEMO_STREAM=60,60,j2k=<folder>,size=4` (2048 px files) shows the
same on real pictures, softer under 512.

To check **Adaptive texture loading** (Graphics › Quality › Distance and
detail), use separate demo profiles on a cold cache with the same
`AURORA_DEMO_STREAM=240,240,j2k=<folder>,net=150,size=4` and
`RUST_LOG=aurora_viewer=info,aurora_viewer::scene::texture_loading=debug`.
Compare Always and Disabled. The first wave in Always should log a 256 px
request limit, then 512, 1024 and a return to the saved maximum. Compare
the first pixels in `demo stream:` and the total bytes and decodes in
`texture load:` after refinement. More requests can be necessary for a
texture seen up close. Check a second visit with the BC7 cache and no
`net=` too. Automatic should engage even on a large GPU with
`AURORA_MAX_TEXTURE_RES=1024`. Check that already sharp objects stay
sharp when turning quickly, that focusing a new object allows it to
refine, and that HUDs, previews and the wearer's bakes are unchanged.

The two other loading controls in Graphics › Quality work independently
of adaptive texture loading. For scenery priority under Distance and
detail, repeat a busy arrival with the same view and cache conditions.
Compare how soon the ground and walls are textured and how long other
residents take to appear. Repeat in reverse order. A texture used both
on a wall and on clothing should retain its scenery priority.
With `AURORA_PROFILE=1`, the `first pixels` line every ten seconds gives
loaded and total active textures for scenery faces and other residents.
It counts shared maps once with the scenery and skips unavailable assets.
The denominator can grow as objects arrive. The line also records
`scenery_priority`, `avatar_loading_mode` (0 progressive, 1 Aurora logo,
2 hidden) and how many residents are waiting under the latter two modes.

Search Graphics for PBR. Apply Potato and check that PBR rendering is
off. Switch it back on without changing the other controls, restart and
check that the switch stays on. Other named presets enable PBR. Upgrading
an older profile disables it once if the settings match Potato exactly.

With `AURORA_DEMO_PBR_METAL=1`, toggle PBR rendering while looking at the
same materials. Check that the metallic response disappears immediately.
On the grid, check painted terrain, a cutout and a transparent attachment.
Colour, UVs and coverage should survive either change. The viewer still
needs the material description and its base texture. Normal, metallic-
roughness and emissive textures should no longer be requested for that
use. They may already be cached or needed by a different face.

With adaptive loading on, a modest device or a 512 px texture limit
also enables adaptive geometry. A higher texture limit on other devices
only triggers it under foreground memory pressure. Disabled adaptive
loading and full-resolution photos use ordinary geometry settings.

- Use `AURORA_DEMO_GEOMETRY=520,50` for repeated arena growth. Repeat
  with the same demo cache for a region whose previous needs are known.
  Compare geometry_mb and geometry_used_mb in the memory summary. Only
  preallocation is capped (404 MiB, none under pressure). Real geometry
  can still grow the arena. The mesh cache reports unused, reused and
  released space in KiB. Released ranges are available for the next
  mesh, even while the GPU buffers remain allocated. A streamed level
  with a refused allocation returns its ranges for reuse and can retry.
  Check `retry_queue` and the cumulative number of refused placements.
  At pressure 2, once a stream reaches its modest preallocation limit,
  retryable uploads aim for at least 1/32 extra capacity within the device
  limit. Six seconds after a refusal the next growth may use the exact
  size. Geometry that cannot be resubmitted keeps that option throughout.
  Test on Vulkan in a separate process with `AURORA_GPU_OOM=81` and
  `cargo test --workspace pressured_arena_defers_tiny_copies_and_rearms_after_recovery -- --ignored`.
- Start twice with an empty cache on the same route. Turn back and forth
  across a detail boundary, then focus a distant outfit. On modest cards
  the pressure policy waits three stable seconds to relax. Focus still
  requests high detail immediately. In `mesh builds`, compare `first` and
  `repeated` for the same asset, level and variant. The latter includes
  `repeated_after_refusal`. Check `cancelled_before_build` for withdrawn
  work and `repeated_hits` in `mesh cache` for reuses of small rebuilt levels.
  `AURORA_MESH_REUSE=0` restores the previous retention policy. Under
  pressure, a burst releases unused ordinary ranges first, then compact
  mesh levels (up to 32 KiB). Levels that were generated, reused or built
  more than once get the longest grace period if at most 512 KiB each.
  They share the original 8 or 32 MiB idle budget. `mesh_hits` counts
  rebindings from the idle mesh cache, including same-frame rebindings.
  `protected_hits` counts its preferred subset and overlaps `repeated_hits`.
  `protected_kb` is the current footprint of these preferred levels.
  Compare the change in `repeated` across the same movements, along with
  `refused`, `retry_queue` and frame time. More hits alone do not measure
  the CPU time saved. The test `a_zoom_burst_makes_room_for_small_rebuilt_levels_inside_the_existing_budget`
  runs the same sequence under both policies.
  If a streamed face would grow a buffer under pressure, Aurora can free
  one idle level whose contiguous spans cover the missing vertex or index
  space. Check `released_for_upload` in `mesh cache`. A level still requested
  or used in the same frame must remain intact. These checks use at most
  32 of the usual collection budget per frame. `AURORA_MESH_REUSE=0`
  disables this early release as well.
  A cold disk cache alone says nothing about repeated geometry work.
  A buffer growth needs both old and new storage during the copy. A
  failed growth alone does not measure total GPU memory usage.
- Combine `AURORA_DEMO_STREAM=160,160,j2k=<folder>,size=4` with
  `AURORA_DEMO_CROWD=20,1,132000`. Follow texture and mesh decodes in
  the asset summary. The crowd shares geometry. Run the jobs test with
  a blocked shared worker and the mesh admission tests for saturation.
  Repeat a crowded arrival online with a fixed camera, cache state,
  scenery priority and logo mode. Compare first pixels, the longest
  wait and full avatars every ten seconds. The `avatar waiting` counts
  overlap. One outfit may still lack geometry and a visible base map.
  Secondary maps and a finer level of an already drawn worn mesh must
  not hold the logo. Check that the body and visible outfit are intact.
- Use `AURORA_DEMO_ANIMESH=1`, `AURORA_DEMO_CROWD=40,1,160000`,
  `AURORA_DEMO_CROWD_SKIN=mix` and `AURORA_DEMO_CAM=0,0,3.8`.
  At a fixed camera, vary the full-avatar setting from eight to 54 and
  back, in automatic and always modes. The count includes the local
  avatar. Only ready avatars can replace impostors. Check `full` and
  `full_in_view` in the avatar summary. A heavy outfit must not cut
  the number allowed. Keep the ordinary distance order with adaptive
  loading off. Under pressure, prioritise a camera target over people
  behind the camera within the same count.
- With adaptive geometry active, Alt-focus a distant avatar, hold the
  view for two profile samples and switch to another. Check rigid and
  rigged attachments. The target should show `focus_full=true`, with
  `focus_high_bound` reaching `focus_high_requested` as meshes arrive.
  Check mesh refusals if they differ. Clear focus and check ordinary
  detail returns. Loading, visibility and complexity rules still apply.
- With 60 dancers, eight full avatars and an impostor in front of a
  wall, Alt-click the dancer's shirt. The camera must focus on the
  wearer. Repeat on the empty space beside the shirt inside the same
  card. Only the background should be hit. Check the same scene with
  the ordinary left button to verify the interaction path is unchanged.

On a constrained device, test the foreground recovery separately from
the arrival timer. Enable adaptive loading and scenery priority, and keep
the window in front. Try `AURORA_DEMO_TEXTURES=3000` with
`AURORA_GPU_OOM=4,20,3` to refuse large allocations for twenty seconds.
Use `AURORA_VRAM_BUDGET_MB` to lower the reported budget if needed.
Compare with adaptive loading disabled in another disposable profile.
Look for these signals with `AURORA_PROFILE=1` and viewer logging at info.

- `texture recovery:` reports Guard near the budget and Reclaim on a
  failed page or severe shortage. New pages start small (at least one
  layer). Once half the page bindings are in use, common sizes can grow
  within the remaining memory budget. The foreground window must keep drawing.
- A nonzero `reserve_mb` leaves room in the budget for the first visible
  scenery textures. It goes away when those requests clear. Shared maps
  keep their scenery rank. Inspect HUDs and our own bakes as well.
- Compare `upload_wait` in the asset summaries with the first-pixel
  counts. Check that transfers resume without a window switch, and that
  finer levels return in steps once the budget has room. The saved
  maximum resolution must not change.
- In logo or hidden mode, a group that becomes ready together starts up
  to six first poses per frame, or two in Reclaim. Progressive display
  keeps its own timing. Try a busy arrival with and without a warm cache.

Under Avatars, try all three choices for other avatars while loading.
Run `AURORA_DEMO_REZ_EFFECT=1` with `AURORA_DEMO_POS=129,134`,
`AURORA_DEMO_CLOUD=1`, the rez effect enabled and `AURORA_FPS_LIMIT=60`.
Compare frames 1150 and 1510. The arriving resident should first show
the usual effect, one alpha-masked Aurora logo or nothing (including no name tag),
then appear fully posed. Our own appearance and the table's rez effect
should be unchanged. Check again with clouds and the rez effect off.
Switch modes while waiting, then check that a subsequent outfit change
does not hide an already visible resident.

At user scales below 100%, the upscale applies the Sharpness setting once
through CAS's scaling filter; the reduced post pass does not sharpen first.
Compare Sharpness 0 (Catmull-Rom, no sharpening), 0.4 and 1 under MSAA and
SMAA, then return to 100% (the existing post sharpening). HDR off and FSR
disable CAS (FSR sharpens with its own RCAS); RLVa's
nearest-pixel scaling and full-resolution photos keep their existing paths.

`AURORA_WINDOW_SIZE`: width and height of the render area, in logical pixels
(at least 800 × 560), to measure according to the size of the window:
without it, the demo opens at the size the window had in the last launch
that was closed, whichever agent launched it. The window is placed like that
of a screenshot (neither position nor maximised state saved) and its size is
not remembered for the next launch. The actual size is at the start of the
`perf settings` line.

`AURORA_FPS_LIMIT`: user cap for tests (0 disables the user cap; positive
values are brought back into 10–500 fps, an invalid value is ignored). Outside a
timed run (`AURORA_CAPTURE`, `AURORA_PROFILE`) the lower cap in the background
still applies, and so does power saving's on a Mac in Low Power Mode
(`AURORA_LOW_POWER_MODE=0` leaves it out, "Forced settings and diagnostics").
A timed run has neither of those two, and power saving's only when
`AURORA_LOW_POWER_MODE` or `AURORA_THERMAL_STATE` asks for it. Its other caps
stay, and the lowest wins: the user cap, the `--fps-limit` argument's, and on
the login screen, as in every run, the screen's refresh rate, even with the
user cap off (`frame_cap`). A headset that presents is the one exception: it
paces the frames itself, so of these caps only `--fps-limit` holds it, not the
user cap (`AURORA_FPS_LIMIT` included), the background cap nor the screen's
rate.

## Screenshots

| Variable | Effect |
|---|---|
| `AURORA_CAPTURE=<file.png>` | Saves a screenshot of the frame |
| `AURORA_CAPTURE_FRAMES=<n>` | Frame captured (240 by default), or a later one while the pipelines of the settings asked compile |
| `AURORA_CAPTURE_EXIT=1` | Quits after the screenshot |
| `AURORA_DEMO_RENDER_TEXTURE=1` | Captures the demo world through a caller-owned render target |
| `AURORA_CAPTURE_LAYOUT=1` | The screenshot reloads the saved layout (`ui_layout.ron`) |
| `AURORA_DEMO_SNAPSHOT=<scenario>` | Photo window, full-frame view, a photo saved at its size, sent to the inventory, posted to the profile or sent by e-mail, the photo quality on a card short of video memory |
| `AURORA_DEMO_SNAPSHOT_FRAME=<n>` | Frame the scenario's photo is taken (700 by default) |
| `AURORA_DEMO_SNAPSHOT_EVERY=<frames>` | The saved photo taken again every so many frames |
| `AURORA_DEMO_SNAPSHOT_TILE=<px>` | Largest side drawn in one pass: forces the tiles |
| `AURORA_DEMO_FREEZE_WORLD=1\|teleport` | With `AURORA_DEMO_SNAPSHOT=open-frozen`: a prop derezzed and particles started while the world is frozen; `teleport`: then a teleport, which thaws it |
| `AURORA_DEMO_CONTROLS=camera\|roll\|movement\|compact\|compact-move\|compact-close\|compact-move-back\|movement-compact\|views\|position\|free\|free-compact` | The Controls window open on a tab, the Legacy Viewer's two windows, a view saved and given back, the camera position window, or driving the photo window's free camera |

`AURORA_DEMO_RENDER_TEXTURE`: with demo mode and `AURORA_CAPTURE`, the capture
frame draws the full world into a caller-owned GPU texture instead of acquiring
the desktop swapchain. The saved image must show the scene without egui,
nameplates, worn HUDs, selection or debug overlays. Other frames follow the
normal desktop path.

`AURORA_CAPTURE_LAYOUT`: a screenshot otherwise starts from the default
layout, to be reproducible. With this variable it reloads that of the
previous session (without ever writing it): this is what is needed to see
what a saved layout gives in a window of another size (the windows keep
their edge). A layout is only written by a normal exit, for example
`AURORA_DEMO_EXIT=quit` without `AURORA_CAPTURE`.

`AURORA_CAPTURE` shows the settings asked for: while the pipelines for new
MSAA samples, for SSR or for the stochastic order of transparent surfaces
(`AURORA_BLEND_ORDER=5`) compile on their worker, the screenshot waits, and is
then of a later frame than `AURORA_CAPTURE_FRAMES` says, the scene having gone
on. With warm shader caches there is next to nothing to wait for. When the
driver refuses the stochastic order's pipelines, the screenshot is taken in
the sorted order, and the log says so (`oit stochastic: no pipelines for …`).
A photo (`AURORA_DEMO_SNAPSHOT`) does not wait for that order.

`AURORA_CAPTURE` with a sky scenario (`AURORA_DEMO_CLOUDS`,
`AURORA_DEMO_SKY_OPTICS`, `AURORA_DEMO_NIGHT_SKY`) or `AURORA_DEMO_LAMP_ROWS`:
the scenario's camera is held until the last frame captured. A key reaching the window (another
automation, a stray press) would otherwise bring the camera back behind the
avatar, and the capture would show the avatar instead of the sky (#3964); the
log then says `demo sky view: the camera was moved before the capture; put
back`. Without `AURORA_CAPTURE`, or once the last frame is captured, the
camera is free.

`AURORA_DEMO_SNAPSHOT`: `open` shows the photo window at frame 600.
Words joined by `-` add to it: `open-frozen` the world frozen (two captures
some frames apart show the avatars, the particles, the water and the
animated textures at the same instant, the log gives `world frozen: <n>
moving objects held`; with `AURORA_DEMO_FREEZE_WORLD=1`, a violet box and a
teal disc of another resident rez beside our avatar at frame 400, and at 650
the box is derezzed and a script starts a fountain on the disc: with
`AURORA_CAPTURE_FRAMES=700,900` both captures show the box and a disc with
no particle, and differ by no pixel; without `frozen` the box goes and the
disc sprays; `AURORA_DEMO_FREEZE_WORLD=teleport` adds a local teleport at
frame 700, about 12 m away, still frozen: the teleport switches the freeze
off, the log gives `world freeze ended by a teleport` and `world thawed`,
and the "World frozen" badge goes), `open-qualitywarn` the warning a first
"Photo quality" shows (Cancel leaves it off, "Enable anyway" turns it on and
is remembered: the log gives `photo quality: warning accepted`).
`full` the full-frame view, `full-4x5` (or `full-16x9`, `full-9x16`…) with
those proportions, to see the mask and the guide; `save:<W>x<H>[:png|jpg|bmp][:<folder>]`
also takes a photo of that size at `AURORA_DEMO_SNAPSHOT_FRAME` and saves
it (in the photo folder, or `<folder>`). The log gives `photo: <W> x <H>
drawn in <n> part(s), <ms>`, `snapshot <W> x <H>: <MB> of textures … at its
peak` (the video memory of the photo frame) and `photo saved: <file> (<KB>,
written in <ms>)`. Open the file: its framing is the window's (cropped to
its proportions), without the interface unless asked. The plan line,
`photo: <W> x <H> planned in <n> part(s), at most <n> Mpx a pass (…; <b>
bytes a pixel, measured)`, counts the render targets the renderer measured
at its last size: the `snapshot` lines' memory, from one size to another,
must grow by about that many bytes a pixel. With
`AURORA_VRAM_BUDGET_MB` a little above the demo's use (3500 on a card that
uses about 900 MB), an 8K photo is drawn in many parts, none of which
takes more at its peak than half of what the budget leaves free. With
`AURORA_DEMO_SNAPSHOT_TILE=2048`, an 8K photo is drawn in 15 tiles: compare
it with the same photo in one pass, the tiles must not show (the demo's
particles and animations make a few levels of difference everywhere). Each
tile is drawn with a guard band of 128 pixels on the sides it shares with
another, its edges on multiples of 64, then cropped, so a forced side gives
more tiles than the photo divided by it: 15 tiles of 640 x 600 for
3200 x 1800 with `AURORA_DEMO_SNAPSHOT_TILE=1024`. The bloom widens the band
to 346 pixels, the depth of field to its largest blur and 66 pixels, and the
contact shadows to their rays and 3 pixels (60 pixels times the photo's
height over the view's, at most 480), at
most a quarter of the forced side: with `AURORA_BLOOM=1`, compare a
7680 x 4320 photo in one pass with the same in 6 tiles
(`AURORA_DEMO_SNAPSHOT_TILE=4096`). The glow keeps its halo in every tile
(the lamps of the plaza, the glowing objects): the same size as in one
pass, never cut along a border. With `AURORA_AO=gtao:2` and
`AURORA_DEMO_DEBUG=ao`, no dark line may cross the ground along the tiles'
borders. A tiled photo with the ambient occlusion on first draws the whole
photo at a quarter of each side (the log counts it in no part), whose depth
GTAO's samples read past each tile: in a close-up (the camera a metre from
the avatar, looking down at its feet), the occlusion's wide gradients must
run across the borders without a step, the same as the photo in one pass.
With `AURORA_DEMO_NEON_ROOM=1`, `AURORA_AO=gtao:2`, `AURORA_SSIL=1` and
`AURORA_SSIL_INTENSITY=4`, the neons' glow on the walls and the ceiling is in
the photo as in the window, in one part or in tiles.
The screen-space reflections fade only at the photo's edges, not along the
tiles' borders. With `AURORA_DEBUG_SHADOWS=1`, the sun's shadows are those of the
photo in one pass, in every tile (the shadow of the box on the right of the
plaza, with `AURORA_DEMO_POS=129,134`). The world keeps the first tile's
instant until the last: with `AURORA_DEMO_SNAPSHOT_TILE=1024` at
3840 x 3840 (25 parts), `AURORA_DEMO_CROWD=12,3`, `AURORA_DEMO_PHYSICS=1`
and `AURORA_DEMO_POS=129,134`, the hopping avatars are never cut along the
tiles' borders.
`inventory[:<side>|window]` opens the window on the Inventory destination
(512 by default), asks the price at `AURORA_DEMO_SNAPSHOT_FRAME` and
confirms it 60 frames later: the texture is encoded, the demo answers the
upload, the inventory opens on the photo in the Photo Album and the balance
loses L$ 10 (the log gives `photo: texture <W> x <H> encoded in <ms>` and
`photo: saved to the inventory`). `inventory-ask` leaves the price's
confirmation on screen; `inventory-poor` sets the balance to L$ 5 and shows
the "cannot afford" message instead.
`profile` opens the window on the Profile destination with a caption and
posts the photo at `AURORA_DEMO_SNAPSHOT_FRAME` to a local web profile that
answers like my.secondlife.com and its storage (session cookie, upload
configuration, form, 303): the log gives `demo profile: photo posted (<KB>
PNG, caption "…", location true)` and the window "Posted to your profile".
`profile-fail` has the configuration refused: the window shows the failure.
`postcard` opens the window on the Email destination, a recipient and a
message filled in, and sends the photo at `AURORA_DEMO_SNAPSHOT_FRAME`: the
JPEG is encoded (log `photo: postcard of <n> bytes`), nothing leaves the PC
and the window says "Email sent!"; `postcard-fail` answers as a server
refusing a photo too big.
`dof` opens the window with its depth of field on (f/1.4, focused by hand
at 3.3 m, the own avatar), `full-dof` the full-frame view with the aperture
in its strip: the view, the preview and the photos are blurred, while
Preferences › Graphics › Depth of field stays off. `prefs-dof` turns
Preferences › Graphics › Depth of field on (f/1, 100 mm) and leaves the window's own off
(All sharp): the view, the preview and the photos stay sharp.
`quality` opens the window with its "Photo quality" on: the log gives
`photo quality: on (draw distance 512 m, shadows 4, LOD 4, MSAA 8x)` and the saved
settings keep the user's own values (`draw_distance` unchanged in
`settings.json` after the run); a photo taken then logs
`photo quality: details loaded in … ms` and is drawn at twice its size
(`photo: reduced to …`); `save-quality:<W>x<H>…` takes such a photo like
`save`. A photo is as blurred as its view, whatever its size: with
`AURORA_DEMO_DOF=8:10.6`, `AURORA_WINDOW_SIZE=1280,681` and `AURORA_AA=3`,
the own avatar, a little in front of the sharp range, is sharp in the
capture and in a `save-quality:2880x1533` photo of the same moment.
`quality-tight[:<MB>[:<MB later>]]` opens it the same on a card short of
video memory: the photo quality reads the driver's budget as what the
viewer held when it came on plus `<MB>` (900 by default), then plus
`<MB later>` from `AURORA_DEMO_SNAPSHOT_FRAME`. It lowers itself to fit,
with a tenth of the budget (at least 512 MB) kept free and more as the
textures are pressed: the MSAA first (8x, 4x, 2x, then the user's own
anti-aliasing), then the draw distance (384, 256, 128 m, then the
user's), then the shadows, then everything else, never below the user's
own settings (`snapshot::quality::plan`), and the textures in view are no
longer forced to full resolution. It never jumps to a step the estimate
alone says fits: it comes on at the first step that fits with its cost
doubled (the estimate leaves out the levels of detail, the avatars and the
full-resolution textures), then climbs a step every two seconds while the
driver's readings leave room for the next one, what it replaces (the
render targets of another MSAA, the shadow atlas) and some to spare; the
whole boost (step 0) counts double. The log gives `photo quality: on (…,
climbing as the video memory allows)`, `photo quality: step <k> of <n>
for the video memory, about <x> MB beyond the user's settings (…)`, a
`raised` line for each step, then `photo quality: climbed to step <k>`
with the figures it stopped on: the default climbs from the user's own
settings (step 7 of 7) to 6, `quality-tight:2000` from 3 to 1 (MSAA 2x,
then 4x). Only then does the panel show "Photo quality capped to keep
video memory headroom" under the Resolution section. A photo taken while it climbs waits for it (`photo quality:
waiting for <n> textures, the boost climbing`, at most 20 s): with
`save-quality:1920x1080`, `AURORA_VRAM_BUDGET_MB=3400` and
`AURORA_DEMO_SNAPSHOT_FRAME=640`, the photo is taken at MSAA 4x after
about six seconds. The window stays open and the memory is read again
every second: `quality-tight:2000:100` lowers it at frame 700 (`photo
quality: lowered`), `quality-tight:100:3000` starts lowered and climbs back
one step every five seconds once its first climb is over (`photo quality:
raised`), the line gone at step 0. With enough room (`quality-tight:5000`)
the whole boost comes on at once, as with `quality`.
`light` opens the window with its quick light set: sunset, exposure 1.6,
the clouds still and the worn lights off (the log gives `photo light:
PhotoChoice { … time: Some(3) … }`); the saved `time_of_day` and
`exposure` stay the user's.
`windlight` opens the window with, in its Light section, the library's
"Coastal Sunset" sky, "Murky Water" and the sun turned low in the east
(azimuth 80°, elevation 12°), for the photo only: the lists show them, the
environment window keeps the user's own. `windlight-keep` then presses
"Keep this light" (frame 900, the log gives `photo light kept as the local
environment`) and leaves the photo mode (960): the scene keeps that light.

`AURORA_DEMO_CONTROLS` opens the Controls window at frame 600: `camera` on its
Camera tab (joysticks, zoom, the four views, object view, mouselook, reset,
saved positions), `roll` on the same tab with a 15° camera roll (the
hold-to-roll buttons and the angle button that levels the camera), `movement`
on its Movement tab (the eight buttons with the keys of the keyboard's layout,
walk / run / fly), `compact` the window in its compact view (its joysticks,
zoom and roll controls), with "Compact camera controls" on for that run (not
saved, nor is its title button's switch; #3904), `compact-move` the same, then
at frame 640 the toolbar's Move pressed on it (#1815: it expands on its
Movement tab, the compact choice kept; capture at 700), `compact-close` the
same, then the toolbar's camera button pressed at 640 (it closes, logged at
660) and again at 680 (it opens compact, logged and captured at 700; #3904),
`compact-move-back` the same as `compact-move`, then the window's Camera tab
clicked at 660 (the camera compact again, as saved, logged at 680; #3904),
`movement-compact` the Movement tab shown compact at 640, the run's form, its
saved choice left as it is (the movement pad and walk / run / fly; #3904,
capture at 700). `views` saves a view (#2755): the camera turned away at 610
and saved as the Front view at 620, as the view's right click does, the Rear
view at 640 and the Front view again at 660; the log gives the camera when
saved and at 700, at the same place. The view is kept in the demo profile's
settings: a second run starts with it. `position` also opens the camera
position window of the Position button (#4587) at 600; at 640 the camera
offset's Z rises by 0.5 m, as five Ctrl + wheel clicks do: the window's Z field
follows at once and the preset becomes Custom. The log gives the offset at 600
and 640. `free` opens the photo window with its "Free camera" switch on: the
Controls window opens by itself on its camera tab, which drives the free camera
(the "Free camera / The avatar stays put" banner with Back and its key, the
move and look joysticks with up / down and their keys between them, the speed
at 2 m/s, "No collisions" on, the keys); at frame 640 the camera has flown 2 m
to the left and 1 m up and turned, the avatar where it was (the log gives `free
camera: on at …` and `demo free camera: flown to …`). `free-compact` is the
same window minimized: its title is "Free camera", the two joysticks with up /
down, the speed and Back. Escape, Back or closing the photo window brings the
camera back (`free camera: back to the avatar`).

`AURORA_CAPTURE_FRAMES`: allow about 620 to get past the loading fade.
Several frames separated by commas (`2500,2600`) save one file each,
`<file>-<frame>.png`. The frames-per-second cap in the background ("Limit
when unfocused") is ignored during a screenshot.

## Camera, movement and pointer

| Variable | Effect |
|---|---|
| `AURORA_DEMO_CAM="yaw,pitch,dist"` | Places the camera around the avatar |
| `AURORA_DEMO_CAMERA=<scenario>` | Camera scenario, including `head-follow`, `pelvis-follow` and `hand-follow` |
| `AURORA_DEMO_CROSSHAIR=dot\|cross\|circle\|legacy\|off\|image:<file>` | The mouselook crosshair in that shape for the session |
| `AURORA_DEMO_MOUSELOOK_COMBAT=1` | Mouselook combat aids and target markers on for the session |
| `AURORA_DEMO_HOVER_HEIGHT=<scenario>` | Manual/automatic avatar grounding and camera toggle |
| `AURORA_DEMO_TP=1` or `"x,y,z"` or `remote` | Teleport after loading |
| `AURORA_DEMO_TP_CAM=alt\|alt-off` | The camera on a point before the demo teleport, "Return after a teleport in the region" on or off |
| `AURORA_TP_SCREEN=legacy` or `alt` | The teleport screen of before 2026-10-17, to compare |
| `AURORA_DEMO_TP_NO_ARRIVAL=1` | The region never confirms the demo teleport |
| `AURORA_DEMO_TELEPORT_FAILED=<reason>\|empty` | Every teleport is refused with that reason: the Teleport failed popup |
| `AURORA_DEMO_TP_CANCEL=1\|locked` | The teleport screen's Cancel pressed during the demo teleport, or a teleport that cannot be cancelled |
| `AURORA_DEMO_TP_AWAY=1` | Departure out of range of the demo region, then return |
| `AURORA_DEMO_AUTO_UNMUTE=1` | Ambient sounds and sound effects muted, unmuted by the demo teleport |
| `AURORA_DEMO_AGENT_JITTER=<mm>` | Small position corrections of our avatar |
| `AURORA_DEMO_LINK=<ping ms>[,…]` | Our avatar moved by a stand-in simulator through a simulated link |
| `AURORA_DEMO_KEY=<arrow>[:pulse]` | Holds an arrow key (or presses and releases it, over and over) |
| `AURORA_DEMO_LAST_CHATTER=1` | The nearest resident speaks, then Ctrl+\ looks at them |
| `AURORA_DEMO_SIT=<n>` | Clicks n times on the Sit button |
| `AURORA_DEMO_SIT_TP=local\|region\|ao-local\|ao-region` | Sits on the nearest prim, then teleports from the seat (`ao-*`: with the AO on) |
| `AURORA_DEMO_STAND_FLY=ground\|object\|fly\|stand\|land\|locked\|fly-rlva` | Sits or flies for the floating Stand / Stop flying panel, then presses it |
| `AURORA_DEMO_MMO="x,y[,flags]"` | Mouse steering and optional world walking with both buttons |
| `AURORA_DEMO_DOUBLECLICK=walk\|run\|tp[,x,y]` or `menu` | Double click on the ground, its main menu entry |
| `AURORA_DEMO_TURN_SELECT=1` | The avatar turns to face an object selected while the camera is off it |
| `AURORA_DEMO_FIDGET=1` | The stock stand signalled, so the standing avatar's variants start |
| `AURORA_DEMO_URL_FLOATER=1` | The simulator asks for a web window (llOpenFloater) |
| `AURORA_DEMO_AVATAR_TRAVEL=<mode>` | Avatar navigation menu, approach, persistent follow and automatic flight |
| `AURORA_DEMO_NO_DIRECT_TELEPORT=1` | The region forbids direct teleport (the follow's teleport recovery is held unless we manage its estate) |
| `AURORA_DEMO_RCLICK="x,y"` or `tag` | Right click (context menu) |
| `AURORA_DEMO_TEXT_MENU=1` | Right-click menu of a text field (Cut, Copy, Paste…) |
| `AURORA_DEMO_MENU_SEARCH=<query>` | Main menu filtered by its search field |
| `AURORA_DEMO_POINTER=<points>` | Moves, clicks or holds the pointer over the interface |
| `AURORA_DEMO_HOVER=1` or `"x,y"` | Cursor swept, or resting on a pixel, on hover |
| `AURORA_DEMO_CLICKS=<ms>` | Clicks on the world at a regular rate |
| `AURORA_DEMO_LAND_BESIDE=1` | A hollow frame on bare land: a right click on the ground in it is the land's |
| `AURORA_DEMO_LOOKAT=1\|own[,x,y]\|targets\|leave[,x,y]\|ahead\|focus` | Gaze tracking and gaze of another avatar; `own` / `targets`: the look-at crosshairs; `leave`: an avatar looking at us logs off; `ahead`: our eyes come back straight when the look-at is turned off; `focus`: the camera focused on our own avatar, whose head and eyes then stare 1 m in front |
| `AURORA_DEMO_POINTING=1\|release\|private\|remote\|remote-release\|aim` | Editing arm and gun targeting, driven by local selection or received point-at effects |
| `AURORA_DEMO_BEAMS=1\|self\|legacy\|shape\|shape-legacy` | Selection and give beams: another avatar edits a cube and gives, or we edit one |
| `AURORA_DEMO_KEYBOARD=<layout>` | Default movement and letter shortcut keys according to the layout |
| `AURORA_DEMO_CHATCMD="<commands>"` | Types commands in the chat bar |

## Objects and building

| Variable | Effect |
|---|---|
| `AURORA_DEMO_ACTIONS=<mode>` | Cursors, object clicks, buying and paying |
| `AURORA_DEMO_HOVER_TIPS=<form>[:all][:noland][:avatars]` | Hover tips over objects, avatars and land (`avatars`: avatars alone) |
| `AURORA_DEMO_WORLD_CLICKS=<mode>` | Camera transparency, name-plate clicks, scripted attachments and the left button's script clicks |
| `AURORA_DEMO_DIALOG=<mode>` | llDialog menu, every scripted object's window |
| `AURORA_DEMO_BUILD="<script>"` | Script of the build tools |
| `AURORA_DEMO_TORTURED_PRIMS=1` | Hollow reversed sphere and ordinary prim controls |
| `AURORA_DEMO_BEACONS=1` | Object beacons and World overlays |
| `AURORA_DEMO_RENDER_TYPES=<kinds>` | Advanced › Rendering types: those kinds hidden from the start |
| `AURORA_DEMO_UI_FEATURE=off\|cycle` | Advanced › Rendering features › UI (Ctrl+Alt+F1): the whole interface off at frame 600 (`cycle`: back at 900) |
| `AURORA_DEMO_RELEASE_KEYS=1` | A vehicle script takes the movement keys: Advanced › Release keys enabled |
| `AURORA_DEMO_DEEP_PERMS=1\|run\|run-replace\|run-refuse` | Content permissions with objects inside objects: a chest of nested boxes |
| `AURORA_DEMO_BUILD_FRAME=<n>` | Start frame of the build script |
| `AURORA_DEMO_BUILD_FOCUS=off\|on` | Focus and camera following while editing |
| `AURORA_DEMO_BUILD_HANDLES=<percent>` | Size of the edit handles |
| `AURORA_DEMO_BUILD_EDGE=<edge>` | Move to the edge, hold then release |
| `AURORA_DEMO_BUILD_ECHO=<ms>` | The demo answers transform edits a round trip late |
| `AURORA_DEMO_BUILD_TAB=<tab>` | Tab of the build window; `features:light-picker` opens the projector texture picker |
| `AURORA_DEMO_BUILD_SIZE=<width>,<height>` | Initial dimensions of the construction window |
| `AURORA_DEMO_CONTENTS_CAP=0` | The region without CreateTaskInventoryItem: New script by RezScript, New notecard disabled |
| `AURORA_DEMO_CONTENTS_ITEMS=<n>` | The demo object holds `n` contents items, to profile the Contents list with `contents-perf` |
| `AURORA_DEMO_OBJECT_SNAP=1\|on` | Boxes to snap together with "Snap to objects" |
| `AURORA_DEMO_MOVE_HOLOGRAM=moving\|start` | The hologram of a move, for a build script |
| `AURORA_DEMO_PARTICLE_EDITOR=1\|fountain\|inject` | Build › Edit particles on the object selected by `AURORA_DEMO_BUILD` |
| `AURORA_DEMO_BUILD_OPTIONS=hidden,light,probes,locked,copyable,no-group` | Build › Options switched from the start |
| `AURORA_DEMO_COLOR_PICKER=<mode>` | Colour picker and gestures offline |
| `AURORA_DEMO_SCRIPTS=<mode>` | Editing and saving scripts offline |
| `AURORA_DEMO_SCRIPT_RECOVERY=1\|recover\|edit` | Copies of unsaved scripts and their recovery at login |
| `AURORA_DEMO_EDITOR_SYNC=1\|<port>` | External script editor sync with a local demo editor |
| `AURORA_DEMO_LSL_BRIDGE=1` | Messages of the Firestorm LSL bridge (hidden) |
| `AURORA_DEMO_MOVELOCK=<mode>` | Bridge lifecycle/lock and native sitting choice; see details below |
| `AURORA_DEMO_BRIDGE_QUERY=radar\|scripts\|object\|error` | Bridge altitude correction, basic script and extended object-information reports |
| `AURORA_DEMO_FLEXIBLE=1\|missing-params` | Flexible prims: gravity, tension, wind, force, moving parent and default-parameter fallback |
| `AURORA_DEMO_TEXREFRESH=1\|auto` | "Refresh textures" on a panel whose cached texture is stale |
| `AURORA_DEMO_SCULPT_ZERO=1` | Subtype-zero sculpt classification beside torus and sphere controls |
| `AURORA_DEMO_SCULPT_MISSING=1\|late` | A sculpt whose map is missing: the sphere placeholder, then its torus with `late` |
| `AURORA_DEMO_TEXTURE_MISSING=1` | Boxes whose texture is missing: the Legacy Viewer's grey, never the rez grid for ever |
| `AURORA_DEMO_SLIDESHOW=1[,<s>][,net=<ms>][,mbps=<m>][,crowd=<n>][,preload]` | A panel whose texture a script changes every few seconds, its pictures downloaded from a local server |
| `AURORA_DEMO_BOM_REZZED=1\|pbr` | Ground BOM placeholders, or PBR BOM maps on a ground box and an attachment |
| `AURORA_DEMO_OBJECT_MENU=<mode>` | Object actions, scene menus, object profile and pathfinding readers |
| `AURORA_DEMO_OBJECT_EXPORT=collada\|obj\|gltf` | Object › Save as › Collada / OBJ / glTF on a linked lamp, its rights and texture files |
| `AURORA_DEMO_OBJECT_EXPORT_FILE=<path>` | With the above: Save as writes that file without the file dialog |

**Beacon details.** `AURORA_DEMO_BEACONS=1` adds seven labelled sources, including an invisible scripted cube. `lines`, `highlights` and `off` isolate the two render modes; `hidden-particles` keeps the source marker while hiding emitted particles. `parcels` frames the terrain boundaries and ownership colours. `owned` opens My land with an offline parcel and group contributions. `guides` adds a light prim and turns on Bounding boxes for lights, Region corners and Chat range spheres: look for the white bounds and the yellow radius box of the light, the whisper, say and shout rings around the avatar (hidden by the ground and objects in front of them), and the labelled amber beacons of the region's far corners. Check each source switch, Scripted versus Touch, width, both master switches off, and closing/reopening the floater without losing the active filters. The grid check compares real sound/particle/media sources, linked children, attachments, neighbouring parcels and the personal holdings list with the Legacy Viewer.

**Rendering types details.** `AURORA_DEMO_RENDER_TYPES` takes the kinds to hide, separated by commas: `terrain`, `water`, `sky`, `clouds`, `objects`, `avatars`, `animesh`, `trees`, `grass`, `particles`, and `unloaded`, which leaves the objects not loaded (Load objects off: no prim, mesh or animated object that is not worn, while the avatars and what they wear stay) (unknown words are left aside). With `AURORA_DEMO_BARS=hidden` and a capture at frame 900: `objects` leaves the avatar on the bare terrain, the plaza's shadows gone; `avatars,animesh` leaves the name tag over an empty spot; `terrain,water` shows the sky under the plaza; `terrain,water,sky` a flat clear colour instead of the sky's gradient. Then open Advanced › Rendering types: the ticks match, and ticking back draws the kind at once. The grid check compares Develop › Rendering Types of the Legacy Viewer in a busy region (Avatars hides worn objects too; Animesh, Trees and Grass apart).

**UI rendering feature details.** `AURORA_DEMO_UI_FEATURE=off` unticks Advanced › Rendering features › UI at frame 600, as Ctrl+Alt+F1 (Ctrl+Shift+F1 on Linux) does: capture at frame 700 or later. Only the world is left: no bar, window, toast, chat line, name tag, floating text, beacon nor selection outline; the HUD attachments stay (with `AURORA_DEMO_HUDS=1`), and so does RLVa's overlay (`AURORA_DEMO_RLVA=overlay`). The clicks go to the world, and the shortcut brings everything back where it was, the hidden interface (Alt+Shift+U) or immersive mode included. `cycle` turns it back on at frame 900: capture at frame 1000 to see the interface again. The grid check compares Advanced › Rendering Features › UI of the Legacy Viewer in a busy region.

**Release keys details.** `AURORA_DEMO_RELEASE_KEYS=1` makes a vehicle script take the arrow keys and Page Up / Down at frame 400 (taken, not passed on), as llTakeControls does. Advanced › Release keys is then enabled (it is greyed without the variable); choosing it sends ForceScriptControlRelease, the demo region answers with the releases and the entry is greyed again. With `AURORA_DEMO_MENU_SEARCH=` a word of the label in the interface's language (`release` in English, `touches` in French), `AURORA_FPS_LIMIT=60` and a capture at frame 640, the entry shows under Advanced in the main menu's search. From frame 400 the script has taken left/right outright, so those keys do not turn the avatar or the camera ([#3450](https://github.com/Aurora-Viewer/Aurora-Viewer/issues/3450)). Walking keys still move the avatar in this offline demo; on a grid the region is what stops them. Choosing Release keys restores turning.

## HUDs

| Variable | Effect |
|---|---|
| `AURORA_DEMO_HUDS=<mode>` | Worn HUDs: display, touch, Shift-click, move, edit |
| `AURORA_DEMO_FLOATING_TEXT=<mode>` | Floating-text baseline and multiline reference fixtures; `background` for the floating text options |
| `AURORA_DEMO_WORN=<mode>` | Object worn on the body: animated attachment point, menus, Edit, Inspect, derender of a linked part, inventory double-clicks, pause while edited, temporary detach, temporary attachments in Appearance |

## Avatars and animations

| Variable | Effect |
|---|---|
| `AURORA_DEMO_ANIM_LOOP=1\|sync\|sync-edit\|resync` | Animation loops, sequences, stops and synchronization after delayed loading, editing or Ctrl+S |
| `AURORA_DEMO_ANIM_SPEED=0.1..2` | Starting session animation speed (Advanced › Animation Speed) for every avatar and animesh; combine with `AURORA_DEMO_ANIM_LOOP` |
| `AURORA_DEMO_PELVIS_CONSTRAINT=1` | An animation constraint carrying the avatar's body out of sight, 4 s out of 8 |
| `AURORA_DEMO_AO=<mode>` | Offline AO manager, compact toolbar controls and movement scenarios |
| `AURORA_DEMO_ANIMESH=1` | Animated objects (animesh); `points`: a bar rigged to an attachment point the animation turns; `far`: an animesh carried far by its animation and one worn far from its point |
| `AURORA_DEMO_ANIMESH_TRIS=<n>` | Triangles added to the demo's rigged mesh |
| `AURORA_DEMO_CLOUD=1` | Avatar loading clouds |
| `AURORA_DEMO_CLASSIC=1` | Classic avatars: shapes and bakes with alpha |
| `AURORA_DEMO_SHAPE_MORPH=1` | The Wolf and the crowd change shape every 200 frames, gliding over 0.65 s |
| `AURORA_DEMO_DEFORM=1`, `reset`, `reset-anim`, `self`, `self-reset` or `legs` | An avatar deformed by a finished pose, and "Reset skeleton"; `legs`: the body measured on animated legs |
| `AURORA_DEMO_EMOTE=<expression>[,<hand pose>][,signal][,self]` | A facial expression and a hand pose from an animation (system body) |
| `AURORA_DEMO_PHYSICS=1\|still\|off\|classic\|rock` | Avatar body physics: balls on the breasts, belly and butt bounce as the avatars hop |
| `AURORA_DEMO_DERENDER=menu\|inspect\|avatar\|hat` | A resident's Inspect, Derender and the Asset blacklist window |
| `AURORA_DEMO_FRIENDS_ONLY=1\|friend` | Show Friends Only: the other avatar leaves at frame 700 and comes back at 900 |
| `AURORA_DEMO_SEAT_KILL=1` | A seat deleted under the resident sitting on it |
| `AURORA_DEMO_DISPLAYNAME="<name>"` | Display name change (simulated) |
| `AURORA_DEMO_DISPLAYNAME_ERROR=<error_tag>` | Server error on the name change |

## Rendering and environment

| Variable | Effect |
|---|---|
| `AURORA_DEMO_TERRAIN_CROSSING=1` | Two render-origin crossings preserving the transition position (#2335) |
| `AURORA_DEMO_PARCEL_VISIBILITY=<mode>` | Parcel content isolation and same-owner neighbours |
| `AURORA_DEMO_PARCEL_ENV=<mode>` | Environment saved for a parcel, walking off it and back |
| `AURORA_DEMO_PARTICLES=<mode>` | Wind and smoke particles, region wind comparison, a leash chain, a ribbon track on the ground, a worn emitter, an aura against the avatar, particle load, or an aura in a crowd beyond the particle limit |
| `AURORA_DEMO_PLANAR=1` | Slabs with planar texture mapping |
| `AURORA_DEMO_LOD_FADE=1` | Glowing spheres, tori and two Linden trees along the path, our avatar walking forward and back: their levels of detail change both ways (smooth changes, `AURORA_LOD_FADE`) |
| `AURORA_DEMO_PBR_OVERRIDE=1` (or `alpha`) | GLTF material override (`alpha`: overrides with a zero base color alpha) |
| `AURORA_DEMO_PBR_METAL=1` | White PBR metal, polished to rough, and a cube with an occlusion map |
| `AURORA_DEMO_GLOSSY_BUMPS=1` | An upright polished PBR panel with a bump normal map, seen along its face (ray-traced reflections) |
| `AURORA_DEMO_CHROME_RIM=1` | A polished rod half sunk into a dark panel, a degree off the level: a mirror's rim against a dark body (TAA, reflections) |
| `AURORA_DEMO_SATIN=1\|room` | Satin PBR metal from a roughness of 0.15 to 0.55 and a frame of thin dark bars (blurred ray-traced reflections); `room`: inside the closed room of `AURORA_DEMO_PROBE_ROOM` |
| `AURORA_DEMO_PBR_EMISSIVE=1\|sided` | Emissive PBR spheres or transparent single-/double-sided faces |
| `AURORA_DEMO_RT_WALK=1` | Our avatar, heavy and in a hat, walks: its ray-traced shadow follows it |
| `AURORA_DEMO_RT_SWITCH=<frame>[:<frame>]` | Ray tracing turned on at these frames, as Preferences would: no long frame |
| `AURORA_DEMO_PBR_MIXED=1` | One cube with white PBR metal on every face but 4, which keeps a red legacy texture (#4467) |
| `AURORA_DEMO_BOUNCE=1` | A white floor and box between a red and a green wall (GTAO's indirect light) |
| `AURORA_DEMO_STAINED_GLASS=sun\|lamp` | Red, green and blue panes over a white slab: the traced light they let through is coloured |
| `AURORA_DEMO_LIGHT_PANEL=1` | A ceiling light panel with a cube hung beside it: the cube casts the panel's traced shadow |
| `AURORA_DEMO_SHIMMER=1` | A long glossy plate with a fine repeated normal map (specular anti-aliasing) |
| `AURORA_DEMO_TEXANIM=1` | Texture animations (llSetTextureAnim) |
| `AURORA_DEMO_GLOW_LAYERS=1` or `shell` | Transparent glowing layer over a glowing skin |
| `AURORA_DEMO_PROJECTOR=1`, `point`, `cluster`, `cluster-orbit`, `cluster-scan` or `cluster-bench` | Projectors and overlapping shadow-map transitions |
| `AURORA_DEMO_SKY=<gamma>[,<haze>[,<ambient>[,<probe ambiance>[,<sun colour>]]]]\|midday` | EEP sky with this gamma, classic unless it has a probe ambiance; or the library Midday |
| `AURORA_DEMO_WATER_EEP=<fresnel offset>,<fresnel scale>,<blur>,<normal scale>[,<fog r,g,b>[,<fog density>]]` | Water of the `AURORA_DEMO_SKY` day with these values, out-of-range ones included |
| `AURORA_DEMO_SKY_FLAGS=<flags>\|none` | Settings flags of the `AURORA_DEMO_SKY` day (rights of the sky and water snapshots) |
| `AURORA_DEMO_SKY_OPTICS=rainbow\|halo\|clear` | Rainbow or 22° halo in the sky |
| `AURORA_DEMO_CLOUDS=fair\|broken\|stratocumulus\|overcast` | Volumetric clouds (Preferences › Clouds on) under a fixed sky of that cloud type |
| `AURORA_DEMO_CLOUDS_PITCH=<degrees>` | Camera pitch of `AURORA_DEMO_CLOUDS` (default 12; 2 shows the clouds at the horizon) |
| `AURORA_DEMO_HORIZON=<eye height m>[:flat\|:<radius km>]` | Planet curvature on (the Earth's radius, or the one given; `flat` off) and a level view over the void sea from that height |
| `AURORA_DEMO_NIGHT_SKY=real\|legacy[:<azimuth>,<elevation>]` | The night sky's stars at midnight, the camera looking at the sky |
| `AURORA_DEMO_NIGHT_SKY_PLACE=<latitude>[,<gain>[,<milky way>]]` | Where the real sky is seen from, its stars' brightness and the Milky Way's |
| `AURORA_DEMO_NIGHT_SKY_CLOCK=<longitude>[,<YYYY-MM-DDTHH:MM>]` | The real sky's hour from the clock at this longitude, at a fixed UTC moment if given |
| `AURORA_DEMO_OCCLUSION=1\|edge` | Wall with hidden objects (occlusion test); `edge`: cubes in plain view beside a near wall |
| `AURORA_DEMO_DEBUG="<overlays>"` | Debug overlays |
| `AURORA_DEMO_EEP_PARCEL=<mode>` | EEP environment of the region and the parcel |
| `AURORA_DEMO_ENV_SELECT=<mode>` | Environment picker |
| `AURORA_DEMO_ENV_EDITOR=<mode>` | Sky, water and day cycle editors |
| `AURORA_DEMO_ENV_KEYS=u\|y\|n\|x\|j[:hdr][:<frame>]` | World › Environment shortcut pressed (Ctrl+Shift + the letter); `hdr`: the presets' skies lit by the reflection probes |
| `AURORA_DEMO_DOF=<f>:<m>[:debug]` | Depth of field at this aperture and focus distance |
| `AURORA_DEMO_WINDOW_SIZE_SWITCH=<frame>:<w>x<h>[,…]` | The window resized at these frames (logical pixels) |
| `AURORA_DEMO_AA_SWITCH=<frame>:<mode>[,…]` | Anti-aliasing (or frame generation) changed at these frames, as Preferences would |
| `AURORA_DEMO_BLEND_ORDER_SWITCH=<frame>:<order>[,…]` | Order of transparent surfaces changed at these frames, as Preferences would: the log gives the longest frame |
| `AURORA_DEMO_STEEP_HILL=1` | A 10 m mound north-east of the plaza, its sides past 45° |
| `AURORA_SUN_RAYS=<0..1>\|off` | The sun's and the moon's shafts at this strength, or none, whatever Preferences say |

## Load and smoothness

| Variable | Effect |
|---|---|
| `AURORA_DEMO_TEXTURES=<n>` | Texture load test: n cubes |
| `AURORA_DEMO_TEXTURES_CHURN=1` | With `AURORA_DEMO_TEXTURES`: textures renewed |
| `AURORA_DEMO_CROWD=<n>[,busy]` or `<n>,<worn>[,<triangles>]` | Sync load test: n avatars; with `busy` what the sync still places itself, with `<worn>` avatars dressed in rigged meshes |
| `AURORA_DEMO_CROWD_SKIN=mix`, `1`, `2`, `3`, `4` or `sparse` | With `AURORA_DEMO_ANIMESH=1` and `AURORA_DEMO_CROWD=<n>,1,<triangles>`, give each dancer one dense rigged shirt |
| `AURORA_DEMO_MATERIAL_ARRIVALS=<seconds>` | The crowd's worn prims and meshes use a legacy material, and a material nobody uses arrives every `seconds` |
| `AURORA_DEMO_IMPOSTOR_FLIP=<seconds>` | The avatar limit alternates between its setting and one every `seconds` |
| `AURORA_DEMO_EDGE_FADE=<seconds>[,<near m>,<far m>]` | Rows of objects, and a draw distance that goes out and back every `seconds` |
| `AURORA_DEMO_OVERDRAW=<n>` | Overdraw test: n rows of opaque walls |
| `AURORA_DEMO_ALPHA_MASK_AB=<shape>:<layers>:<mode>[:touch]` | Static layered alpha faces for the offline Mask/Blend A/B (#1696); `marsh:<tufts>`: cut-out grass in and by the lagoon (#3442); `shells:<layers>[:white][:inside]`: faint spheres one inside the other, seen from outside or from within (#5563) |
| `AURORA_DEMO_ALPHA_SORT=<mode>` | Original three-face DAE/PNG fixture in the world or worn as a HUD |
| `AURORA_ALPHA_FACE_SORT=0\|1` | World/HUD nonrigged alpha face-depth sorting, on by default; 0 retains object-centre sorting for A/B |
| `AURORA_DEMO_STREAM=<n>[,<wave>][,leave][,j2k=<folder>][,net=<ms>][,size=<m>]` | Streaming stutter test; with `net=`, textures downloaded from a local server |
| `AURORA_DEMO_REZ_EFFECT=1\|loop\|styles\|cold` | The rez effect: objects and an avatar appearing, dressing and leaving in front of the camera; `styles`: its three looks side by side; `cold`: a cold arrival with slow textures |
| `AURORA_REZ_EFFECT=0\|1` | The rez effect off or on, whatever the setting |
| `AURORA_REZ_STYLE=1\|2\|3` | The rez effect's look: grid, scanlines, wireframe (3, the one chosen, by default) |
| `AURORA_DEMO_ARRIVAL=<folder>[,net=<ms>][,bw=<Mb/s>][,n=<objects>][,turn=<s>][,avatars=<n>][,worn=<m>][,pbr=1][,meshfail=<s>][,run=<number>]` | Arrival test: objects, meshes and animated avatars all around, every asset downloaded from a local server |
| `AURORA_DEMO_HAIR=<layers>[,<segments>[,<empty>[,<period>]]]` | Transparent face load: stacked shells on the avatars |
| `AURORA_DEMO_HALO=1` | A wide translucent pane 3 m ahead of the start position, facing the camera (#556) |
| `AURORA_DEMO_ALPHA_PLANES=<n>[,<alpha>[,<spacing>]]` | `n` translucent panes filling the view ahead of the start position: `n` blended layers on every pixel; spacing 0: coplanar |
| `AURORA_DEMO_GLASS_PATCH=<percent>[,<alpha>]` | One translucent pane covering that part of the view (10 % by default), the rest holding no blended face: what the stochastic transparency spends outside the transparency |
| `AURORA_DEMO_OIT_COLUMN=<tubes>[,<alpha>]` | A tall translucent column of nested tubes with a fine woven texture, left of the start view: many curved blended layers for the transparency in each anti-aliasing mode |
| `AURORA_DEMO_BLEND_AO=1` or `layer` | A face whose two halves differ in alpha mode, under a hat brim, ahead and left of the start position (#882); `layer`: two skin spheres in niches, one under a layer that fades in soft patches |
| `AURORA_DEMO_SOFT_BLEND=1` | A glass desk top and a pane of streaked glass over shelves, left of the start view: glass whose opacity varies within a face, under things that occlude it |
| `AURORA_DEMO_WET_LAYER=1` | Three spheres under transparent shells, two with a shiny blended legacy material: the wet layers of mesh bodies (#1420) |
| `AURORA_DEMO_MIRROR=1` | A closed room with a mirror, our avatar facing it, lace, red glass and a black shiny ball between them (#3479) |
| `AURORA_DEMO_MIRROR_METAL=1` | With `AURORA_DEMO_MIRROR`: the mirror's panel in polished PBR metal, 5 cm thin (its face 2.5 cm off the probe's plane); with SSR on, the mirror must still show our avatar's front, not SSR's copy of its back (#3375) |
| `AURORA_DEMO_MIRROR_RECOLOR=1` | With `AURORA_DEMO_MIRROR`: in the place of the red glass, a box of two materials whose colour a script changes every other frame; its image in the mirror must hold still |
| `AURORA_DEMO_LASHES=1` | With `AURORA_DEMO_HAIR`: a red ball worn inside our hair, as eyelashes behind a fringe |
| `AURORA_DEMO_HAIR_CARDS=<n>[,layered[,outer]][,long]` | Our avatar wears one face of `n` soft strand cards, overlapping in a shuffled order, or layered as a hair is made (#935); `long`: down to the waist |
| `AURORA_DEMO_SHEER=1\|skin\|skin254\|skinsolid` | Our avatar wears a sheer knit dress over a red layer drawn after it (#1300); or a skin-toned shell alone, for the shadows on an avatar's skin |
| `AURORA_DEMO_DOME=<radius>[,shells\|pbr\|clouds\|pbrclouds[,<opacity>]]` | An opaque sculpted sphere turned inside out around the plaza, `radius` metres wide (`1`: 14 m): a sky dome, for the shadows it must not cast (#3895); `shells`, `pbr`, `clouds` or `pbrclouds`: a second, blended shell inside it |
| `AURORA_DEMO_DOME_GAP=<share>` | How far inside the first shell the second lies, as a share of the radius (0.03) |
| `AURORA_DEMO_DOME_SHAPE=<height>[,<map side>]` | That dome's height as a share of its width (1) and the side of its sculpt map in texels (a power of two from 8 to 256; 64): a flattened dome, a dome of a few wide facets |
| `AURORA_DEMO_DOME_VIEW=<azimuth>,<elevation>` | With that dome, the camera 40 m above the plaza's centre (lower in a dome too small for that) looks at the dome's wall that way (degrees) |
| `AURORA_DEMO_SOFT_MASK=1` | Our avatar wears a rigged band around the hips whose texture counts as a mask: it must fade softly, not be cut (#1492) |
| `AURORA_DEMO_BUMP=tall`, `wide` or `sphere` | The normal-mapped test panel stretched 4:1, its normal map denser across or along it; or a low-poly ball with a baked normal map (tangent frame) |
| `AURORA_DEMO_LEGACY_BUMP=1` or `matrix` | Legacy bump presets and normal-map precedence; `matrix` covers all four Shininess levels |
| `AURORA_DEMO_MASK_ZERO=1` | The holed test panel with a Mask legacy material whose cutoff is 0: drawn whole |
| `AURORA_DEMO_PANEL_ALPHA=<0..1>` | The face alpha of the plaza's alpha-mode test panels (0.98: 2 % transparency); a transparent emissive mask blends (#4517) |
| `AURORA_DEMO_MASK_255=<alpha>` | A texture of flat alpha 250-254 on two panels; the one with a Mask of cutoff 255 is hidden; 255: no alpha channel, shown whole (#2276) |
| `AURORA_DEMO_RIGGED_PROP=1` or `<file>.mesh` | A rigged mesh chain rezzed on a cube ahead of the start position, and the same chain worn by our avatar; a file name: its mesh asset written there too |
| `AURORA_DEMO_WEAR=<folder>` | Our avatar wears every rigged `.mesh` file of the folder, with the system body hidden under them |
| `AURORA_DEMO_COPLANAR_LAYERS=1` | A worn dark layer lying exactly on a worn skin, in eight strips behind our avatar; `aux`: a blended bake over an add-on's own opaque face |
| `AURORA_DEMO_MESH_BODY=1` or `rezzed[,side=<m>]`, with `,masked`, `,creased`, `,slats` | A smooth rigged mesh body with stockings, worn beside our avatar's own; `rezzed`: the same mesh standing still in the world; `masked`: its skin alpha-masked; `creased`: a crease round each thigh and two lamps behind it; `slats`: a roof of boards over it that hides half the sky |
| `AURORA_DEMO_VEILS=<n>[,<strings>[,<gap cm>]]` | A hall hung with `n` lace curtains, some crossing the others, and glowing strings among them: order and cost of many blended layers |
| `AURORA_DEMO_COPLANAR_DECAL=1`, `mask`, `blend` or `layers` | Two dirt strips blended over a grass face of the same static mesh, 9 m along the start view (#3059); `layers`: three blended faces on it and on one another |
| `AURORA_DEMO_LOD_REPAIR=1`, `switch`, `field` or `worn` | A mesh with collapsed levels of detail, one with heavy levels and one whose levels have the wrong shape, as uploaded and repaired, in rows at 6.5, 10, 36 and 71 m along the start view; `switch`: the two settings go off, then on again; `field`: one dense mesh in rows from 2.5 to 14 m, through the lighter versions of its high level; `worn`: the avatars of `AURORA_DEMO_CROWD` wear a dense rigged knot, through the lighter versions of what an avatar wears |
| `AURORA_DEMO_LOD_FILE=<path>` | With `AURORA_DEMO_LOD_REPAIR=field`: the mesh of the rows is this glTF or COLLADA file of the tester's, in place of the knot |
| `AURORA_DEMO_FOLIAGE=1` | The same cut-out foliage panel at 5, 10, 20, 35 and 60 m along the start view (alpha coverage of the mips) |
| `AURORA_DEMO_PLANTS=1`, `far`, `dense` or `hedge[,<turn>]` | Linden trees and grass: every species near or far along the start view, a forest, or pines close to the eye that the view turns past |
| `AURORA_DEMO_SOFT_SHADOWS=1`, `near` or `slope` | A pergola, a 14 m pole, a table, a thin post and a sphere on a pale receiving plate in a 35 degree sun, soft shadows on (`near`: at 0.4 of the distance) |
| `AURORA_DEMO_BLEND_SHADOWS=1`, `behind`, `heads`, `heads-opaque` or `dense` | Alpha-blended panels in the sun (greenhouse pane, face and texture alpha), a nearly opaque pane before a shadow, heads with a blended or opaque cheek, or 400 greenhouse panes |
| `AURORA_DEMO_FEET=opaque` or `blend` | A shoe on each foot of our avatar and of the crowd, and two blocks on the ground (contact shadows) |
| `AURORA_DEMO_LIGHTS=<n>` | Local light load: n small lights in the crowd |
| `AURORA_DEMO_LAMP_BLINK=<frames>` | A lamp ahead of the start view, switched off and on every `frames` frames |
| `AURORA_DEMO_LAMP_MOVE=<frames>[,<stop>]` | The same lamp carried from side to side behind a post, a crossing every `frames` frames |
| `AURORA_DEMO_LAMP_ROWS=1` | 64 small lamps in an 8 × 8 grid over a pale plate with seven low walls, ahead of the start view and seen from above it: a still, mostly shadowed floor that about twenty traced lamps reach |
| `AURORA_DEMO_LAMP_WALK=1`, `wide`, `crease`, `crease-low`, `slats`, `ring`, `back` or `beam` | A wall along the walk of `AURORA_DEMO_RT_WALK`, three street lamps (or one large lamp close by) and four posts: the lamps' traced shadows of the avatar that walks and of the posts that stand; or two balls 2 mm apart seen close: a lamp's shadow in a tight crease; or a ring of lamps about the avatar's blended hair and clothes, or one lamp or projector behind them |
| `AURORA_DEMO_REFLECT_EDGE=1`, `edge`, `turn` or `up` | A pillar and a cube before a mirror laid on the ground, in an open place: what a traced reflection and the indirect light show of a face must not change as it leaves the screen |
| `AURORA_DEMO_THIN_SHADOWS=1\|turn\|slit\|shade\|bars[,turn]` | Thin rods and wire loops over a pale slab ahead of the start view, for the shadows of parts thinner than a pixel; `turn` turns the view from side to side over them; `slit`: two sheets a hairline apart, for a line of sunlight as thin; `shade` and `bars`: a roof of slats, for the shade little of the sun reaches |
| `AURORA_DEMO_SKIRT=1[,plain\|solid\|worn\|pale\|onesided\|sway\|clearance=<m>\|strand=<m>]` | Two long skirts with fringed hems on a pale floor, for the traced indirect light on the ground under a hem |
| `AURORA_DEMO_PROBES=1` | Two manual reflection probes on the plaza (a box and a sphere), and a yard of about 700 stacked prims, lamps and six manual probes around (108, 104), for profiling the probes' cost (`AURORA_PROBE_REFRESH`, `AURORA_PROFILE`); start at `AURORA_DEMO_POS="100,100"` |
| `AURORA_DEMO_SELECT_TRACES=1` | A deep stack of torus prims ahead of the start position, each with its own geometry, for the press/search traces (`AURORA_DEMO_BUILD=select-traces`) |
| `AURORA_DEMO_PROBE_ROOM=<ambiance>[,box\|inner][,shiny]` | A closed room with a lamp at `AURORA_DEMO_POS="100,100"`, and a manual probe of that ambiance: a sphere crossing the floor, a box filling the room, or a box on its inner faces; `shiny` makes the room shiny |
| `AURORA_DEMO_DECK=1`, `below`, `map` or `map-below` | A wide pale deck 3 m over a white floor, 60 m above the plaza, seen from beside or from under it; `map`: its material has a white emissive colour and a black emissive map (no glow) |
| `AURORA_DEMO_NEON_ROOM=1`, `closed` or `dark` | A room with a doorway, a red wall and two emissive neons, a covered porch outside, our avatar inside: the traced global illumination against `AURORA_GI=0` and `AURORA_RT_GI=0` |
| `AURORA_DEMO_GLITTER=1\|close\|rods\|pebble\|gentle\|large` | With `AURORA_DEMO_NEON_ROOM`: four polished panels with a grain normal map, three thin polished rods and a white emissive strip in the room (ray-traced reflections); `close`: the grain drawn large; `rods`: the view on the rods; `pebble`: a pebbled map; `gentle`: the grain tilted under 10°; `large`: the pebbles thirty pixels wide |
| `AURORA_DEMO_PARKED=1`, `solid`, `open`, `balls` or `slit`, then `,polished[=<roughness>]`, `,clearance=<m>`, `,frame`, `,round`, `,sheet`, `,lamps` or `,gap=<mm>` | A body the size of a parked van low over a slab, spheres hovering over it or two sheets a gap apart: the traced light, the shadows and the reflections under them |
| `AURORA_DEMO_GEOMETRY=<mb>[,<mb per second>]` | Geometry load: meshes filling the geometry arena |
| `AURORA_GPU_OOM=<mb>[,<seconds>[,<after>]]` | Video memory full: every growth of a GPU buffer or texture page of at least that size fails, for the whole run or that long, from the start or `after` seconds |
| `AURORA_GPU_OOM_TARGETS=<seconds>` | Video memory full for the render targets, that long after the start |
| `AURORA_STAGING_OOM=<KB>` | Video memory full for the staging buffers of the journal's writes of at least that size (`0`: all of them) |
| `AURORA_STAGING_OOM_SECONDS=<s>` | With `AURORA_STAGING_OOM`: the refusals end that many seconds after the first staging buffer asked for |
| `AURORA_GPU_OOM_START=<seconds>` | Video memory full while the renderer is made, that long after the start |
| `AURORA_GPU_OOM_UI=1` | Video memory too full even for the interface's buffers at the start |
| `AURORA_GPU_OOM_FIRST_USE=<seconds>` | Video memory full for the targets made on first use (selection outline, depth of field, photo look, RLVa, TAA history), that long |
| `AURORA_GPU_OOM_STILL=1` | Video memory full for the constants of a photo's later traced rounds |
| `AURORA_GPU_OOM_BLAS=<seconds>[,<after>]` | Video memory full for the ray tracer's acceleration structures, that long, from the first one or `after` seconds |
| `AURORA_DEMO_TURN=<degrees per second>[,<s turning>[,<s still>]]` | Fast camera turns, again and again |

## Interface

| Variable | Effect |
|---|---|
| `AURORA_DEMO_TOOLBAR=1` | Open the "Toolbar buttons" window; the bars mockup's custom state, side toolbars, labels. |
| `AURORA_DEMO_ITEM_BUTTONS=1\|drag\|place\|missing` | Inventory items as toolbar buttons: a landmark and a renamed environment on the bottom bar; `drag` drops a landmark from the inventory onto it, `place` one held without full permissions, `missing` shows the button of an item the inventory does not have. |
| `AURORA_DEMO_AREA_SEARCH=1\|market,select\|card\|filters\|table\|owners\|…` | Open Area Search on the plaza or a market of 360 pieces; options separated by commas |
| `AURORA_DEMO_TEXTURE_LIBRARY=<mode>` | Compact inventory library with synthetic folders, eight types and thumbnails. |
| `AURORA_DEMO_UNINSTALL=confirm\|running\|result\|left` | "Remove Aurora from this computer" as a dry run: its confirmation, or the result window. |

`AURORA_DEMO_UNINSTALL` opens Preferences › Language and updates on the
action. `confirm` shows the confirmation and its list (the demo's made-up
link classes, notification identity and two saved logins);
`running` the result window while the removal works; `result` the window
once the dry run finished, with the folders that remain, read from the
viewer's path helpers (shown from `%APPDATA%`, `%LOCALAPPDATA%` or `~`);
`left` the same window scrolled down to those folders and their "Open
folder" buttons.
In demo mode, and with `AURORA_DEMO=1 aurora-viewer --uninstall`, nothing is
read from or removed in the registry, the desktop files, the credential
store: the log says what a real removal would do. Capture after
frame 700 in English, French and Japanese.

`AURORA_DEMO_AREA_SEARCH`: options separated by commas. `1` opens the window;
`market` adds 360 pieces of furniture of several owners, creators, land impacts
and kinds; `select`
takes the third row, `card` too with its card open; `parcel` restricts to the
agent's parcel, `sale` to what is for sale, `search` searches the localized
fountain name, `menu` right-clicks the second row, `filters` opens the filters,
`regex` a wrong expression, `owners`, `table`, `all-columns`, `distance`,
`sale-list` and `3d` grow that tile (or show that tab), and `link` round-trips a
fountain search through the SLapp parser. Capture after frame 740 in English,
French and Japanese, at `AURORA_TEXT_SIZE=1`, `1.5` and `2`, at its first and its least size. Check
the chart's handles (drag, arrows, Shift + arrows), a drag over the bars, the
kinds' three states and the chips, the sort of every column, the sideways scroll
with the name in view, the folded and open card, Reset, Save as default, Copy as
link, the separate resets of the "…" menu, Refresh preserving filters, Select
several, Ctrl+A and the arrow keys in the list, Inspect, Zoom / double click,
Copy UUID, the top row selected as the window opens and for each new search or order (kept while you walk, replaced by the first click even with Ctrl, and none after Clear selection until another search), the 3D view empty once nothing is, and the toolbar button
reopening a minimized window. The right-click menu (`menu`): Ctrl and Shift clicks select
several rows and every entry acts on all of them; Sit, Teleport to and Buy need
one row (Buy one for sale), Zoom one within the draw distance; a right click
outside the selection selects that row alone; Select all, Clear selection and
Filter my objects (the owner field, opened). Edit, Delete (with its question),
Return, Inspect, Touch, Derender & blacklist and Sit work on the demo objects. On the grid, compare the received roots with the Legacy
Viewer, check parcel boundaries and neighboring regions, linked prim names,
group-owned objects, late name replies, derez/movement and region changes.
Check all six text fields and whole-field regex (including invalid patterns),
owner permission masks, required/excluded flags, min/max price and precise
distance, each click action and current parcel. Every edit updates results immediately
without hiding the table. Results, Search, Filters and Ranges are left-aligned tabs;
the table remains below every selected form. Results hides the form to give
the table more room. Columns
remains a right-aligned popout. Reset at the bottom right clears the current section's
settings; the table's Reset clears all search fields and filter options. Save as
default persists options without search text. Column visibility survives
reopening/restarting; LI and prim count sort numerically. Copy as link restores
the search rules when clicked in chat. Include attachments with child prims
excluded: attachment roots must still appear, and their children only when
enabled. Grid validation is performed by the human, without sharing credentials.
Keep a Build/Inspect selection while requests are arriving: it must stay selected.
Objects outside the viewer's received scene cannot be enumerated by this window.

`AURORA_DEMO_TOOLBAR=contexts-bug|contexts-menu|contexts-navigation|contexts-status|contexts-balance|contexts-clock|contexts-fps|contexts-media|contexts-music|contexts-volume|contexts-notifications|contexts-inventory`
right-clicks the actual control at frame 400. Every context has the same
sections: the control's own actions, Button settings (Remove button),
Block settings with the block's type, Lock interface (a closed lock ticked,
an open lock unticked), then Customize interface last; a bar's own control
(address bar, clock, volume…) included. Split, merge, Edit block…, Remove
block and Parent block settings show only while the interface is customized,
where Customize interface is gone. A row that can never be chosen (a type the
block cannot take) is not listed, and locked, the settings are hidden while
Customize interface stays. Customizing a locked interface only pauses the
lock: Lock interface stays ticked and the editor's header says the interface
locks again when the window closes. The interface is locked by default, in a
new profile and once in an earlier one; these scenarios start unlocked unless
their name says `locked`. Bug version copying and bell
DND must only run when chosen. `contexts-icons-inventory` opens the Edit button
window at frame 450 (name, icon, shortcut, display with Inherited first),
clicks its icon at frame 500 and filters the icon picker beside the window to
stars at frame 520. Compare a narrow window and both bar styles.
`contexts-icons-inventory-left|contexts-icons-inventory-right` repeat that scenario
from a side bar with a text-only button.
`contexts-edit-inventory|contexts-edit-bug` show the layout choices in customization
mode, retaining the separate button appearance editor. Compare both bar styles,
locked layouts, and the native versus ordinary button.
`contexts-repeat-inventory|contexts-repeat-bug|contexts-repeat-edit-bug` right-click
again at the same position at frame 500: the context must be closed at frame 620,
without executing a button action or reopening in the same input frame.
`contexts-customize-inventory|contexts-customize-balance` click "Customize
interface" in that right click at frame 450: customization opens and the menu
closes; the block's split, merge, edit and removal rows are in the next right
click. A `locked-` prefix (`contexts-locked-inventory`,
`contexts-locked-customize-inventory`) starts with the interface locked: the
menu ends with a ticked Lock interface and Customize interface, and the editor
it opens says the interface locks again when the window closes.

`AURORA_DEMO_TOOLBAR=notice` shows the modular interface's one-time notice over the
saved bars, whatever the settings say; the demo never shows it otherwise. Its
answer is real and saved to the shared settings: "Try the Aurora interface"
replaces the saved bars and keeps them for "Previous interface" (Customize
interface, after the built-in interfaces), which puts them back. A capture only
draws it and changes nothing. `notice-previous` opens Customize interface at
frame 300 with "Previous interface" shown, even with no bars kept.

`AURORA_DEMO_TOOLBAR=defaults` shows the restored layout without an SLURL
toggle, with one information block, a separate media/music/volume block, and
the notification bell alone in the rightmost block. The chat block starts at
the left. `preset-light|preset-old-school|preset-photographer` use the three
built-in interfaces, the saved layouts of
`crates/aurora-viewer/assets/toolbar/` (`aurora.json`,
`aurora-old-school.json`, `aurora-photographer.json`, in the interface notecard
format). `preset-light` is the stable demo identifier for the first one,
labelled Aurora. Check that each matches its file: its bars, blocks,
separators, styles and drawers, with localized captions, and its Interfaces
block, which reaches the others. Old-school's localized text menus (Me,
Communicate, World, Build, Contents and Help) share one block, split by thin
dividers. Append `-edit` to inspect the Presets section, and `-advanced` to
filter the advanced catalogue, where the six typed import actions are. Real preset clicks must update the complete
look, preserve non-interface settings, honor layout locks and survive restart.
Clicking a selected toolbar control must not add an action strip or move the
search/catalogue. The redundant Add block spacing entry is absent; split
before/after still works.
`notecard-save|notecard-library|notecard-library-load|notecard-roundtrip|notecard-import-picker|notecard-import|notecard-invalid|notecard-export|notecard-readable|notecard-migration`
use the editor's saved-interface controls with a list kept in memory (the
scenarios write nothing to the demo profile's `interfaces.json`) and synthetic
inventory only. `notecard-save` opens the Save dialog. `notecard-library` saves
the bars as an interface of the PC's list: it appears below the built-in
presets, and nothing is sent to the inventory. "Import from notecard" and
"Export to notecard" end the editor's first row, right of Save and Delete:
named in full where the row keeps the selected interface's name whole, else
"Import" and "Export", else their two icons (narrow window, or Save and Delete
both shown). `notecard-library-load` switches layouts after saving so a real
click on that saved entry must restore the original arrangement, without a
download. The roundtrips save, change the toolbar, then load the saved interface (`notecard-roundtrip`), without a message.
`notecard-import-picker` opens the notecard picker of "Import from notecard",
under that title and with an "Import" button. `notecard-import` imports the
demo's interface notecard: its interface joins the list under the notecard's
name, a message says so and the bars do not change. `notecard-invalid` imports
the other notecard: it is refused and nothing is added. `notecard-export` saves
then exports: the `#Heartcore/Heartcore Interfaces` folders are created, one notecard
named after the interface is written and a message names the folder.
`notecard-readable` opens that notecard in the native notecard editor:
technical JSON must have indentation and line breaks, with no added prose or
comments. `notecard-migration` gives the demo account a folder of two interface
notecards and one other notecard, as an account had before the list was kept on
the PC: the two interfaces appear in the list under their names, nothing is
shown and the inventory is unchanged. The version-2 JSON requires `base:
aurora` or `base: legacy`; old cards are unsupported. Invalid data must retain
the current layout and list. Outside these scenarios the demo keeps its list in
the demo profile's `interfaces.json`: an interface saved by hand is still there
at the next launch. On the grid, with two accounts of the same PC, the human
checks: at each account's first login after the update, the interfaces of its
`#Aurora/Aurora Interfaces` notecards appear once in "Interface layouts" (log
line `saved interfaces: reading … notecard(s)`), with no duplicate for an
interface both accounts hold, nothing changed in the inventory, and nothing
read at the next login; each account sees, loads, saves over and deletes the
other's interfaces; each account finds its own bars and selected interface back
at login, an unsaved change included, whatever the other chose meanwhile; an
interface the other account saved over comes at the next login unless this
account has unsaved changes; one the other account deleted leaves the bars as a
custom interface; "Export to notecard" creates or replaces the notecard of the
interface's name in the folder and refuses a no-modify or twice-present one;
"Import from notecard" of that notecard on the other account adds nothing when
the interface is already there, adds "Name (2)" for a different interface of
that name, and refuses a no-copy notecard; under RLVa's @viewnote the import is
unavailable while saved interfaces still load; with two viewers open on the two
accounts, a save in one shows in the other's list within seconds. Documents are
versioned and limited to the native 65,536-byte text limit; loading never
executes their commands.
`notecard-preset-clean|notecard-preset-dirty|notecard-preset-personal|notecard-preset-selector|notecard-preset-delete`
exercise preset identity, unsaved changes, a saved interface and its Save
selector, on the same in-memory list. The editor shows the active name,
highlights its preset and exposes Save. Save accepts a new name or an existing
saved interface and updates it without a duplicate; it is immediate and sends
nothing to the inventory. On the grid, the human verifies creation,
replacement, restart and reverting edits. The deletion scenario removes the
selected saved interface from the list as its confirmation does, keeps the
layout and shows a custom unsaved interface; no notecard goes to Trash. Check
the confirmation and its cancellation, and later selections. Save is absent for
clean built-in/personal interfaces and reappears after editing; reverting hides
it again. Closing the editor ends customization without a Finish action. The
Interfaces block of a bar closes when its "Customize interface" opens the
editor and when the editor closes; an eye clicked in the editor opens it, the
interface coming or going in it, and it then stays open until its button is
clicked or the editor closes. Check the extra heading space and divider beside
Main/Advanced, including drag/insertion and during search. The
selected-interface header and Save/Delete actions precede presets; the Save
dialog uses interface wording with a centered destination hint and button row.
`contexts-microphone|contexts-edit-microphone` verify that display modes and
voice options remain, while Change icon and the appearance editor's icon grid
are absent. `chat-top|chat-bottom|chat-left|chat-right` moves the nearby-chat
field to that edge; append `-edit` for its edit controls or use
`chat-drawer-left|chat-drawer-top` for an open drawer. Check the draft,
Enter/Escape, multiline growth, emoji picker and width handle in both bar
styles. The first bottom chat block must stay inside the same bar and edit
region as later blocks, with the same glass and block controls. With
`AURORA_DEMO_RECENT_EMOJIS=1`, the chat block's island alone stands out of its
bar's row: over the dock's with `chat-bottom` (the row over the field), under
the top bar's with `chat-top` (the row under the field, the arrow turned the
other way). The bar, its other islands and the side bars keep their place and
their height.

`AURORA_DEMO_TOOLBAR=chrome|appearance|menu-layout|address|top-drag` exercises
the shared main-menu catalogue and all four edges without changing saved
toolbar settings. `chrome` opens the editor over mixed icon/text buttons, with
Import and Environment in the top bar and other menu commands on the sides.
`appearance` opens Import's per-button editor with the icon picker filtered to
stars. `menu-layout` opens the Aurora menu at frame 540, with Import and the
SLURL switch moved to its root. `address` clicks the SLURL button at frames 300
and 500: capture at 420 and 620 to see the selected current URL, then the
closed SLURL popup. Other modes use frame 620; top buttons must not overlap the
account or status islands. The configurable SLURL shortcut is Ctrl+L by
default: it reopens a hidden address bar and selects the current URL; the
toolbar button toggles its independent anchored popup without changing that
integrated bar. `top-drag` opens the native Aurora menu and drags Import past
the existing SLURL button. Capture at frame 620 to inspect the expanded **Drop
here** destination, insertion marker and address/status spacing. `categories`
opens the World category with one About Land tile, retaining any placed
menu-command variant. `resized` opens all categories and drags the window's
bottom-right corner at frames 500–502; compare frame 420 with 620 for size and
grid reflow. `menu-hover` hovers Aurora from frame 500: capture at 620 and
check that exactly one tooltip is shown. Category headings, the filter and
collapsed toolbar settings must use the shared theme, and narrow windows must
keep their tiles clear of the scrollbar.

`AURORA_DEMO_ITEM_BUTTONS` (inventory items as toolbar buttons, `ui/toolbar/items.rs`):
`1` ends the bottom bar with two buttons once the demo inventory is read: the
demo's first landmark under its own name and the Settings folder's "My purple sky"
named "Environment" by "Edit button…". A click on the first teleports there, a
click on the second applies the sky to the avatar alone; "Edit button…" names them
and gives them a shortcut (a function key alone works too, a text field having
the keyboard or not); the right click removes them. `drag` carries the first
landmark from the middle of the view (frame 700) to the end of the bottom bar
(720), where the bar shows its place, and lets go of it (760): its button stands
there. `place` carries the same landmark with its modify right taken away: it
makes a button too, which names the landmark's folders and name instead of its
asset ("Edit button…" shows where it is looked for), and teleports as the first.
`missing` ends the bottom bar with the button of a landmark this inventory does
not have ("The harbour shop" in Landmarks / Shops): dimmed, its tip says where it
was looked for, and a click does nothing. The bars of
the run are the demo's own, kept until it ends and never saved: drag other
landmarks and environments from the inventory window onto a bar, a block, a drawer
or another button's face (held there, it makes a drawer of the two); a notecard, a
folder, several entries or a right-button drag make no button, and locked bars
take none. The
button of an item held with full permissions names its asset, not its item: it
keeps working once its item is deleted, and on an account that never had it. Any
other names the item's place, and works on an account that has an item of that
name in folders of those names.

`AURORA_DEMO_TOOLBAR`: `1` opens the "Customize interface" window at frame 300;
`aurora-menu-bottom`, `aurora-menu-left` and `aurora-menu-right` put the Aurora
menu's button in that bar (see `AURORA_DEMO_MENU_SEARCH`); `split-controls`
shows the independent status, balance, clock, FPS and three audio controls in
the composed top row. `split-controls-side` and `split-controls-bottom` move
those controls to the sides and bottom; `split-controls-editor` shows their
individual Interface catalogue tiles. Repeat and combine a moved-volume mode
with `AURORA_DEMO_VOLUME=open`: the volume panel must remain inside the
viewport. Existing account/system aggregates expand on their saved edge once;
moving or removing a resulting control must survive restart without restoring
its siblings. `catalogue-main`, `catalogue-advanced` and `catalogue-search`
open the compact everyday selection, the advanced catalogue and a global search
for Debug settings. The default view must not show the full command count;
switching levels must not alter saved placements, and searching must find
advanced commands from Main. `conversations-left`, `conversations-right`,
`conversations-bottom` and `conversations-top` place the live conversation
block on that edge. Combine with `AURORA_DEMO_THUMBNAILS=top` and
`AURORA_DEMO_CONV=aurora:group` (few icons) or `many` (overflow). Side bars
must stay narrow with square pictures in a vertical column; top and bottom stay
horizontal. `conversations-right-overflow` clicks the final +N slot at frames
500–501; capture at 620 to check the menu stays in the viewport and targets the
original conversations. `separators` shows the fully composed top row and
independent gaps on all edges; `separators-size` uses different fixed lengths
on top, bottom and left. `separators-stretch` fills the top and both side bars
and uses two elastic gaps in the dock. Repeat at a compact window size: fixed
lengths must remain unchanged, elastic gaps must follow the available axis and
share surplus, controls must stay reachable, and side widths must not grow.
`separators-stretch-editor` opens one instance's settings at frame 300; change
its minimum and toggle Fill available space, then move it to another edge and
restart. Only that instance must change, and locked bars must reject edits.
Unconfigured separators retain the previous default size and compacting rules.
`interface-edit` opens the visual editor; `interface-edit-selected` selects the
clock and `interface-edit-empty` exposes four empty destinations. All native
controls must select without activating during editing, then recover their
normal actions on Done/close. Split a group, merge it, move a control between
edges, and confirm that simply opening/closing does not save a new layout.
`drawer-left`, `drawer-right` and `drawer-bottom` open an anchored drawer of
ordinary commands and volume; `drawer-edit` opens its inspector and drop
target. `proximity-top`, `proximity-left`, `proximity-right` and
`proximity-bottom` hold Radar near a group from frame 510. The button must
appear in the actual proposed bar layout, with prospective separator space
highlighted directly and no outcome tooltip. Hover must not save; its position
must match the released layout. `proximity-top-join` touches the group and
previews the inserted button there. `edge-groups-last`, `edge-groups-middle`
and `edge-groups-joined` reproduce a notification bell at the right edge,
between groups, and inside the audio group. The glass must keep equal end
padding, complete corners and its border, including at the scrolling viewport
boundary. `edge-groups-start` and `edge-groups-center` check the other
alignments. Repeat at a compact width; the content clip, scrolling, native
actions and separator gaps must remain intact. Capture these group-edge modes
at frame 280 for native controls and at 620 for the visual editor, which opens
at frame 300. `proximity-isolated-left` and `proximity-isolated-top` drag an
already separated Radar back near its own group; existing gaps and their sizes
must not grow or change. `proximity-free` shows the detached glass drag window.
`blocks-settings-top/bottom/left/right` right-click a block's button: Button
settings, then Block settings (type, split, merge, Edit block…, shortcut,
removal), and Parent block settings for a drawer's button; the block's
alignment, sizing and displays are in its Edit block window. The dotted grip,
icon-only and button-sized, faces inward centred on the block, shows only with
the pointer near the block or over it, and never overlaps the block buttons.
The menu changes the whole block, retains locks and ends with Customize
interface. `blocks-context-button` and `blocks-context-aurora` show the same
sections outside the editing session. Repeat real drags on grips, including
singleton blocks and adjacent blocks, and the right click's fold/remove and
split/merge. `blocks-alignment` places three independently anchored blocks on
every edge, including the native chat, address field, FPS and volume.
`blocks-alignment-edit` adds the edit guides and grips. Check left/center/right
and top/center/bottom, compact windows and after restart/moves/fold/unfold.
Conflicting anchors must retain order and minimum gaps without overlaps; Fill
and elastic gaps retain their existing sizing rules. Changing one block must
not rewrite its neighbours' settings or the bar default.
`blocks-scope-top/bottom/left/right` (optionally suffixed `-fill`) contrast a
labelled block with an icon-only neighbour. Only the chosen block changes mode
or Auto/Fixed/Fill sizing; fixed widths are equalized within a block, and Fill
shares surplus only among Fill blocks after elastic gaps. Repeat in compact
windows. `blocks-context-drawer` shows Unfold as a block outside editing;
`blocks-unfold` expands it between two neighbours, with separate boundaries and
its content default retained. `blocks-editor` shows the four translucent
editing bars and individual block handles; `blocks-dividers` shows internal
lines on all edges outside edit mode. `blocks-drag` drags the entire bottom
block onto the right edge. `blocks-remove` and `blocks-remove-item` show the
removal badge on a detached block or button. `slurl-top`, `slurl-bottom`,
`slurl-left` and `slurl-right` click the SLURL button at frame 400: the popup
opens inward beside the button, independently of the integrated navigation
field. Capture at frame 620 and at compact window sizes. In an unconfigured
offline demo, release whole blocks on every edge, outside destinations and
outside the viewer; verify ordering, removal feedback, cancellation and saved
overrides after restart. Reclick the SLURL button and check that integrated
navigation placement/visibility is unchanged. `proximity-top-offset` approaches
perpendicular to the row over the catalogue header: no toolbar preview should
appear through the floater. Capture at frame 620; repeat in a compact window.
These toolbar fixtures reset every frame. For actual drops and persistence, use
the standard offline demo without `AURORA_DEMO_TOOLBAR`. Test contact/overlap
vs nearby placement, drawer/menu targets, the editor and chat field/resize
handle, lock and reload. Existing separators must retain their identities and
sizes; the moved command must occur once. Repeat nearby drops of an already
isolated button above/beside its own group, then move it to an empty edge and
back several times. The separator count must stay stable, and a configured
boundary must keep its size and elasticity. `drawer-drop` and
`drawer-drop-open` drag Snapshot progressively onto the drawer toggle from
frame 500, with that drawer closed or open. At frame 620, the icon must have an
acceptance outline and the floating control must remain visible; there must be
no root-bar insertion or removal marker. Hover must not open a closed drawer or
modify contents. Actual pointer tests cover release on every edge, both edit
modes and both open states, catalogue/menu/native controls, moves from another
drawer, whole blocks, lock/self/nesting rejection, root-preview handoff and
outside-window cancellation. `drawer-group` moves onto an ordinary button and
shows its automatic-folder acceptance badge after a steady 350 ms central
hover. Capture at frames 575 and 620 to compare insertion while approaching
with armed grouping. `drawer-group-insert|drawer-group-insert-side` holds the
pointer on a button’s trailing insertion corridor: even after waiting, the
dragged control must appear between its two neighbours, without a folder badge.
Actual pointer tests cover quick central release, both edge corridors, leaving
an armed centre and returning before a fresh pause, with icons and labels on
all four edges. Existing drawer icons still accept immediately.
`drawer-settings` shows the unified right-click editor: name, toggle display
and icon precede the default display of its contents.
`drawer-settings-icons-right` clicks the icon button at frame 400; the picker
opens beside the window. `drawer-settings-icons-left` first drags the settings
window towards the right edge, so the picker must flip to its left. Capture at
frame 620. Expanded drawers have no header controls. `blocks-editor` exposes
inward grips on all edges. `drawer-native` places status, balance, clock,
media/music/volume and conversation icons together in a right drawer. Combine
with `AURORA_DEMO_VOLUME=open` and `AURORA_DEMO_THUMBNAILS=top` /
`AURORA_DEMO_CONV=many` to check native popups, vertical conversation clipping
and the absence of a duplicate top-right row. Repeat the drawer and
empty-editor cases at a compact size. In the editor, create/rename a drawer,
drag commands in/out and between drawers, fold/unfold groups, lock and restart:
order and settings must persist, without duplicate commands or nested custom
drawers. Native submenus keep their own handlers; opening the catalogue
suppresses activation even inside a drawer. `drawer-icons-left/right` show
compact horizontal icon rows on the side bars; their centers and outside frame
height align with the toggle's block. `drawer-icons-top/bottom` show narrow
icon columns. `drawer-mixed-left/right` add one explicit child label and must
restore a column, without changing the stored content default.
`drawer-icons-overflow` has enough icons to need horizontal scrolling on
compact screens. Remove options again to check recovery. The editor no longer
offers an Add drawer button; create one by dropping a button onto another
button, or fold a selected block. `drawer-mode-icons`, `drawer-mode-text` and
`drawer-mode-both` show four ordinary commands with each drawer default.
`drawer-settings` opens the unified editor; reach it from the toggle's
right-click menu or the selection inspector. Rename it in the text field,
change its content default, toggle display and icon, keep a child override,
move the drawer and reload: every choice must persist. Dropping one root button
onto another creates a drawer containing both, with the target's effective
display as the content default. Repeat with menu/catalogue sources and a last
child from another drawer; its emptied source must disappear. Reorder ordinary
bar buttons at their face edges rather than their centres. Four options must
remain fully visible without scrolling, including low anchors and compact
screens. `drawer-overflow` has 32 options: only this larger content should need
scrolling. Remove options again and verify that the panel shrinks and loses its
scrollbar. `drawer-empty-icons` checks the localized empty message in the
narrow icon drawer. `drawer-overflow-top` and `drawer-overflow-bottom` must
leave their toggle button reachable. Repeat with native blocks and edit mode.
`separators-editor` opens the filtered separator palette at frame 300.
`separators-bottom` moves navigation and the bell to the bottom;
`separators-side` moves account to the left and system/bell to the right. Both
moved-bell modes click it at frames 500–501: capture at 620 and check that the
list opens inside the viewport. Gaps split glass surfaces without rules;
editing reveals their drag handles. Drag multiple separators from Interface to
each edge, move/remove one, relock, restart and confirm independent identities
and saved positions. Native blocks must keep their normal actions, privacy
guards and popup behavior on every edge. Combine `separators` with
`AURORA_DEMO_CONV=many` and `AURORA_DEMO_THUMBNAILS=top` to exercise a crowded
top row. Horizontal overflow must keep the full control height; conversation
badges stay inside the bar's clip. `drag` holds Friends over the toolbar with
an insertion marker (the empty side toolbars show where a button can go), `add`
releases it, `reorder` moves Preferences beside Inventory, and `menu` opens a
button's context menu. Capture after frame 670. Use an unmodified demo toolbar
with Friends absent for the add/drag scenarios. Changes use the demo's separate
saved settings. The bars mockup's states, for this run only (nothing is saved):
`custom` (Environments, Radar and Teleport history in the left toolbar,
Performance out of the dock, the window open and, from frame 652, Build dragged
from it between the mini-map and Sit), `side` (the same toolbars without the
window; `sidemenu`: Radar's right click at frame 650, the vertical toolbar's
menu), `right` (them in the right toolbar), `labels` (the dock in icons and
labels, the left toolbar in labels). Capture at frame 780. `empty-left` /
`empty-right` move all bottom buttons to that side for this run only, without
opening the editor. With Aurora bars, the empty bottom dock must be invisible
while nearby chat remains available (#1631).

`menu-add` / `menu-remove` test the menu command context popup (#2341). Use
`AURORA_DEMO_MENU_SEARCH=Import` (or the translated Import label, such as
`Importer` with `--language fr`). The existing search scenario opens the main
menu and types the query; the new scenario right-clicks the Import result at
frames 650–651. `menu-add` starts without its button, `menu-remove` includes it
in the bottom bar. Capture frames 620 and 660: the filtered result, then the
row's right-click menu with Add (or Remove) to the toolbar above its appearance
entries, the main menu still open behind it. The fixture's layout changes are
temporary and do not alter saved toolbars.

Combine the face modes below with `AURORA_DEMO_ACTIONS=face-drops`, which
seeds the static action cubes without running the action-click scenario.
`AURORA_DEMO_TEXTURE_LIBRARY`: `face-hover` holds an inventory texture over a
synthetic cube without changing the build selection. `face-hover-transparent`
uses zero-alpha faces; `face-hover-material` carries a PBR material and
`face-hover-all` holds Shift. Capture at frame 700: only the target face (or all
faces with Shift) must have the ordinary selection overlay. Keep hovering to
check that its 700 ms flash repeats; capture several cycles (for example frames
660,680,702,722,744,764 at 60 FPS). `face-drop-transparent`
releases at frame 730; `face-cancel` cancels with Escape and `face-ui` moves over
the library. Capture at frame 750 to check the overlay is cleared. Suffixes can
be combined, for example `face-hover-material-transparent-all`. `face-hover-contents`
holds Ctrl: no face overlay, since the cargo goes into contents.

`AURORA_DEMO_TEXTURE_LIBRARY`: `preview-controls` opens a 620 × 720 texture
inspector and material editor side by side (use `AURORA_WINDOW_SIZE=1600,1000`,
capture after frame 740). The material has a dirty, isolated draft; test its
parameters, map pickers, Save, Save As and Cancel, and close it with unsaved
changes. `preview-controls-stretch` switches aspect preservation off for the
image. Resize either window and check that the material window stays at its
released size for several seconds, including with narrow wrapped controls. Its
shape selector offers the importer's sphere and cube, with independent
orbit/reset controls. The `preview-controls-cube` variant selects the cube for
offline captures. `preview-controls-drop` drags the texture inspector's image
onto the material's empty Metallic-roughness map at frames 760–765 (capture at
763 to see the outline over the swatch, after 770 for the replaced map and its
name). All four assigned maps must show their pixels in the large map
thumbnails, including textures already resident in the world. Check the image
fitting, native 100% scroll view, ratio presets/custom ratio, dimensions,
description, UUID, refresh and permission-gated PNG/TGA export. Local map
uploads open the texture import inspector to review and confirm their fee
before replacing the map. These modes are offline; inventory save/copy
acknowledgements are simulated. `preview-controls-local` marks the synthetic
base-colour map as a local file: check its file name, eye badge and the
local-texture explanation. Save / Save As remain enabled with the ordinary
material permissions. `preview-controls-local-narrow` uses a 280 x 520 editor:
Cancel wraps to the next button row and the full local-texture note stays
underneath. Repeat with `AURORA_TEXT_SIZE=2` to check the enlarged text.
`preview-controls-local-picker` also opens its picker on Local with the file
selected. With `AURORA_DEMO_ACTIONS=sit` to seed the editable cube and
`AURORA_WINDOW_SIZE=2560,1440` to keep it visible beside the editor,
`preview-controls-local-apply` saves through the ordinary inventory save/ack
path at frame 740, closes the image inspector, and applies the saved material
to the demo object at frame 760. Capture after frame 800: the object and
material preview share the local wood texture. The log's "demo saved local
material" line gives the saved asset, map IDs and applied material ID. Outside
these fixtures, add a PNG through Local, choose it in each of the four maps,
confirm and reopen, or Cancel to restore the previous map. Editing the PNG
updates the preview. Save and reopen the material, then apply it to an object:
its local maps must remain visible. Restart with the source files still
available and change one file: the saved material still uses that local
texture. Remove the file: stale picker state must not restore it. Uploading the
texture through the folder button remains a separate action with its ordinary
fee review. `vertical` and `horizontal` open the corresponding presentation at
frame 600; `types` and `types-horizontal` also open the checked type menu at
frame 650 for screenshots; `inventory` also reveals the actual library folder
in inventory, `search` filters stone PBR materials (including a nested polished
folder), and `empty` keeps the sample resources outside the empty library.
`drop` performs a real card drag onto the modifiable demo surface at (480,
430), for a 1280 × 800 window. Library scenarios make demo objects modifiable
so manual surface drops can also be exercised. `objects` and
`objects-horizontal` show the Objects filter, with a thumbnail, single-object
and coalesced-object fallback icons, and a no-copy group with an image. The
synthetic inventory uses `#Aurora/Aurora Library` with eight conventional
folders and mixed actual types in nested folders. The five new types include
empty document/player fixtures; real asset playback and teleport need human
grid validation. `objects-inventory` also reveals actual object rows in
inventory: the group must use the same multi-cube icon as its library card. The
folder picker lists the unified root and all real descendants; organizing
reveals Aurora Library. Click the type selector twice to open then close it.
Check several types and combine them with search/folder filters. The type
selector only uses multiple checks. `objects-drop` drags the first object into
the world at frame 650 through the inventory rez path, using a projected ground
point and an elevated camera unless `AURORA_DEMO_CAM` is set (capture at frame
800). The offline simulator stands in with a cube; actual object/coalesced
geometry and server rez permissions need grid validation. `objects-nocopy-drop`
drops the no-copy group instead: its card disappears after the drop, and the
stand-in cube appears in the world. Library scenarios keep the unrelated AO
window closed from startup. `baseline` keeps the library closed in the same
scene for a profiling comparison. `preview` double-clicks an actual inventory
texture and leaves its preview open; `preview-drag` then drags the preview
image onto that surface, and `inventory-drag` drags the actual inventory row
directly. Both use frame 720 for dragging. `apply` / `apply-pbr` click a
texture / PBR card at frame 650; combine with `AURORA_DEMO_BUILD=face,480,430`
and `AURORA_DEMO_BUILD_TAB=texture:bp` to select that face first. Classic is
before PBR in the build window. The click must update only selected editable
faces, preserving other faces, transforms and selection; starting a drag must
not apply to the selection. `material-preview` double-clicks a material card
and shows its 3D preview with an explicit Drag handle.
`material-preview-rotate` left-drags the scene at frame 700 without starting
inventory cargo; `material-preview-drag` also drags the handle onto the surface
at frame 760. Check that rotation changes only the preview camera, that the
handle does not rotate the scene, and that dropping it applies the material.
Its permission/retention checks match other sources. `multi-preview` opens two
textures and two materials in separate resizable windows at frames 620–680,
then reopens the first texture at frame 720: four windows remain, with no
replacement or duplicate. `multi-preview-closed` also closes the library at
frame 760; all four previews must remain visible. Check individual
close/minimize/restore, independent material cameras, texture drags and
material handles, including from inventory outside the library. Reopening the
same item restores/raises its existing preview without resetting its view.
`preview-sizes` manually shrinks the first texture at frame 640, opens another
texture at 670, resizes the first material at 710 and opens another material at
740. At 780, the four windows are arranged for comparison: each pair must have
the same size, with distinct stored texture/material sizes. Resizing an older
window must affect only subsequent opens of that type. Minimizing, restoring,
moving windows or automatically fitting a smaller viewport must not replace
the preferred sizes; both preferences survive restart.
`cascade`, `cascade-material`, `cascade-notecard` and `cascade-script` open six
real inventory windows of the selected type at frames 620–720 without forcing
their geometry. New instances advance by 32 logical pixels right/down from the
last created visible, non-minimized instance of that type; moving or selecting
an older window does not change that order. Script editors from inventory and
objects share one group. Check fitting at screen edges, minimizing/closing the
last instance, reopening an existing item, and independent editable notecard
drafts. Texture and material sizes retain their separate preferences.
`inventory-move`, `inventory-move-hover` and `inventory-move-rejected` open
the real library subtree in a separate inventory window. Actual pointer events
select the first two wood textures (Ctrl-click), start dragging one selected
row at frame 660, hover the stone folder at 670 and release at 740. Check the
two-item badge, Move cursor, target outline, one-second spring opening, and
that both actual inventory items change folders after the acknowledgement.
`inventory-move-hover` holds until 840 (capture at 800); `inventory-move-rejected`
makes the destination a Library folder (a locked one still receives moves)
and must keep both items in their original folder,
showing rejection instead of moving them into the enclosing library root.
Also test Shift selection, moving between inventory windows, folder/child
selections, same-parent no-ops, Escape, no-copy items, and protection changes
while hovering. Single-item world/preview drags continue to work.
`inventory-move-scroll` adds 81 folders, drags the same selection below the
viewport at frame 670, returns to the previously hidden last folder at 950 and
drops at 1050 (capture at 1120). Check automatic downward scrolling and both
textures arriving together. Also drag above the viewport to scroll upward and
return to its middle to stop. This must work in filtered and partial inventories.
`inventory-move-fold` hovers the stone folder until it opens, leaves at 760,
then returns at 780 until it closes (capture at 750 for open, 900 for closed).
An uninterrupted hover toggles only once; leaving/re-entering permits another
toggle. Source folders can close without losing the dragged selection.
No-copy resources cannot be applied to multiple selected objects. Restricted
resources wait for object contents; click again after the loading message.
Capture after frame 780 to allow previews to
load. All inventory/assets are synthetic; no grid or credentials are used.
Check the header's presentation switch, Ctrl+Space and bottom toolbar button,
folder/type/search filters, double-click preview and the inventory management
button. Move or copy actual textures, materials and folders/subfolders into
`#Aurora/Textures Library` through inventory to check automatic refresh. Item
and folder links must not appear, fetch their targets or contribute resources.
Removing or moving actual content out of the folder removes it from the library.
On a modifiable demo object, drag to one face or Shift-drag to all faces;
Ctrl-drag inserts into contents. Alt-drag a texture onto a PBR face restores
legacy texturing. Grid validation by the human must cover real asset fetches,
ModifyMaterialParams/ObjectImage acknowledgement and no-copy/no-transfer rights.

The values of these switches are English words. The French words they had
before (`amis`, `groupes`, `repere`, `historique`…) are still accepted.

| Variable | Effect |
|---|---|
| `AURORA_DEMO_WINDOWS=<mode>` | Collapse, move and restore of the inventory title bar |
| `AURORA_DEMO_MINIMIZED=<mode>` | Minimized Conversations: short bar, unread outline, expanded by its toolbar button |
| `AURORA_DEMO_SNAP=<mode>` | Window snapping: Alt attachment, free move, detachment, grouped move, resize |
| `AURORA_DEMO_RESIZE=<mode>[,<window>]` | Resize marks of a window: corner or edge hovered, corner or edge dragged or swept in and out |
| `AURORA_DEMO_EXIT=<mode>` | Exit modal and offline choices |
| `AURORA_DEMO_UI_LAYERS=<n>` | The demo's layout restored with `n` stale tooltip and popup layers more, like a layout used for months; the layout is not saved in that launch, a backup restored in Preferences included |
| `AURORA_DEMO_UI=<tab>` | Opens People (tab), the inventory and the chat |
| `AURORA_DEMO_RADAR=1`, `tp`, `walk`, `friends`, `groups` or `profile` | People window: radar, radar after a teleport, a resident who comes and goes, Friends tab, Groups tab, a group's profile |
| `AURORA_DEMO_RADAR_MARKS=1` | Radar marks: crowd residents pre-marked, People › Near you and the mini-map open |
| `AURORA_DEMO_PEOPLE=<mode>[:width]` | People scenarios, including nearby/friends lists and contact-set visual editors |
| `AURORA_DEMO_PEOPLE_FILTER=<text>` | Initial name filter for a People demo scenario |
| `AURORA_DEMO_ANTI_SPAM=1\|off\|global\|text\|burst` | Synthetic offer, script prompt and sound floods with Protections controls; `burst` many sources at once, one grouped notice |
| `AURORA_DEMO_RLVA=enabled` | Scripted restrictions, listed in Preferences > RLVa |
| `AURORA_DEMO_RLVA=selftest` | Runs the RLVa self-test, both phases, against the demo's simulated region |
| `AURORA_DEMO_OPTIONS=<page>[/<tab>][:<what>]` | Opens preferences on a page, search, modified settings, open cogs, the system font list, reset, or a graphics preset dialog/list |
| `AURORA_DEMO_CACHE_MOVE=<folder>` | At frame 600, that folder chosen as the cache's: the "cache will be moved" notice and the pending folder in Preferences; that scripted choice is never saved |
| `AURORA_DEMO_SHADER_NOTICE=compiling` or `loading` | The demo shows the shader notice all the time: beside the Graphics title of Preferences, else as a spinner in the navigation bar |
| `AURORA_DEMO_VOICE_PREFS=<modes>` | Voice preference overrides for offline comparisons |
| `AURORA_DEMO_COLORBLIND=protan\|deutan\|tritan\|mono[:strength]` | Colour blindness of this run (Preferences › Accessibility), never saved |
| `AURORA_DEMO_CONTRAST=1\|0` | High contrast palette on or off for this run (Preferences › Accessibility), never saved |
| `AURORA_DEMO_GLASS=0\|1` | Glass off or on for this run (Preferences › Accessibility › Disable glass), never saved |
| `AURORA_DEMO_SCROLL_BARS=<choices>` | Scroll bar choices for this run (Preferences › Accessibility › Scrolling), never saved |
| `AURORA_DEMO_COLORS=accent:<hex>,surface:<hex>,text:<hex>,teal:<hex>` | Interface colours of this run (Preferences › Appearance › Skin), never saved |
| `AURORA_DEMO_OPACITY=active:<0-1>,inactive:…,conversations:…,bars:…,menus:…,console:…,tags:…,minimap:…` | See-through surfaces of this run (Preferences › Appearance › Skin), never saved |
| `AURORA_TITLE_BUTTONS=<key>:0\|1,<kind>/<key>:0\|1,…` | Title bar buttons shown or hidden for this demo run (Preferences › Layout › Window title bars), never saved |
| `AURORA_DEMO_PERF=1` | Opens the Performance window |
| `AURORA_DEMO_AUTOTUNE=1\|slow\|once` | The target frame rate (Autotune) running: on the real frames, or on a simulated heavy scene (with `AURORA_DEMO_CROWD=20`), with or without "Continuous" |
| `AURORA_DEMO_QUICKPREFS=1` | Opens the Quick preferences window (toolbar `quickprefs`) |
| `AURORA_DEMO_PHOTOTOOLS=env\|light\|dof\|general[:photo]` | Opens the Phototools window (toolbar `phototools`) on a tab, with `:photo` the photo window too |
| `AURORA_DEMO_DEBUG_SETTINGS=1`, `warning` or `<search>` | Opens the Debug Settings window (toolbar `settings_debug`) |
| `AURORA_DEMO_BUY_CURRENCY=<mode>` | Demo balance and "Buy L$" window |
| `AURORA_DEMO_BUY_LAND=<mode>[:confirm]` | Plaza parcel for sale and "Buy land" window |
| `AURORA_DEMO_BUY_PASS=sell\|none\|own` | The ground menu's "Buy access" on the plaza parcel |
| `AURORA_DEMO_PAY=<mode>` | Demo balance and the Pay window of a resident or a group |
| `AURORA_DEMO_PAYMENT=card\|sent\|sent-open\|sent-friend\|friend\|anyone\|off\|sale\|balance\|earning` | L$ received: a direct payment as a card in the conversation with the other resident, the toasts and the balance's rows |
| `AURORA_DEMO_LOGIN=<mode>` | Offline login screen and account carousel |
| `AURORA_DEMO_LOGIN_SUBMIT=<frame>[,<frame>…]` | Press Log in of the open login form at those frames |
| `AURORA_DEMO_LOGIN_LAST=<n>` | Which demo account was logged in last, so the cards select it |
| `AURORA_DEMO_LOGIN_FAVORITES=1\|open\|pick` | Stored favorite landmarks in the demo accounts' start menus |
| `AURORA_DEMO_LOGIN_WAIT=logout\|sudden\|refused` | A previous session of the demo account still on the grid: the login's countdown |
| `AURORA_LOGIN_SNOW=1\|0` | December snow over the login sky, forced on or off whatever the date |
| `AURORA_DEMO_REMEMBER_REFUSED=1` | The credential store refuses the password at login |
| `AURORA_DEMO_SIGNUP=1\|<page>` | The sign-up window of "Create an account" open over the login screen |
| `AURORA_DEMO_CRASH=<mode>` | Offline crash and recovery window, a frozen viewer ended from outside, a viewer ended as hung just after it answered again, out of memory, stack overflow or a critical thread's death |
| `AURORA_DEMO_CRASH_DIR=<folder>` | Isolates the crash reports of offline tests |
| `AURORA_CRASH_CAPTURE=<file.png>` | Screenshot of the recovery window in demo |
| `AURORA_CRASH_CAPTURE_EXIT=1` | Closes the window after its screenshot in demo |
| `AURORA_SPLASH=0\|1` | No startup splash, or one even with `AURORA_CAPTURE` |
| `AURORA_DEMO_SPLASH=<step>` | The startup splash stays on that step (`shaders:23/61`, `update-cache`) in demo |
| `AURORA_DEMO_SPLASH_HOLD=<seconds>` | The startup splash stays open at least that long in demo |
| `AURORA_SPLASH_CAPTURE=<file.png>` | Screenshot of the startup splash as it closes |
| `AURORA_DEMO_GPU_DRIVER=old\|old-linux\|aged` | Out of date graphics driver warning on the login screen |
| `AURORA_DEMO_GPU_STALL=<frame>[:<seconds>]` | The render thread holds a frame as a graphics card that stopped answering would |
| `AURORA_DEMO_GPU_LOST=<frame>` | The GPU device is taken as lost at that frame, as after a driver reset |
| `AURORA_DEMO_GPU_LOST_UPLOAD=<frame>` | The GPU device is lost right before that frame's interface upload, after the frame's own checks |
| `AURORA_DEMO_GPU_RESTART_FAIL=1\|all\|device\|device-all` | After a GPU loss, the first start of the new renderer fails as on a card lost again while it starts; `device`: the card refuses the device instead; `all`, `device-all`: every start |
| `AURORA_DEMO_GPU_DROP_FAIL=1` | After a GPU loss, dropping the lost renderer meets wgpu's queue panic on its last wait |
| `AURORA_DEMO_GPU_HANG=<frame>` | A real GPU hang at that frame: the driver resets the GPU (affects other GPU programs) |
| `AURORA_DEMO_JOB_HOLD=<frame>[:<seconds>]` | A thread counted with the background jobs holds the staging memory past the quit's 5 s wait for them |
| `AURORA_GPU_RECOVERY=1` / `=0` | Recover from a GPU device loss on a new window and device, or close, whatever Preferences › Graphics says (on by default) |
| `AURORA_DEMO_OVERLAY_HOOK=<file>` | An overlay hook DLL counts as loaded in the viewer (Discord, Steam…) |
| `AURORA_DEMO_SAFE_GRAPHICS=offer\|active\|asked\|older\|unread\|not-kept` | The safe graphics card on the login screen |
| `AURORA_DEMO_PHOTO_QUALITY_CRASH=1` | The "Photo quality is off" card on the login screen |
| `AURORA_DEMO_CAMERA_LIMITS=1` | The "Camera limits are back on" card on the login screen |
| `AURORA_DEMO_SOFTWARE_GPU=<case>` | As if a software renderer drew: its login card, Preferences › Graphics note and stall box (`failed`, `cannot-present`, `gone`, `none`, `chosen`) |
| `AURORA_DEMO_REPORT_ABUSE=<mode>` | Report Abuse window, its checks and its sending, nothing sent |
| `AURORA_DEMO_MAP=1`, `mini`, `mini,names`, `mini,marks`, `mini,marks,voice`, `mini,prims`, `mini,prims,surround`, `mini,zoom:<px>` or words among `search:<text>`, `drawer:<tab>`, `landmarks`, `friend`, `legacy`, `globe[-terminator]`, `globe-zoom:<zoom>`, `keep-place`, `scale:<px>`, `switch`, `show-on-map`, `show-link`, `minimized`, `coordinates`, `beacon[-click|-offscreen]` | Maps, search, drawer, landmarks, followed friend, side panel layout, layout switched with the map open, Show on map, a minimized map expanded by Show on map, coordinate entry and clickable 3D beacon |
| `AURORA_DEMO_NOTIF=1`, `AURORA_DEMO_STATUSMENU=1` or `invisible`, `AURORA_DEMO_MICMENU=1` | Notification list, status menu, microphone panel |
| `AURORA_DEMO_PARCEL_NAME=<text>` | Any parcel name in the place island (odd names, line breaks) |
| `AURORA_DEMO_BARS=<words>` | Top and bottom bars: islands and dock, place island, favourites, menus, balance, clock, hidden interface, immersive mode, chat bar autohide / Conversations window only; `profiles` / `fpspresets`: saved graphics fixtures / FPS hover card |
| `AURORA_DEMO_TOASTS=1\|bell\|click\|minimized\|emote` | Friend online/offline and IM toasts, unread pill, Conversations button flash, click on an IM card, emotes |
| `AURORA_DEMO_CONV_BUTTON=1\|mute\|still\|menu` | The Conversations button flashing for nearby chat and an IM, nearby chat left out, Reduce motion, its right-click menu |
| `AURORA_DEMO_CONV_OPTIONS=aurora\|compact\|bubbles[:on][:group\|nova]` | The conversation options of Preferences › Chat: tabs ordered by type, tab names, group moderators, "(You)", system messages in brackets, faded history, opening on offline messages |
| `AURORA_DEMO_ATTENTION=1\|front\|capture` | Taskbar flashes and system notifications for messages, mentions and offers arriving in the background |
| `AURORA_DEMO_BUSY_PAUSE=<frame>` | From that frame, the window counts as behind on a busy card: the Render pauses, with its notice and window title, until a click |
| `AURORA_DEMO_GAMING_MODE=<frame>[,<end>]` | From that frame, gaming mode is on as from its toolbar button: the Render pauses, the loop slows, with its notice and window title, until the window comes back in front or the `<end>` frame |
| `AURORA_DEMO_IM_ANNOUNCE=1\|prefs` | Residents start typing IMs to us, then send them: the conversation announced before the message, and the unread count in the window title |
| `AURORA_DEMO_MENTION=list\|names` | The chat bar's `@` list of residents to mention, or the prediction of a nearby resident's name |
| `AURORA_DEMO_KEYWORDS=1\|sets\|prefs` | Keyword alerts on for the run: nearby chat, IM, group chat and object lines holding a keyword, coloured and with their sound, or the preferences' settings, the lines sent again and again |
| `AURORA_DEMO_NOTIFS=1\|dnd\|list\|history\|object\|object-own\|object-group\|object-history\|group-notice\|group-notice-saved\|group-notice-chat\|purchase\|purchase-open\|fees\|fees-answered\|fees-short` | Notification center: cards, burst, paused bell, history, Legacy toasts, object inventory offers, group notices, a delivered purchase and a group fee and a question to take L$ |
| `AURORA_DEMO_NOTIF_WIDTH=<px>` | Aurora's notification center widened to that width for the run, nothing saved |
| `AURORA_DEMO_DELIVERY=1\|several\|open\|history` | A Marketplace delivery arriving in Received items: its card under the bell, several at once, "Show in inventory", its history entry |
| `AURORA_DEMO_PRESENCE=<place>` | Friends' online / offline toasts at one of their six places, waiting under the bell's cards and list |
| `AURORA_DEMO_FRIEND_PROMPT=1\|later` | Friendship offers in the middle of the screen (#465), one waiting behind the other |
| `AURORA_DEMO_REGION_MESSAGE=1` | Messages to the whole region in the middle of the screen (#1404), one waiting behind the other |
| `AURORA_DEMO_SIM_VERSION=1\|on` | The region's simulator version changes during the run: no notice by default, one with `on` |
| `AURORA_DEMO_OBJECT_IM=off\|region\|parcel\|strict[,returns]` | Objects' messages from near and far, with the filter of Preferences › Privacy set for this run; an object returned, its message hidden with `,returns` |
| `AURORA_DEMO_OMNIFILTER=1` | The Omnifilter on with demo rules (never saved): chat, an IM and script dialogs hidden, replaced or answered; the Rules Editor open |
| `AURORA_DEMO_ABOUT=info\|credits\|licences\|libraries[:end]` | Help › About Heartcore Viewer opens on its Info, Credits, Licences or Libraries tab |
| `AURORA_DEMO_SYSINFO=1` | "Send system information" chosen in the friend's conversation: its confirmation |
| `AURORA_DEMO_VOICE_CONTROLS=1` | The toolbar's Voice controls window opens (frame 600) on the nearby channel with three demo residents; with `AURORA_DEMO_CALL=conference` on the call's channel |
| `AURORA_DEMO_RESTART=<seconds>[:manager][:fast][:still][:min][:lm]…` | The demo region announces its restart: the alert card, its steps, pill, bell card, Firestorm's box |
| `AURORA_DEMO_LINK=stall:<frame>[:<seconds>],lost:<frame>` | The region goes silent (the unsteady-connection pill and its count), or the link is lost (login screen offering to go back to the same place) |
| `AURORA_DEMO_COLORPICK=1` | Opens the compact colour picker of the first swatch shown |
| `AURORA_DEMO_CONV=1`, `AURORA_DEMO_TALK=1` | Group conversation, open microphone |
| `AURORA_DEMO_CHAT_LINES=1\|volumes\|emoji[:lines]\|stagger:stagger` | Nearby chat above the chat bar, optionally limited to 0–50 wrapped text lines; `emoji` shows colour emoji in a sender's name and line; `stagger` says the lines one at a time |
| `AURORA_DEMO_MUTED_CHAT=aurora\|compact\|bubbles\|lines[:hidden\|collapsed\|greyed]` | A blocked resident talking in nearby chat: the history hides, folds or greys the lines |
| `AURORA_DEMO_OBJECT_CHAT=aurora\|compact\|bubbles\|lines[:on][:im][:imlines][:inspect][:unnamed\|spoof]` | Residents talking among objects in the nearby chat, in a style; `on` makes what no person sent compact and quiet; `im` the friend's conversation, `imlines` its system lines compact; `unnamed` an object without a name imitating a resident, `spoof` the same marked "(no name)" |
| `AURORA_DEMO_CHAT_RANGE=aurora\|compact\|bubbles\|lines` | Residents and objects talking from near and from beyond the say range, the far lines dimmed |
| `AURORA_DEMO_COMPACT_WRAP=1\|compact\|aurora\|bubbles` | Long nearby chat lines from long names with tags, to see how the Compact style wraps them |
| `AURORA_DEMO_EMOTES=aurora\|compact[:on]` | A resident's line, emote and line in the nearby chat of a workspace style; `on` groups the emotes with their sender's messages (Aurora style only) |
| `AURORA_CHAT_USERNAMES=0\|1` | Preferences › Chat › "Show usernames in chat" for this launch, nothing saved |
| `AURORA_DEMO_TYPING=1` | We type in the nearby chat from our arrival on: typing animation, dots on our plate |
| `AURORA_DEMO_CONV=bubbles[:busy\|group\|local\|legacy]` | Conversations as a messenger: bubbles, head with picture and status; or the legacy lines |
| `AURORA_DEMO_CONV=aurora[:flag…]` | Conversations in Aurora's workspace (column, head, grouped messages, members, calls), roomy or compact |
| `AURORA_DEMO_LURE=<case>` | Teleport offers and requests received |
| `AURORA_DEMO_MATURITY=agree\|disagree\|fail` | Maturity rating changed, the server's answer |
| `AURORA_DEMO_TELEPORT_ACCESS=entry\|region\|lure[:accept]` | A teleport refused for its content rating, and its prompt |
| `AURORA_DEMO_HOME=<outcome>[:set]` | World › Set Home to Here and the region's answer |
| `AURORA_DEMO_USERINFO=hidden\|liaison\|fail\|savefail` | Preferences › Privacy › Visibility, the account settings the grid keeps |
| `AURORA_DEMO_SLURLS=1\|offer` | Place links with their region rating badges, one region looked up |
| `AURORA_DEMO_APPLINKS=1\|actions\|preview\|<command>[:restore]` | URI examples, visible action markers, their previews or a minimize/reopen scenario |
| `AURORA_DEMO_EXPERIENCE=1\|auto\|profile\|blocked\|walk\|arrive\|edit\|scenes\|leave` | Experiences asking: a door to click, a pad to walk into, a parcel greeter on arrival; `scenes`: an experience's environment pushes, then its clear; `leave`: a parcel that refuses it ends its environment; also fills Me › Experiences; `edit` opens the club experience's Edit tab |
| `AURORA_DEMO_CONTACTS=<tab>` | Contacts tab of Conversations (`lost`: the dead end a restart used to leave; `online-menu`: the menu of several selected friends) |
| `AURORA_DEMO_RIGHTS_DELAY_MS=<ms>\|lost` | How late the demo server answers a friend rights change (800 by default) |
| `AURORA_DEMO_CONTACTS_FILTER=<query>` | Prefills the groups filter of Contacts (with `AURORA_DEMO_CONTACTS=groups`) |
| `AURORA_DEMO_SET_NOTICES=config\|config-responses\|config-bottom\|chat` | A contact set's own online notices and automatic responses |
| `AURORA_DEMO_CHATLOG=<mode>` | Conversation history, offline IMs, the Chat Service's direct history (`service`) and saved private/group conversation restoration |
| `AURORA_DEMO_LEGACY_LISTS=1\|run\|again\|none\|unreadable` | The import of a Legacy Viewer's lists in Preferences |
| `AURORA_DEMO_GLYPHS=1\|2\|rtl\|rtl2` | Names, titles and chat in extended characters (system fonts); `rtl`, `rtl2`: right-to-left text |
| `AURORA_DEMO_EMOJI_PICKER=1\|<text>` | Conversations open on the emoji picker, a text in the input field |
| `AURORA_DEMO_EMOJI_CODES=<text>` | Conversations input holding a text with the keyboard: emoji code suggestions |
| `AURORA_DEMO_RECENT_EMOJIS=1\|<emojis>` | Recent emojis over the chat fields (under the Conversations field with the Legacy chat style): a full row, or the emojis given |
| `AURORA_DEMO_EMOJI_TOGGLE=right-click\|arrow\|off` | What shows and hides the recent emojis' row for the run: a right-click on the emoji button, the arrow, or neither |
| `AURORA_DEMO_FAVORITE_EMOJIS=<emojis>` | Favourite emojis: first in that row, the picker opening on their tab |
| `AURORA_DEMO_CHAT_INPUT=1\|long\|ime\|os-ime` | Paragraph drafts, Japanese IME composition in chat inputs, or an empty field for a real input method |
| `AURORA_DEMO_SPELLING=1\|menu\|replace` | Misspelled words underlined in the chat bar and Conversations; their suggestions; auto-replace while typing |
| `AURORA_DEMO_CONV_EMOJI=1` | Messages of emoji alone in the friend's conversation, drawn large (with `AURORA_DEMO_CONV`) |
| `AURORA_DEMO_CONV_PREVIEWS=1\|states\|videos\|clips\|services\|links\|net` | Picture, GIF and YouTube cards; `clips` shows video files and an animated WebP; `links[:gif\|image\|video]` isolates URL actions; `services[:gyazo,…]` shows service pages and social posts; `net` uses real sites |
| `AURORA_DEMO_PREVIEW_PLAY=card\|window` | The first video card plays by itself, in its card or in the player window |
| `AURORA_DEMO_VIDEO_VOLUME=<0-100>` | The level a playing video starts at, as if kept from an earlier one |
| `AURORA_DEMO_PREVIEW_ZOOM=1\|gif\|zoom\|pan\|window\|copy\|links` | Enlarge a picture, open its independent window, click Copy image or hover its URL actions |
| `AURORA_DEMO_CONV_SELECT=all\|part` | Conversations open with its lines selected (Ctrl+A, or across three lines) |
| `AURORA_DEMO_CONV_MENU=local\|im\|group\|conference` | Right-click menu of a conversation of the list open (with `AURORA_DEMO_CONV`) |
| `AURORA_DEMO_FRIEND_LOCATION=allowed\|denied\|offline\|altitude\|join-map\|join-contact\|join-fly\|join-fly-blocked\|join-fly-late\|join-fly-custom` | Remote friend's received map rights in contact, conversation and profile actions |
| `AURORA_DEMO_CONV_POPOUT=1\|option\|nearby\|nearby-out\|dock\|dock-hold` | Detached conversations and title-bar docking (with `AURORA_DEMO_CONV`) |
| `AURORA_DEMO_CONV_REORDER=1\|hold\|out\|nearby` | Drag the first conversation after the next of its category, or hold it over its new place, or drag it (or the nearby chat) out of the window (with `AURORA_DEMO_CONV`) |
| `AURORA_DEMO_CONV_GIVE=away\|over\|many\|drop\|give` | Inventory carried to the IM shown: drop feedback, give confirmation, or give and its notice (all conversation styles) |
| `AURORA_DEMO_FLASH=1` | Tess writes every 8 s: her conversation's entry flashes while another is shown |
| `AURORA_DEMO_THUMBNAILS=bar\|top\|off` | The conversations' thumbnails beside the chat bar, at the top right or hidden, for the run (#1134) |
| `AURORA_DEMO_THUMBNAILS_SCROLL=on\|off` | The thumbnails scroll with arrows and leave a screen-centred dock in place, or keep their "+N" slot and move it, for the run (#3552) |
| `AURORA_DEMO_UNREAD_MARK=tick\|pulse\|glow` | How the Conversations column marks an unread conversation, for the run |
| `AURORA_DEMO_SNOOZE=<seconds>[,auto][,ask]` | Tess writes in the group chat every 6 s; its snooze lasts `<seconds>`; `auto` snoozes it at the 14th second, `ask` asks the duration first |
| `AURORA_DEMO_CONFERENCE=1\|<seconds>` | A conference invitation every 20 s (or `<seconds>`), from a stranger then a friend in turn |
| `AURORA_DEMO_CONV_SCROLL=up\|new` | The friend's conversation, long, shown from its top: no button with `up`; `new` with three messages come in and the button back to the latest messages (with `AURORA_DEMO_CONV`) |
| `AURORA_DEMO_CONV_LINE_MENU=1\|object` | Open a visible message's context menu in Aurora or Compact (with `AURORA_DEMO_CONV`), or an object line's in any style (with `AURORA_DEMO_OBJECT_CHAT`) |
| `AURORA_DEMO_CONV_MODERATE=menu\|eject\|ban\|banned\|error\|ban-all\|unban-all\|ban-all-run\|profile` | A group chat's moderator options on a member: the menu, the eject and ban questions, a ban sent, a refused text mute, a ban in all our groups and its report, the profile's menu (with `AURORA_DEMO_CONV=aurora:group`) |
| `AURORA_DEMO_PROFILE=<avatar>[:tab\|edit\|compact\|narrow\|stack\|form\|publish]` | An avatar's profile window |
| `AURORA_DEMO_INSPECT=wolf\|self\|crowd\|objects\|glass\|market[:item,grow-…\|…]` | Inspect on what someone wears, or on objects; options separated by commas |
| `AURORA_DEMO_CONTENTS_DROP=world\|hud\|panel[:ctrl][:drop]` | A selection of four inventory entries carried over an object, over a worn HUD or onto the Contents tab, with or without Ctrl |
| `AURORA_DEMO_SHARE=multi[:n=<count>]` | Dozens of Orion-like friends (default 80) for inventory Share multi-select (#3074) |
| `AURORA_DEMO_GIVE=profile\|avatar\|texture\|profile-picture[:over\|:drop]` | Inventory carried to a resident's profile window, to their avatar in the world, or onto our own profile picture: hint, outline, give confirmation, instant picture (#991, #6029) |
| `AURORA_DEMO_FEED=<url>` | Profile "Feed" tab on this page |
| `AURORA_DEMO_APPEARANCE=<mode>` | Appearance window and outfits |
| `AURORA_DEMO_WEARABLE_FAVORITES=1\|evening\|recent\|custom\|create\|import\|import-done` | Favorite Wearables window on the Appearance demo's favorites |
| `AURORA_DEMO_OUTFITS=<count>[,closed][,scroll][,locate][,newest][,oldest][,favorites][,images]` | A large wardrobe in the Appearance demo: generated outfits, the window closed, scrolled or located on the current outfit, sorted by date, favorites or images |
| `AURORA_DEMO_APPEARANCE_SIZE=<width>,<height>` | Size of the Appearance window in the Appearance demo |
| `AURORA_DEMO_OUTFIT_RESTORE=warm\|cold` | The outfit's attachments restored at login against a region that puts part of it back by itself |
| `AURORA_DEMO_AVATAR_CACHE=1` | Avatars drawn from the cache until the region sends them: Violet Wolf's look and worn objects; ours with `AURORA_DEMO_OUTFIT_RESTORE` |
| `AURORA_DEMO_WORN_COMPLETE=1\|<n>` | An avatar missing three listed objects, which come once everything is asked for |
| `AURORA_DEMO_WORN_TRACE=1` | With `AURORA_WORN_TRACE=1`: an avatar missing four listed objects, each lost in another way |
| `AURORA_DEMO_SHAPE=<mode>` | Worn shape editor and permission scenarios |
| `AURORA_DEMO_SHAPE_XML=<file>` | With `AURORA_DEMO_SHAPE`: imports an appearance XML into the shape draft |
| `AURORA_DEMO_SHAPE_XML_EXPORT=<file>` | With `AURORA_DEMO_SHAPE`: exports the shape draft to an appearance XML |
| `AURORA_DEMO_WEARABLE=<type>[:mode]` | Skin, hair, eyes and system clothing editors |
| `AURORA_DEMO_PHYSICS_EDIT=1\|new\|drag` | Physics layer editor: a worn layer, "New physics", sliders moving |
| `AURORA_DEMO_AVATAR_HEALTH=undeform\|refresh` | Me › Avatar health's Undeform avatar or Refresh attachments at frame 600 |
| `AURORA_DEMO_RELOAD_AVATAR=other\|self` | "Reload avatar" of the right-click menu, on the other avatar or ours |
| `AURORA_DEMO_INVENTORY=<mode>` | Synthetic inventory, animation playback previews, link type icons, system folder icons, a new account's missing system folders, lost inventory recovery, menus, layout notecards, filters, drag feedback, windows, keyboard, IME type-ahead and search selection; `aurora…` modes show Aurora's window at each width |
| `AURORA_DEMO_INVENTORY_FAULT=<mode>` | The `big:…,fetch` demo's intended AIS failures: `transient[=<n>]`, `too-big`, `limit=<n>` |
| `AURORA_DEMO_GESTURES=manager\|editor\|numpad\|chat-keys\|play\|replay\|once\|channel\|channel-replace\|completion\|completion-send\|list\|communicate\|communicate-open\|delete\|voicelevel` | Gesture manager, editor, numeric and focused-chat shortcuts, playback, back-to-back replays, commands to worn scripts and replacements on a channel, completion, the chat bar's list of gestures, menu access and the voice level gestures |
| `AURORA_DEMO_IMPORTS=<mode>` | Import window and synthetic assets; `launcher` / `settings` open empty tabs; `icon-bar` opens the import floating block; `type-*` opens the import window on that type |
| `AURORA_DEMO_IMPORT_SCROLL=<px>` | Scrolls the import window's settings column down by that many points, for captures of its lower cards |
| `AURORA_DEMO_IMPORT_QUEUE=<px>` | Sets the import window's queue column to that width, for captures of a narrow queue or of its rail (64 or less) |
| `AURORA_DEMO_IMPORT_PREVIEW=<px>` | Sets the import window's preview column to that width (240 at least), for captures of a narrow preview; `0` hides it, as the Settings page's Compact layout does; `expanded` opens it expanded once, as its expand button does |
| `AURORA_DEMO_IMPORT_BODY=own\|standard\|skeleton` | What wears a rigged mesh in the import preview's Weights view for that launch (our avatar, the standard body, the skeleton alone), the setting left alone |
| `AURORA_DEMO_IMPORT_POSE=t\|a\|standing\|walking\|running\|sitting\|flying` | What that body does for that launch (the still T-pose or A-pose, or a move; a move needs an AO animation, `AURORA_DEMO_AO=interface`, else the T-pose stands in), the setting left alone |
| `AURORA_DEMO_IMPORT_CHECKS=<state>` | Puts the import window's "Checked for you" card in a state for captures: `answered` or `analyzing` |
| `AURORA_DEMO_IMPORT_FILE=<path>` | Local asset to open in the demo flow |
| `AURORA_DEMO_IMPORT_REGISTRY=<file>` | Isolated persistent library for the import tests |
| `AURORA_DEMO_LOCAL_APPEARANCES=1\|menu\|reveal\|confirm\|remove\|cancel\|deleted` | Applied-local-appearance warning, highlight toggle, confirmed removal and object deletion |
| `AURORA_DEMO_REZ=<mode>` | Rez by drag and drop from the inventory |
| `AURORA_DEMO_LAND=<tab>[:role][:as-officer\|as-visitor][:compact][:changed\|review]` | "About Land" on a page or a tab, as owner, group owner, officer, member or visitor, previewing, at a narrower size or with changes waiting |
| `AURORA_DEMO_LAND_PRIMS=<used>[,<step>]` | Objects of the demo parcel, which increase with each answer |
| `AURORA_DEMO_REGION=overview\|manage\|people[:role][:preview][:compact][:section][:pending][:ask-…]` | "Region / Estate" as estate owner, manager or resident |
| `AURORA_DEMO_GROUP_PROFILE=<scenario>[:members\|:invite\|:notices\|:compose\|:sent\|:admin\|:identity\|:bans\|:land\|:experiences][:no-links][:wide][:second]` | Group profile window, as a member, officer, owner or guest; `:second` adds another group's window (Northern Wolves) |
| `AURORA_DEMO_GROUPS=many\|150` | More than 50 group memberships for the Conversations group picker; `150` fills the list to the grid's most, for copying a notice to many groups |
| `AURORA_DEMO_ACTIVE_GROUP=none` | Starts the demo session with no active group (active group nil) |
| `AURORA_DEMO_GROUP_CREATE=form\|cost\|refused\|limit\|created` | "Create a group" window and its simulated server |
| `AURORA_DEMO_GROUP_TITLES=1` | Group titles window; one role of Aurora Builders has a blank title, listed as "<Blank title>" |
| `AURORA_DEMO_SOCIAL_MENU=<step>` | A resident's "Invite to group", "Add to contact set", "Block particles" and calling card |
| `AURORA_DEMO_LAND_MODERATION=menu\|none\|freeze\|eject\|eject-ban\|estate-menu\|estate-kick\|estate-home\|estate-ban` | "Freeze" and "Eject" of a resident on our land, and the estate's "Kick", "Teleport home" and "Ban" |
| `AURORA_DEMO_GOD=1` | Admin status (Advanced › Request Admin Status) granted |
| `AURORA_DEMO_PLACE=<place>` | "Places" on a place profile |
| `AURORA_DEMO_PLACES=<tab>[:wide,open,narrow,utc,local,links,import-menu]` or `history-big` / `history:n=<count>[,unmapped]` | "Places" on a tab with demo fixtures; `history-big` seeds thousands of history rows (#2955), `unmapped` puts them in regions the map does not know (#5746) |
| `AURORA_DEMO_LANDMARK=<mode>` | "Create landmark" window, or the lit landmark star |
| `AURORA_DEMO_PLACE_WINDOW=1` | Place profiles in separate windows |
| `AURORA_DEMO_TP_CONFIRM=<origin>` | Teleport confirmation on screen |
| `AURORA_DEMO_SEARCH=<tab>[:text]` | "Search" on a tab (or Aurora's "all" chip), search done |
| `AURORA_DEMO_SEARCH_WEB=<page>` | Page loaded by the Web tab of "Search" in demo; `teleport` opens the offline link test |
| `AURORA_DEMO_EVENT_TIMES=1\|grid-behind` | Events start from the next hour. `grid-behind` puts the demo grid clock one hour behind the computer |
| `AURORA_DEMO_MARKETPLACE=<page>` | Marketplace window open at start on this page |
| `AURORA_DEMO_WEB_BROWSER=<page>` | Toolbar web browser window open at start on this page |
| `AURORA_DEMO_AVATAR_WELCOME=<page>\|sl` | Avatar Welcome Pack window open at start on this page (`sl`: the Second Life page) |
| `AURORA_DEMO_DESTINATIONS=compact\|wide\|empty\|<page>\|sl` | Destinations window open at start: Aurora's window on a made-up guide, the Legacy web window, or a web page (`sl`: the Second Life guide) |
| `AURORA_DEMO_MARKETPLACE_LISTINGS=<mode>` | Marketplace listings window open on a simulated SLM server |
| `AURORA_DEMO_BAN=1\|group\|list\|pass[:<metres>]` | Ban lines: the wall of a parcel that refuses the avatar, for each reason, from the ground or in flight, and that parcel on the mini-map |
| `AURORA_DEMO_RESTRICTED=1` | Parcel that forbids everything |
| `AURORA_DEMO_FREEZE=1` or `<seconds>` | The avatar frozen by an estate manager, then released |
| `AURORA_DEMO_SIM_CONSOLE=1` or `open` | The region console of estate managers (Advanced › Region console) |
| `AURORA_DEMO_GRID_STATUS=open\|new\|none\|error` | Help › Grid status: the grid's incidents, and its toolbar button's flash |
| `AURORA_DEMO_CONVERSATION_LOG=open\|name\|filter\|off\|empty\|live` | The conversation log window with demo conversations |
| `AURORA_DEMO_POSE_STAND=open\|cycle` | The toolbar's pose stand: its window and the poses it plays |

## Media and sound

| Variable | Effect |
|---|---|
| `AURORA_DEMO_MEDIA=<url>`, `1`, `mini` or `links` | Media on a prim; `mini` uses Mini controls (buttons, no address), `links` is the `secondlife://` link reproduction page |
| `AURORA_DEMO_PARCEL_MEDIA=<url>` or `1` | Parcel media |
| `AURORA_DEMO_MEDIA_CLICK="x,y[,x2,y2][,edit\|paste]"` | Clicks on the media |
| `AURORA_DEMO_MEDIA_CLICK_FRAME=<n>` | Starting frame of these clicks |
| `AURORA_DEMO_MEDIA_PACK=consent`, `declined`, `downloading`, `installing` or `failed` | The download's consent card, or a fixed state of the media plugins download |
| `AURORA_MEDIA_PACK_FEED=http://127.0.0.1:<port>/` | Media plugins pack taken from a local test server |
| `AURORA_DEMO_MUSIC=<url>`, `1` or `fade` | Music of the demo parcel |
| `AURORA_DEMO_MEDIA_FILTER=ask`, `first`, `data`, `script`, `music`, `list`, `worn` or `hud` | Media filter question or list; media on our own worn items |
| `AURORA_DEMO_SOUND=1`, `ui`, `hud` or `parcel-open\|parcel-local\|parcel-source` | World/HUD chime or parcel sound isolation; interface and media sounds audible (`ui`: with no chime) |
| `AURORA_DEMO_AUDIO_SYSTEM=stuck`, `no-mic` or `no-output`, then `:<seconds>` | The PC's audio system answering nothing, without a microphone or without an output, for 20 s from the start or that long |
| `AURORA_DEMO_SOUND_OCCLUSION=1` | Three looping sounds: in the open, behind a wall, shut in a box; each one's occlusion in the log |
| `AURORA_SOUND_OCCLUSION=0` or `1` | "Muffle sounds behind walls" forced off or on for this launch, without saving it |
| `AURORA_DEMO_SOUND_DOPPLER=1` | A sound passing in front of the listener at 20 m/s, back and forth, for the Doppler effect |
| `AURORA_DEMO_MINIMIZED_MUTE=1\|off` | Force mute when minimized on or off for an offline run |
| `AURORA_SCREEN_STATE=0` | Wayland: the screens' power state not read for the mute when minimized, the focus alone telling a hidden window from screens asleep |
| `AURORA_DEMO_SOUND_EXPLORER=1\|all\|blacklist\|blacklist-ignored\|avatar-menu\|avatar-menu-mixed` | Sound Explorer, separate blacklist categories, ignored objects or avatar sound-category switches |
| `AURORA_DEMO_ANIMATION_EXPLORER=1\|blacklist` | Animation explorer with a stand-in preview, or a blacklisted animation |
| `AURORA_DEMO_WIND=<x>,<y>[,fly]` | Uniform region wind for the wind sound; `fly`: arrive flying |
| `AURORA_DEMO_VOLUME=open` or `muted` | Volume panel of the top bar pinned open |
| `AURORA_DEMO_NEARBY_MEDIA=open`, `select`, `outside`, `zoom` or `stop-all` | Three media screens and the nearby media panel pinned open |
| `AURORA_PERCEPTUAL_VOLUME=0` or `1` | The volume sliders' perceptual curve forced off or on for this launch |
| `AURORA_DEMO_VOICE=speaking`, `loud`, `listening`, `off`, `cycle` or `sweep` | Voice states and colours of the avatar name tags; `sweep`: a plate from a whisper to a shout |
| `AURORA_DEMO_CALL=p2p`, `hangup`, `group`, `conference`, `conference-legacy`, `conference-invite`, `conference-focus`, `incoming` or `incoming-group` | A voice call started or received, with a simulated voice server |
| `AURORA_DEMO_TAGS=voice`, `status`, `cycle`, `wall`, `foliage`, `height` or `render` | Name plates in all their states, at the three distances; occlusion (behind a wall, behind leaves), stable height and manual rendering limits |
| `AURORA_DEMO_STAFF=1` | A few demo residents count as Aurora team members or Linden Lab employees: their plate's light and their tag |
| `AURORA_DEMO_VOICE_MENU=1`, `louder` or `muted` | The world menu of a resident in our voice channel, with their voice volume row first |
| `AURORA_DEMO_VOICE_MODERATION=1` or `self` | Nearby voice moderation: the estate manager's entries, or a moderator muting us |
| `AURORA_VOICE_LEVEL_LOG=1` | Our own plate's voice level in the log, once a second (demo or grid) |
| `AURORA_DEMO_FRIEND_PLATES=1` | "Full plates for friends only" for this run, without saving it |
| `AURORA_DEMO_TAG_DISTANCE=1` | The distance in the name tags and the names colored by it, for this run |
| `AURORA_DEMO_NAME_TAGS=<mode>` | Offline self/friend/other tag visibility and temporary-mode scenarios |
| `AURORA_DEMO_PLATE_HOVER=x,y[,click]` | Pointer held at x, y for the name plates, and a click there at frame 700 |
| `AURORA_DEMO_PLATE_CLICK=profile`, `im`, `tp` or `menu` | "Click on a plate" for this run, without saving it |

## Forced settings and diagnostics

| Variable | Effect |
|---|---|
| `AURORA_OCCLUSION=0` or `1` | Overrides the "Occlusion" setting (Graphics › Quality) |
| `AURORA_LOD_FADE=0` or `1` | Overrides the "Smooth detail changes" setting (Graphics › Quality): 0 swaps the levels of detail at once, as the other viewers do |
| `AURORA_NO_OCCLUSION=1` | Turns off GPU occlusion |
| `AURORA_MSAA_PREPASS=0` or `alt` | MSAA without the prepass of its depth, or both alternately |
| `AURORA_MASK_DEPTH=write` or `test` | Without MSAA, the masked faces of the scene pass test the prepass depth with `GreaterEqual` and write it again (as before), or only test it, instead of passing only its surface (A/B) |
| `AURORA_REFLECT_LATE_MASK=1` | The water and mirror reflections light their faces before the clip plane and the alpha mask, as before (A/B) |
| `AURORA_REFL_GATE=0` or `alt` | The planar water reflection drawn in every frame, as before, even when no water shows; `alt`: one second in three |
| `AURORA_NOVSYNC=1` | Turns off vertical sync |
| `AURORA_PRESENT_MODE=<mode>` | Forces the present mode of the swapchain |
| `AURORA_DIRECT_PRESENT=0` or `1` | Forces the "Direct display" setting (Graphics › Smoothness) for the launch, on any card |
| `AURORA_WINDOW_HOLD=0` | No frames while a mouse button is held on the window frame or the system menu is open, as before (Windows) |
| `AURORA_CPU_CULL=1` | Draw lists built on the CPU |
| `AURORA_OBJECT_FADE=1` or `0` | Objects fade at the draw distance and when they arrive, or do not, over Preferences' switch |
| `AURORA_LIST_INDEX=0` or `check` | Draw lists that walk all the objects as before, or check of their index |
| `AURORA_TEXTURE_TODO=0` or `check` | Texture streaming that walks every texture as before, or check of its to-do list |
| `AURORA_CPU_ATTACH=1` | Worn objects and rigged meshes placed by the sync, without the GPU anchors |
| `AURORA_FLEXI_CULL=0` or `alt` | Every flexible prim's mesh swept again each frame, as before, even when no view shows it; `alt`: one second in three |
| `AURORA_FLEXI_WATER=0` | Flexible prims under the water take the air's wind as the Legacy Viewer does, instead of swaying with the water (enhanced water's waves) |
| `AURORA_WRITE_STAGING=0` or `alt` | The journal's buffer and texture writes made one by one through the queue, as before, instead of staging buffers of the viewer's own; `alt`: one second in three |
| `AURORA_MOVING_ANCHORS=0` or `alt` | Objects that move by themselves (spin, velocity) and what is linked to them placed by the sync every frame, as before, instead of by the GPU from one anchor per object; `alt`: one second in three |
| `AURORA_WORN_RANK=own` | Meshes worn by other avatars downloaded in the rank of their own size, not their avatar's, as before |
| `AURORA_FETCH_SLOTS=<n>` | Asset requests under way at once fixed for this launch (1 to 256), whatever Preferences › Network and cache › Download connections says, and to another grid's hosts too (without it, 18 to one and 34 in all, or the number of Custom for both); development builds only |
| `AURORA_DEMO_NET_ADAPTER=<description>` | This network adapter, its link up, instead of the computer's, for the download connections (e.g. `Marvell AQtion 10Gbit Network Adapter`: always limited, "Follow the connection" greyed, a custom number of 24 at most) |
| `AURORA_AREA_SEARCH_360=0` | Area Search leaves the regions' interest list to the camera's view, as before, to compare the objects listed and the load |
| `AURORA_WORN_COMPLETE=0` | The avatars left without what they wear are not completed, to compare |
| `AURORA_WORN_TRACE=1` | Where what the avatars wear is lost: the log says what came of each listed object that is missing |
| `AURORA_SYNC_SLICE=1` or `alt` | Scene sync by slice of all the objects, as before |
| `AURORA_PENDING_PARK=0` | Every object waiting for its geometry asked about by the sync's round, as before |
| `AURORA_SYNC_CHECK=1` or `full` | What the scene sync visits each frame. In an offline demo, `full` checks all eligible detail requests every frame. |
| `AURORA_SYNC_SLOW=<ms>` | The steps of each frame whose scene sync is slower than `ms` |
| `AURORA_MATERIAL_REBUILD=all` or `alt` | Every object using materials rebuilt at each material change, as before |
| `AURORA_IMPOSTOR_POSES=every` or `alt` | Impostors posed at every frame, as before |
| `AURORA_IMPOSTOR_AB=<seconds>`, `on` or `off` | Diagnosis: the impostors' pictures alternate between keeping the faint texels of blended faces (layered hair) and leaving them out, in one launch |
| `AURORA_ANCHOR_CENTRES=every` | The centre of every worn object recomputed at every frame, as before |
| `AURORA_LABEL_OCCLUSION=0` | Name tags and floating texts drawn over the scene, as before, instead of behind what is in front of them |
| `AURORA_LABEL_STEADY=0` | Under temporal anti-aliasing, the labels' depth test of each frame alone, as before (plates shimmer behind leaves) |
| `AURORA_MAP_PRIMS=shapes` or `alt` | The objects of the mini-maps handed to the interface as triangles at every frame, as before, instead of kept on the GPU |
| `AURORA_UI_STEADY=0` or `alt` | The interface's lookups as before: the friends list walked whole for each avatar, each mini-map gathering the avatars for itself |
| `AURORA_UI_LAYERS=all` | Every layer egui made for a tooltip or popup kept and walked, as before, instead of forgotten once not shown |
| `AURORA_J2K=openjpeg` | Textures decoded by OpenJPEG instead of pnj2k |
| `AURORA_J2K_THREADS=<n>` | Threads a large texture's decode is shared between at most (16; `1` for one thread a texture) |
| `AURORA_TEXTURE_BC7=0` | Textures never compressed to BC7 |
| `AURORA_TEXTURE_BC7_CACHE=0` | BC7 without its disk cache |
| `AURORA_TEXTURE_BC7_ORDER=arrival` or `initial` | Compare cached texture read order |
| `AURORA_TEXTURE_FETCH_RANK=cycle` | Reprioritize downloads only on completed usage passes |
| `AURORA_RENDER_THREAD=0` | Frames drawn on the main thread |
| `AURORA_FRAME_PACING=0\|always` | No frame pacing (the input waits in the frame queue when the GPU sets the pace), or the wait on every frame (0.8.4) |
| `AURORA_FRAME_PRIORITY=normal` or `alt` | The frame's threads at normal priority, or both priorities alternately |
| `AURORA_FRAME_CORES=off`, `on` or `alt` | No performance cores kept for the main and render threads on a hybrid processor, kept on any processor of at least six cores, or kept two seconds in three (with `AURORA_PROFILE=1`) |
| `AURORA_ALLOCATOR=system` | The system's memory allocator instead of mimalloc, as before |
| `AURORA_EYE_RELATIVE=0` | Vertices of the objects and the terrain computed in region coordinates |
| `AURORA_SHADOW_LEGACY=1` | Shadows drawn by the old path |
| `AURORA_TANGENTS=vertex\|pixel\|derivative\|alt` | Tangent frame of the normal maps: the vertices' (default), per pixel, the former one, or vertex and pixel alternated each second |
| `AURORA_ALPHA_COVERAGE=0` | Mips of alpha-masked textures plainly averaged, as before (foliage thins out with the distance) |
| `AURORA_MIP_FILTER=weighted` | Colour of the mips averaged by the alpha, as before (distant foliage brighter than in the Legacy Viewer) |
| `AURORA_SHADOW_FILTER=mapped` | Shadow lookup of before (normal maps' relief along the shadow edges), to compare |
| `AURORA_SHADOW_BIAS=texels\|plane\|alt` | Sun shadow lookup of before (lit, saw-toothed band under ledges), or one second in two |
| `AURORA_BLEND_SHADOWS=0` | Alpha-blended faces that are not rigged cast no shadow, as before |
| `AURORA_DEBUG_SHADOWS=1` | Shadow view: the cascade each pixel reads, and its shadow |
| `AURORA_PROFILE=1` | Profiling in the log (see [Profiling](#profiling)) |
| `AURORA_PROFILE_FRAMES=1` | Detailed profile of each frame |
| `AURORA_OBJECT_MOTION_TRACE=<request-file>` | A changed request-file timestamp records 20 seconds of volume reports, damping decisions and rendered transform gaps under `object motion trace`; excludes names, UUIDs, absolute positions and packet contents. Watches at most 64 recent slots. The human performs any grid login and actions. |
| `AURORA_GPU_VALIDATION=1` or `gpu` | Vulkan validation layer with its synchronization checks; `gpu`: its GPU-assisted checks too |
| `AURORA_GPU_DEVICE_FAULT=0` | Opens the graphics card without the driver's fault report (`VK_EXT_device_fault`) |
| `AURORA_GPU_MARKERS=1` | Writes a marker after each render pass, to name the pass a GPU device loss stopped in (`VK_AMD_buffer_marker`) |
| `AURORA_VULKAN_LAYERS=keep` | Loads the third-party Vulkan layers the viewer keeps out (Overwolf's, and the other overlays' unless allowed in Preferences) |
| `AURORA_VULKAN_DRIVERS=keep` | Loads Dozen (Vulkan on Direct3D 12) when installed, which the viewer keeps out |
| `AURORA_GPU=<number>`, `<name>` or `auto` | The GPU to draw with for this launch, over Preferences › Graphics |
| `AURORA_GPU_START_FAIL=1`, `unlisted`, `lacks`, `dozen`, `dozen-beside` or `lost` | Start as if no graphics card could draw the window, as if Vulkan listed no card while Windows shows one, as if the card lacked a feature Aurora needs, or as if the driver lost the device during the start: the message the user gets then |
| `AURORA_PIPELINE_CACHE=0` | No pipeline cache of Aurora's own: every pipeline compiled by the driver, or taken from its own cache, as before |
| `AURORA_HOVER_CHECK=1` | Diagnostics of the hover cursor |
| `AURORA_HOVER_TRACE=1` | Log line at each change of the hover cursor's target or of its source |
| `AURORA_CLICK_PICK=wait` or `check` | Depth under a click read by waiting for the GPU, or checked |
| `AURORA_HOVER_LEGACY=1` or `ab` | Search for the object under the cursor as before the classes and the triangle hierarchies |
| `AURORA_STILL_CHECK=1` | What changes when the image should be still |
| `AURORA_DEBUG_GLOW=1` | Glow diagnostics |
| `AURORA_GLOW_SKIP=<mask>` | Removes a family of faces from the glow |
| `AURORA_MEDIA_DEBUG=1` | Media diagnostics |
| `AURORA_FONT_FALLBACK=0` | Without the system fallback fonts |
| `AURORA_UI_FONT=<font>`, `AURORA_UI_SCALE=<scale>` | Interface font and scale for this launch, without changing the Preferences |
| `AURORA_BAR_SCALE=<scale>` | The bars' scale for this launch, beside the windows' (`AURORA_UI_SCALE`) |
| `AURORA_TEXT_SIZE=<size>` | Text size for this launch, without changing the Preferences |
| `AURORA_CHAT_TEXT_SIZE=<size>` | Chat text size for this launch, without changing the Preferences |
| `AURORA_TEXTURE_BUDGET_MB=<n>` | Forces the texture memory budget |
| `AURORA_VRAM_BUDGET_MB=<n>` | The driver's video memory budget taken as n MB, a smaller card on a large one |
| `AURORA_MAPPABLE_MB=<n>` | The video memory the CPU can map taken as n MB, a card with no Resizable BAR on one that has it |
| `AURORA_TEXTURE_SIZING=screen` | Textures sized by their object's diameter on screen times the repeats, as before the Legacy Viewer's sizing |
| `AURORA_TEXTURE_SLOTS=<n>` | Size of the texture table, to test a full one |
| `AURORA_BANDWIDTH_KBPS=<n>` | Bandwidth setting for this launch, without changing the Preferences |
| `AURORA_THROTTLE_MAX_KBPS=<n>` | Most bandwidth asked from the simulator for this launch (6,000 by default, up to 50,000); development builds only |
| `AURORA_LIGHT_TILES=0`, `alt` or `check` | Local lights without sorting by screen tile, or check of the sort |
| `AURORA_PROBE_WALK=list`, `0`, `alt` or `check` | Reflection probes without sorting by screen tile, or check of the sort |
| `AURORA_PROBE_FACE=exact` or `alt` | Surfaces find their reflection probes from their own position, as before (grain on a wall lying on the face of a box probe), or one second in two |
| `AURORA_PROBE_SPLIT=off` or `alt` | A reflection probe draws a face's radiance and irradiance in the same frame, as before, or one second in two |
| `AURORA_PROBE_REFRESH=<n>` | Reflection probe refresh rate for this launch, in captures a second (1 to 240), instead of the probe_refresh setting |
| `AURORA_PROBE_LEVEL=<0-3>` | Reflection probe level for this launch (0 sky only, 1 manual, 2 manual + terrain, 3 full scene), instead of the setting |
| `AURORA_PROBE_MIN_INTERVAL=<seconds>` | Minimum interval between two captures of the same completed reflection probe for this launch (0 to 60, 2 by default; the default sky probe keeps its own 2 s) |
| `AURORA_BLEND_EARLY_DISCARD=0` or `alt` | Invisible fragments of transparent faces lit before being discarded |
| `AURORA_LEGACY_GLARE=0` | Transparent legacy materials without their glare (wet and shine layers invisible), as before #3259 |
| `AURORA_BLEND_FACE_RANK=0` | Blended faces of one object lying on one another without their face order in the exact and stochastic orders, as before |
| `AURORA_LEGACY_NAN=off` or `check` | Legacy highlights unguarded against a NaN as in 0.9.8, or magenta where the guard caught one |
| `AURORA_PBR_OCCLUSION=0` or `alt` | PBR materials without their own occlusion, as before |
| `AURORA_AO=legacy`, `gtao` or `alt` (`:<0-3>`) | Ambient occlusion method (and GTAO quality) for this launch |
| `AURORA_GTAO_SPECULAR=0` or `alt` | GTAO without its specular occlusion (reflections in creases), as before |
| `AURORA_GTAO_TEMPORAL=0` or `alt` | GTAO without its accumulation over the frames (fixed noise, finer grain), as before |
| `AURORA_GTAO_NORMALS=depth` or `alt` | GTAO with the normal rebuilt from the depth (facets on low-poly meshes), as before |
| `AURORA_DEBUG_MOTION=1` | The screen's motion vectors shown instead of the image |
| `AURORA_TAA_MOTION=0` or `alt` | TAA reprojected through the camera alone, without the motion vectors, as before |
| `AURORA_TAA_BLEND_MOTION=0` | TAA without the depth and motion of the blended faces and of the impostor cards, as before |
| `AURORA_FSR_QUALITY=<0-4>` | FSR's mode for this launch, with `AURORA_AA=7`: native AA, quality, balanced, performance, ultra performance |
| `AURORA_METALFX=<1/0>` | macOS: Apple MetalFX draws in FSR's place for this launch (with `AURORA_AA=7`), or not, whatever the setting |
| `AURORA_METALFX_JITTER=x`, `y` or `xy` | MetalFX debugging: the jitter's sign flipped on the axes named |
| `AURORA_LOW_POWER_MODE=1` or `0` | Low Power Mode counts as on, or off, for this launch, whatever the system says: the frame rate limit of power saving |
| `AURORA_THERMAL_STATE=nominal`, `fair`, `serious` or `critical` | The computer's thermal state for this launch, whatever the system says: the frame rate limit of power saving |
| `AURORA_HEAT_LIMIT=0` or `1` | The "Limit when the computer runs hot" switch (Graphics › Smoothness, off by default) counts as off or on for this launch; the setting is not changed |
| `AURORA_METALFX_REACTIVE=<1/0>` | macOS: MetalFX reads FSR's reactive mask for this launch, or not, whatever the experimental setting |
| `AURORA_FSR_SHARPNESS=<0-1>` or `off` | FSR's RCAS sharpening for this launch, or none |
| `AURORA_FSR_REACTIVE=0` | FSR without the reactive mask it generates from the blended faces |
| `AURORA_FSR_BLEND_MOTION=0` | FSR without the depth and motion of the blended faces |
| `AURORA_FSR_CARDS_MOTION=0` | FSR and MetalFX without the depth and the cleared motion of the impostor cards, as before |
| `AURORA_FSR_COMPOSITION=0` | FSR without its transparency and composition mask (running texture animations) |
| `AURORA_FSR_MIP_BIAS=0` | FSR's smaller modes without the textures' mip bias |
| `AURORA_FSR_FG=0\|1` | FSR Frame Generation (Preferences › Graphics › Image, FSR's group) off or on for this launch |
| `AURORA_METALFX_FG=<1/0>` | macOS: MetalFX frame interpolation (Preferences › Graphics › Frame generation) on or off for this launch, whatever the setting |
| `AURORA_METALFX_FG_BLEND_MOTION=0` | macOS: MetalFX frame interpolation without the depth and motion of the blended faces under SMAA, FXAA, MSAA or no anti-aliasing, as before |
| `AURORA_FG_PROTO=mid\|live\|present` | Frame generation's test modes: interpolated frames written to files, or (`present`) shown between the real ones, whatever the settings |
| `AURORA_FG_PROTO_DIR=<folder>`, `AURORA_FG_PROTO_FRAMES=<first>-<last>` | Where the test modes write their frames, and which |
| `AURORA_FG_PROTO_FLOW=0` | Frame generation without its optical flow |
| `AURORA_FG_FLOW_FULL=1` | Frame generation's optical flow also searching its finest level, as AMD's |
| `AURORA_FG_SWAPCHAIN_LATENCY=<n>` | Swapchain frame latency while frame generation presents on its second queue (4 by default, 2 otherwise) |
| `AURORA_FG_PRESENT_QUEUE=0` | Frame generation's presents on wgpu's queue instead of a second one |
| `AURORA_FG_END_APART=1` | Frame generation's second queue (Vulkan) is always ended on a thread of its own, as when the GPU hangs |
| `AURORA_FG_PROTO_DEBUG=1\|2\|3` | The generated frames replaced by the optical flow, game motion or disocclusion |
| `AURORA_FG_LABELS=0` | Frame generation's frames with the name tags and floating texts of the next real frame over them, as before, instead of moved with the scene |
| `AURORA_SSIL=1`, `0` or `alt` | GTAO's screen-space indirect light forced on or off for this launch |
| `AURORA_SSIL_INTENSITY=<0-8>` | Strength of GTAO's indirect light for this launch |
| `AURORA_CONTACT_SHADOWS=0`, `1`, `alt`, `prepass` or `shell` | Sun contact shadows off, on, by turns, cast by the depth prepass alone, or by thin shells |
| `AURORA_RT_SHADOWS=1`, `0`, `both` or `back` | Ray-traced sun shadows forced on or off for this launch |
| `AURORA_RT_LIGHTS=1` or `0` | Ray-traced local light shadows forced on or off for this launch |
| `AURORA_RT_GI=1` or `0` | Ray-traced indirect light forced on or off for this launch |
| `AURORA_RT_REFLECTIONS=1` or `0` | Ray-traced reflections forced on or off for this launch |
| `AURORA_GI=0` | The traced indirect light without the global illumination probes, whatever Preferences say: its hits keep the sky's light, and the sky's ambient reaches every place |
| `AURORA_RT_GI_QUALITY=low`, `medium` or `high` | The traced indirect light's ray tracing quality for this launch (`high`, today's image, by default) |
| `AURORA_RT_GI_GRID=quality` | The traced indirect light keeps its quality's grid at every world size, as before the grid followed the size |
| `AURORA_RT_SUN_SOFTNESS=<0 to 4>` | The traced sun's softness for this launch, in place of Preferences' (0.2 by default) |
| `AURORA_RT_SUN_MORE=<0 to 3072>` | The further rays the traced sun may send a frame at sharp shadows' edges, for each 1024 pixels of the view, in place of the ray tracing quality's (to measure them) |
| `AURORA_RT_SUN_MORE_PASS=reuse`, `own` or `alt` | The pass that traces the traced sun's further rays, in place of the one chosen by what the rays meet: the reuse (as before), a pass of their own, or the two in turn (to compare them) |
| `AURORA_RT_GLASS=along`, `apart`, `sun`, `lamps` or `alt` | How the traced sun's and lamps' rays trace the glass, in place of the way chosen by what the rays meet (to measure each; the picture is the same) |
| `AURORA_RT_GI_DIAG=cycle`, `opaque`, `noposed`, `noshadows`, `novis`, `count` or `coarse` | Diagnosis only: the traced indirect light leaves out one part of its work (the image is wrong), to measure that part's cost; `count` logs the probes' reads, rays and candidate hits instead; `coarse` reads no probe of the finest cascade |
| `AURORA_RT_GI_DIAG=views`, `shares`, `sky`, `light`, `skyframes`, `skyprobes`, `openprobes`, `skyalone`, `skyreference`, `skysplit` or `skyfresh` | Diagnosis only: a view of one part of the traced indirect light, or the sky's and the reflections' shares as the probes gave them, before their pooling or against a reference |
| `AURORA_RT_GI_VIS=all`, `p1` or `p6` | Diagnosis only: which reads of a global illumination probe trace its visibility ray, to compare with the viewer's (`p6`) |
| `AURORA_RT_REFLECT_OWN=1` | Diagnosis only: the traced reflections shade every hit themselves, those the view shows too, to compare with the viewer's image |
| `AURORA_RT_NOISE=1` | Measure only: the log says every 30 frames how much the traced sun shadow, the lamps' share, the bounced light and the sky's share speckle |
| `AURORA_RT_LIGHTS_DIAG=sun\|lamps\|rays[,<seconds>]` | Diagnosis: colours over the image say what the traced shadows' history did with each pixel this frame, or with `rays` what stopped the sun's first ray of each pixel |
| `AURORA_RT_AB=<name>[+<name>…][,<seconds>\|on\|off]` | Diagnosis: alternates changes to the traced shadows, the contact shadows, the traced indirect light or GTAO's accumulation on and off in one launch, to see one place with and without each (the names are in `rt_shadows.rs`) |
| `AURORA_RT_EMITTER=sphere` | A lamp's traced rays stop at the sphere around its prim instead of passing that prim alone |
| `AURORA_RT_LAMPS=low`, `medium` or `high` | The traced lamps' quality for this launch, whatever the settings say (to measure each) |
| `AURORA_RT_POSED_BUILD=trace` or `build` | The avatars' traced levels built for a fast trace instead of a fast build (the default), to measure both; the picture is the same |
| `AURORA_RT_POSED_UPDATE=0` | The avatars' traced levels built from scratch at each new pose, as before, instead of updated in place, to measure both; the picture is the same |
| `AURORA_SOFT_SHADOWS=0`, `1` or `alt` | Soft sun shadows off, on or one second in two for this launch |
| `AURORA_SHADOW_SOFTNESS=<0-2>`, `AURORA_SHADOW_INTENSITY=<0-1>` | Size of the light of the soft shadows (1 = 2.3 degrees across; the real sun, 0.53 degrees, is a softness of 0.23) and darkness of the sun's shadows (1 = as before) for this launch |
| `AURORA_SOFT_PROJECTORS=0` | With the soft shadows, the projectors keep their 5-tap shadows (to measure their cost apart) |
| `AURORA_SHADER_LOOPS=bounded` | Measure only, Metal: the compute passes' shaders keep the counter wgpu writes into every loop, as before (`compute_modules.rs`), to compare the frame time; the picture is the same |
| `AURORA_SHADER_PATHS=all` or `<seconds>` | The scene's shaders keep every optional path compiled in (as before, the settings' too), or drop an unused one after that many seconds instead of 15 |
| `AURORA_RT_POSE_BUDGET=<millions>` | The posed vertices the ray tracer builds again in a frame held at that count for this launch (`4`: the fixed count of before) |
| `AURORA_RT_POSE_SHARE=<percent>` | The share of a frame's time those builds may take, for this launch (1 to 50; 15 by default) |
| `AURORA_RT_POSE_EVERY=<frames>` | The avatars' traced levels built again one frame in that many only, the nearest avatar's included: on the avatar in view, what a group does to a card with no time to pose it whole |
| `AURORA_RT_LIFT=skin\|late` | Where a traced ray starts, held for this launch: at the skin whatever waits, or as far off everywhere as where an avatar's level is late |
| `AURORA_PROJECTOR_TRACE=1` | Log projector shadow selection and fades each frame |
| `AURORA_CONTACT_SOFT=0` | Contact shadows with hard pixel edges (no softening) |
| `AURORA_CONTACT_VARIANT=bend`, `no-early-out`, `no-shared`, `short` or `skip` | Diagnostic: the contact shadows' shader without one of its constructs (GPU hangs of the AMD RX 9000 cards) |
| `AURORA_BLOOM=0`, `1` or `alt` | Bloom off, on or one second in two for this launch |
| `AURORA_DITHER=0` | The final image without its dithering, to compare the bands of a slow gradient |
| `AURORA_MOTION_BLUR=<0-100>` | Motion blur at that strength (%) for this launch, whatever the setting says (`0`: none) |
| `AURORA_AUTO_EXPOSURE=0`, `1` or `alt` | Automatic exposure of non-classic skies off, on or one second in two |
| `AURORA_SPECULAR_AA=0`, `1` or `alt` | Specular anti-aliasing off, on or one second in two for this launch |
| `AURORA_CLOUDS=aurora` or `legacy` | Volumetric clouds or the Legacy Viewer's flat layer for this launch, over the setting (and over `AURORA_DEMO_CLOUDS`) |
| `AURORA_CLOUD_NOISE=<file>` | Cloud noise file to read instead of the built-in one (a missing or damaged file tests the GPU fallback) |
| `AURORA_CLOUDS_DEBUG=weather` or `slice` | Measurement view of the volumetric clouds (the weather map, or vertical slices of the density) |
| `AURORA_COLORED_AMBIENT=0`, `1` or `alt` | Sky ambient softened, grey under linear and HDR skies (Legacy Viewer), coloured at full strength like the first PBR release, or one second in two |
| `AURORA_RIGGED_BLEND=exact`, `layers` or `exact-alt` | The order of the blended faces whatever the setting says: composed in the order of their fragments at each pixel; sorted, as the Standard choice of the setting; or the sorted order one second in three |
| `AURORA_RIGGED_BLEND=split`, `runs`, `copy`, `depth05`, `write`, `sorted` or `alt` | Depth of the blended faces of rigged meshes: object by object, what is half covered writing its depth as drawn, then the fainter texels, then their depth from 1/255 on a copy (`layers`, the Standard order of the setting); the same without the fainter texels' depth (#1024); where nearly opaque before their colour, then point by point where half covered (#966); from 1/255 on a copy (#948); where half covered before their colour; from 1/255; none (sorted with the others); or `split` by turns |
| `AURORA_OIT=0`, `1` or `alt` | The stochastic transparency off or on for this launch, whatever the setting "Order of transparent surfaces" says (`stochastic` is the same as `1`); `alt`: on two seconds in three, the setting's order the third |
| `AURORA_ST_SAMPLES=4` or `8` | The most samples a stochastic pass takes (default 8), to measure the cost and the grain of 4; for measurements, not a setting |
| `AURORA_ST_GUARDS=0` | The stochastic transparency's tests for a NaN left out of the alpha passes and of the resolve's samples, to measure what they cost; development builds only |
| `AURORA_SHADER_PRUNE=off`, `paths`, `alt` or `alt:all` | The scene's shader modules given to the drivers with the code that cannot run, as before `shader_prune.rs`; or without the code of the compiled-out paths only, the folded sets of `AURORA_PIPELINE_FOLD` made from the generic module; or those sets with and without a fragment module of their own, five seconds each; or everything against nothing, the folded sets with their own module against the generic pipelines of the plain shaders: same image, to measure what the removal gives |
| `AURORA_ALT_SECONDS=<n>` | How long each half of the alternations of `AURORA_PIPELINE_FOLD`, `AURORA_PIPELINE_FOLD_MORE`, `AURORA_SHADER_PRUNE`, `AURORA_RT_SUN_MORE_PASS` and `AURORA_RT_GLASS` lasts (five seconds by default), to leave the seconds that follow a change out of a measure |
| `AURORA_SHADER_RELOAD=1` or `watch` | The scene and water shaders read from the source checkout from the start; `watch`: reloaded each time one is saved ; development builds only |
| `AURORA_MESH_CPU=portable\|sse41\|avx\|avx2` | Limit the instruction set used by Quasar mesh kernels |
| `AURORA_VERTEX_BATCHES=0\|p18\|four\|1` | Select mesh vertex preparation for comparison |
| `AURORA_MESH_ORDER=adaptive\|baseline\|asset` | Choose the Quasar sorter, Meshoptimizer, or the asset order |
| `AURORA_TANGENT_CACHE=off\|memory\|disk` | Compare mesh tangent generation with memory or disk reuse separately |
| `AURORA_LOD_HIGH_BANDS=<n>` | How many lighter versions of a dense high level are drawn, the finest first, 0 to 3 (3 by default): 0 draws the high levels as uploaded; with `AURORA_LOD_OBJECT_BANDS=2`, 1 is the single version of before, for an A/B measurement |
| `AURORA_LOD_OBJECT_BANDS=<n>` | How many lighter versions of a dense high level objects have, each for half the size of the one before, 1 to 3 (3 by default, under about 1,500 pixels): 2 is the layout of before (under about 750 pixels), for an A/B measurement |
| `AURORA_LOD_CACHE=off` | The generated levels of detail are made again each time, neither read from nor written to the disk cache (`scene/level_cache.rs`): to time the jobs, or compare |
| `AURORA_LOD_AFTER_LOAD=off` or `<seconds>` | `off` waits for the requested level on the first draw. A number controls the wait during loading (30 by default, 0 to skip the hold). Spare CPU capacity can admit lighter high versions earlier. |
| `AURORA_DEBUG_GEOM_DELAY=<seconds>` | Every built geometry reaches the GPU that long after its job ended, as on a slow PC in a busy region |
| `AURORA_BLEND_AO=new`, `none`, `old` or `alt` | Which blended faces take the screen-space occlusion and indirect light: those opaque to the eye and the fainter ones lying on a solid surface (default), none, all, or `none` by turns |
| `AURORA_LIGHT_SKIP=off` or `alt` | Lighting looked up in full where its result is multiplied by zero (black faces, the sun's shadow of faces turned away from the sun), as before, or five seconds in ten: same image, to compare the cost |
| `AURORA_DEPTH_FACE_CULL=off` or `alt` | Submit even faces excluded by the opacity tests for occlusion depth and the rigged solid, fringe colour and coverage passes, continuously or five seconds in ten, to compare the cost at the same image |
| `AURORA_READ_SKIP=off` or `alt` | Faces read the normal, specular and emissive maps they do not have and work out the sky's reflection they do not show, as before, or five seconds in ten: same image, to compare the cost |
| `AURORA_PIPELINE_FOLD=off` or `alt` | The main view's scene pipelines stay the generic ones, which test the frame's switches at every fragment, as before, instead of the sets compiled for those switches, or five seconds in ten: same image, to compare the cost |
| `AURORA_PIPELINE_FOLD_BREAK=refused`, `accepted`, `water` or `all` | Every folded set's opaque pipeline made so that the device refuses it, as Apple's compiler failing does on some Macs: the set refused and the generic pipelines drawn, or the set drawn anyway, its frames rejected until the safety net turns the scene's folding off; `water`: the water's set alone, refused; `all`: the water's and the scene's |
| `AURORA_PIPELINE_FOLD_MORE=off`, a mask, `alt` or `alt:` and a mask | Which groups of the frame's other switches the folded pipelines take as constants too (all of them by default), or five seconds in ten: same image, to compare each group with the first folding alone |
| `AURORA_PIPELINE_FOLD_WATER=off` or `alt` | The water's surface stays drawn by its generic pipeline, or five seconds in ten, the other folded pipelines kept: same image, to compare the cost |
| `AURORA_DEMO_VIEWER_STATS=1` | Writes once to the log the viewer statistics report the grid would receive (demo mode, nothing sent) |
| `AURORA_DEMO_RENDER_INFO=<overlimit>[/<reporting>]` | The demo's region answers the avatar render info with these counts (8 reporting by default): the "may not see you fully" notice; the report it would get goes to the log |

## Build and test internals

These variables are set by the build scripts, the build gate or the tests
themselves: none of them is a test setting to choose by hand.

| Variable | Effect |
|---|---|
| `AURORA_BUILD_SLOTS=<n>` | Builds of the viewer crate that may run at once on the PC (default 2), for the build gate and `check.ps1` |
| `AURORA_GATE_NEXT=<path>` | The compiler wrapper the build gate hands over to (sccache), written by the scripts in `.cargo/config.toml` |
| `AURORA_COMPILED_VERSION`, `AURORA_LOGIN_VERSION`, `AURORA_BUILD_COMMIT` | Compile-time values written by `aurora-version`'s build script |
| `AURORA_BUILD_PROFILE` | Compile-time build profile written by `aurora-viewer`'s build script |
| `AURORA_TEST_CRASH_ALONE`, `AURORA_TEST_END_ALONE`, `AURORA_TEST_FRENCH_OFFER_ALONE`, `AURORA_TEST_SCRIPT_SEARCH_LANGUAGES_ALONE` | Set by a unit test on the test process it starts to run itself alone |

## Profiling

With `AURORA_PROFILE=1`, each `perf summary` line covers one second. Two
threads share a frame: the **main thread** runs the simulation and the
interface and closes the frame as a packet; the **render thread** turns the
packet into GPU work while the main thread is already on the next frame.
With `AURORA_RENDER_THREAD=0`, everything that follows runs on the main
thread.

- `fps`, `frame` (average time of a frame, in ms), `p95`, `max` and `slow`:
  the number of frames beyond 1.5 × the median of that second (the hitches
  shown by the frame graph). The frame is that of the main thread: the time
  between two turns of its loop, waits included.
- `ft=`: the frames of the second by whole millisecond, the empty ones left
  out (`ft=5:120,6:61,14:1`: 120 frames of 5 to 6 ms, 61 of 6 to 7 and one
  of 14 to 15; `99` holds everything from 99 ms on). Unlike `p95` and
  `max`, these counts add up over a reading: the frames of 10 ms or more
  per minute, and the p99 and p99.9 of a whole session, come from their
  sum.
- **Main thread**: the average CPU time of each step of the frame
  (`events`, `social`, `sync`, `media`, `lists`, `stream`, `params`, `ui`,
  `render`…), whose sum gives `frame`. `render` is what rendering costs the
  main thread: the frame packet and the wait for the render thread to take
  it (all the encoding, swapchain wait included, with
  `AURORA_RENDER_THREAD=0`).
- `max:`: the steps whose longest time on a single frame reached 1 ms in
  that second, the longest first, including the renderer steps (`r_*`), the
  parts of the streaming and of the sync (`s_*`), of the frame parameters
  (`p_*`), of the extras (`e_*`) and of the interface (`u_*`) and the
  `thread` fields, or `-` if
  there are none. A periodic slow frame appears there with the step that
  caused it, for example `max: media=6.10 render=2.31`, while its average
  stays tiny.
- `off_cpu:`: on the same principle, the steps of both threads that spent
  at least 1 ms **off the processor** in a frame (elapsed time minus the
  thread's CPU time, Windows, Linux and macOS), the longest first. A slow step
  listed there waited instead of working: a lock (the heap while the
  background tasks allocate, for example), or a core taken by another
  thread when the machine is loaded. The steps that hand work to the pool
  (`sync`, `lists`, `poses`, `r_finish`) wait there for their threads by
  construction; those that wait by nature (`render`, `limiter`,
  `r_acquire`, `r_present`) are not listed there. `r_poll`, the device's
  poll after the present, is: it waits when wgpu cleans up a finished
  frame slowly, the memory of the texture pages emptied meanwhile given
  back to the driver there (a `texture page memory: … given back in … ms`
  line when that took more than 4 ms; `… made in … ms (image …, memory and
  binding …, wgpu …)` for a page that took as long to make).
- `slow step: <name> took <ms> ms` (its own line, not in the summary): a
  call of the `u_inventory` lap (the inventory, Appearance, shape,
  wearable and AO windows) or a network event (`world event …` for the
  world's part, `app event …` for the viewer's) that took 20 ms or more
  in one frame, named, so that a stall in `max:` points to its call.
- `gpu wait: <ms> ms for frame <n> (gpu <ms> ms a frame); frame <n>: …`
  (its own line, at most 10 a second): the frame pacing waited 10 ms or
  more for the GPU to finish frame `n`, and at least twice the GPU's time
  for a frame's passes. It lists what the last three frames handed over
  carried besides their passes (the `w_*` work below, `nothing` when none)
  and the size of their write journal. The frame waited for is the oldest
  but one of them; the GPU's side of the same frames is in the
  `gpu outside` lines of `AURORA_PROFILE_FRAMES=1`
  (`gpu outside: frame=<n> between=<ms> copies=<ms> interface=<ms>`, `-`
  for a time it could not measure; the three times are those of
  `g_between`, `g_copies` and `g_interface` below).
- `thread=on|off`, then where the two threads meet:
  - `packet` (main thread, in `render`): the closing of the frame — the
    modified ranges of the scene tables in the frame's write journal, a
    copy of the CPU draw lists — and its hand-over;
  - `wait_render` (main thread, in `render`): the time spent waiting for
    the render thread to finish the previous frame (back-pressure: the
    render thread holds at most one packet, none waits behind). A frame
    that carries a screenshot is waited for entirely;
  - `rt_frame` (render thread): all its time on a frame, from the packet to
    the end of presentation, swapchain wait included (0 with
    `thread=off`);
  - `rt_idle` (render thread): the time spent waiting for the main thread's
    packet;
  - `pace` (main thread, in `limiter`): the frame pacing's wait for the
    GPU to finish the frame before, before the next frame reads its input
    (0 when the GPU is not the limit, or with `AURORA_FRAME_PACING=0`);
  - `input`: from the start of the frame, where it reads its input, to its
    presentation (the latency the pacing cuts; what the GPU still draws
    after `present` is not in it).

  A frame costs roughly the longer of the main thread's work (`frame` minus
  `wait_render` and `limiter`) and of `rt_frame`. `rt_idle` above 0 with
  `wait_render` close to 0: the main thread is the limit; the reverse: it
  is the render thread, or the GPU / vsync behind it when `r_acquire` or
  `r_present` hold most of `rt_frame`.
- **Render thread** (main thread with `thread=off`): the renderer steps
  (`r_*`: `tessellate` — the egui shapes cut into triangles —, `resources`
  — the replay of the write journal —, passes, egui, `finish`, `submit`,
  `present`, `poll` — the device's poll after it —, `acquire`, the wait for
  the swapchain image). With the render
  thread, they are those of the previous frame: the result of a frame comes
  back with the next hand-over.
- Main thread again:
  - the parts of the streaming work (`s_*`, in `results` and `stream`):
    `fetched` downloads handed to the streamers, `geometry` geometry built
    and placed in the arena, `decoded` other finished tasks, `tex_update`
    downloads and decodes started, `assets` meshes / animations / sounds /
    materials, `skin` skin bindings, `upload` textures sent to the GPU, of
    which `pages` new texture pages, `maintain` eviction and cache writes,
    `diag`;
  - the parts of the scene sync (in `sync`): `sync_list` removed and
    modified objects and the frame's list, `sync_plan` their placement,
    `sync_masks` the bake slots shown by what the avatars synced in full
    wear, looked at again where something they wear changed (on the
    helper threads), `sync_apply` moves and full syncs that fit in the
    frame's time budget, of which `sync_avatars` the avatars' full syncs,
    `sync_anchors` anchors of the skeletons and of the attachment points
    (writing, sending with the posed palettes, centre of the anchored
    objects), `sync_flexibles` the flexible prims (physics, and the meshes
    a view shows swept again) and the grass on new terrain, `sync_alpha`
    faces reclassified after the change of a
    texture's alpha class;
  - the parts of the frame parameters (`p_*`, in `params`): `screen` switch
    from loading to the world and teleport screen, `env` sky and water of
    the frame and their textures, `mirror` search for the nearest visible
    mirror, then the particles — `part_sources` systems set up or stopped
    by the object updates, `part_sim` simulation of each source,
    `part_list` instances of the frame sorted from the farthest to the
    nearest (`particles` gives their number) —, `lights` nearest local
    lights and `probes` reflection probes (search for the candidates by
    slices, slots, face to capture);
  - the parts of the extras (`e_*`, in `extras`): `loading` avatars still
    loading (their clouds and progress bars, what they wear counted again
    each frame until they show), `rez` the rez effect, `lod_fades` smooth
    changes of level of detail, `clouds` the loading clouds' particles and
    the rez effect's clouds dropped, `lost_textures` textures the GPU lost
    sent again, `lines` ban lines and the other animated markers;
  - the parts of the interface (`u_*`, in `ui`): `bars` top and bottom
    bars, `tags` avatar name tags and floating texts, `overlays` beacon,
    HUD texts, build tools and debug, `chat` conversations
    and contacts, `people`, `inventory` (inventory, appearance, AO),
    `menus` (context menu, confirmations, media, object windows, notecards,
    scripts, notifications), `places` (land, profiles, places), `maps`
    (minimap and world map), `perf`, `options` (environment and
    preferences), `rest` (teleport screen, bug report, closing; the whole
    screen outside the world) and `pass`, what egui adds around the
    windows. A closed window counts there what its code does anyway. Then
    `ui_shapes`, `ui_meshes` (one draw per mesh) and `ui_vertices` per
    frame, and `ui_vertices_max`, the largest number of vertices of a frame
    of the second: a peak of `r_tessellate` without a peak of vertices is
    not extra work;
  - the GPU time per element (`g_*`). On a Mac, Apple GPUs time only the
    boundaries of a pass: the elements are timed pass by pass (a mark
    between passes is the end of the pass before it, with the
    `Aurora-Viewer/wgpu` fork's Metal backend), and those inside a pass go
    whole to one element: the terrain and sky of the scene pass to
    `g_objects`, its water surface, glow and wet ground to
    `g_transparent`. The marks placed inside a pass do not
    wait for the end of the work of the draws that precede them: when the
    transparent faces are heavy, part of their lighting is counted in
    `g_post` (measured in demo: a share that changes from one second to the
    next). For them, read the sum `g_transparent` + `g_post`.
    `g_transparent` covers the sorted transparent faces, their interleaved
    glow, the debug and selection overlays, the particles and the end of
    the pass (in MSAA, the resolve of the image); water, the glow of the
    opaque faces and the impostors are not part of it. `g_post` goes up to
    the end of the pass of the worn HUDs: when they are displayed, it also
    counts the name tags of the world, drawn just before them, and the blur
    of the name plates (0.017 ms in demo with `AURORA_DEMO_HUDS=1` and
    `AURORA_DEMO_TAGS=voice`);
  - what the transparent faces draw: `blend` (faces), `blend_tris_k` (their
    triangles, in thousands), `blend_glow`, `blend_early` (share of the
    frames where their invisible fragments are discarded before lighting);
    what each lit fragment may have to walk: `lights` (local lights of the
    frame, 64 at most), `light_tiles` (share of the frames where it only
    walks those of its screen tile and of its depth) and `probes`
    (reflection probes);
  - the detail of `g_shadows_depth`: `g_cull` (GPU culling of all the
    views), `g_shadow0` to `g_shadow2` (the shadow cascades, from the
    nearest to the farthest) and `g_depth` (depth prepass and occlusion).
    This split is indicative: the GPU overlaps neighbouring draws, and the
    vertex work of a cascade spills over onto what follows it; to compare
    two paths, read their sum `g_shadows_depth`. Then, per cascade (suffix
    0 to 2), what the shadows draw: `sd` draws, `sd_cpu` those of the CPU
    lists (the terrain), `st_k` thousands of triangles, `sd_rig` and
    `st_rig_k` the share of the avatars and of the rigged meshes (the
    triangles only count the draws of the GPU lists). `shadow_path`: the
    shadow path of the second (`AURORA_SHADOW_LEGACY`);
  - `g_depth_msaa`: with MSAA, the prepass of the multisampled depth from
    which the scene pass starts (0 outside MSAA), also counted in
    `g_shadows_depth`;
  - `g_ssao`: the ambient occlusion alone, Legacy or GTAO (`AURORA_AO`),
    also counted in `g_effects`;
  - `g_contact`: the sun's contact shadows alone (`AURORA_CONTACT_SHADOWS`),
    also counted in `g_effects`;
  - `g_traced`: the ray-traced passes alone (their depth layer, the
    levels' builds, the traced shadows and lights, the indirect light;
    0 while nothing is traced: ray tracing off, or the Shadows switch
    off), also counted in `g_effects`. Before it, `g_contact` counted
    them too. The traced reflections are not in it: they come later,
    counted in `g_copy`;
  - `g_soft`: the soft sun shadows alone (`AURORA_SOFT_SHADOWS`, 0 while
    off), also counted in `g_effects`;
  - `g_planar`, `g_probe`, `g_copy`, `g_ssr`: the rest of `g_effects`,
    after the occlusion, the contact shadows and the soft shadows: the planar reflections
    (water, mirrors; the refracted water light is counted with them), the
    reflection probe face with its filtering, the copy of the scene for
    refraction and SSR (the cut-out pass and the submerged water particles
    are counted with it), and SSR;
  - `g_probe_shadow`, `g_probe_radiance`, `g_probe_irradiance`,
    `g_probe_filter`: `g_probe` in parts: the probe's shadow map (with
    the first capture of a probe, under a sky with a probe ambiance),
    the radiance face, the irradiance face (the same sky), the
    filtering (after the last capture); `probe_draws`, `probe_tris_k`,
    `probe_shadow_draws`: what each pass of a capture of a probe other
    than the default one draws, on average (draws, thousands of
    triangles; a capture drawing both passes draws them twice), and its
    shadow map's draws. Every 1,200 frames measured,
    a `probe captures:` line per variant of `AURORA_PROBE_SPLIT`
    (`split=1`: one pass a frame) gives its frames, the probe captures'
    GPU time per frame (`per_frame`, the default probe's included), the
    other probes' captures (`captures`, their `median`, `p95` and
    `max`, in ms) and the median of each part where it is drawn;
  - `g_bloom`: the bloom levels alone (`AURORA_BLOOM`, 0 while off), also
    counted in `g_post`;
  - `g_between`, `g_copies`, `g_interface`, each with its longest frame
    (`_max`): the GPU's time outside the passes, **not** counted in `gpu`,
    from two timestamps written first and last in each frame's submit.
    `g_copies` runs from the frame's first command to its first pass (the
    streamed textures and meshes, the compaction of the texture pages);
    `g_interface` from the end of the post passes to its last command (the
    interface, its glass, frame generation); `g_between` from the last
    command of the frame before to this frame's first (the presentation,
    the write journal's own submits, what the driver runs on the queue,
    and the GPU's idle time when it is not the limit). A `pace` far longer
    than `gpu` is in one of them. 0 on a card without timestamps between
    passes, and on macOS;
  - the draws and draw commands, the objects synced / rebuilt (`synced`,
    `rebuilt`: averages **per frame**; `rebuilt=0.2` at 175 fps is 35
    rebuilds per second, `AURORA_STILL_CHECK=1` tells which ones), the worn
    objects and rigged meshes placed by the GPU (`anchored`, which the sync
    no longer visits), the objects that move by themselves placed from a
    matrix of their own (`movers`, `AURORA_MOVING_ANCHORS`), the flexible prims whose mesh was swept again
    (`flexies`) and those simulated with their mesh held because no view
    shows them (`flexies_held`, `AURORA_FLEXI_CULL`), the posed avatars,
    the bytes of records and palettes
    sent to the GPU, those of the culling tables (`cull_kb`: faces,
    objects, boxes per bone) and of the vertices deformed in place
    (`vertices_kb`: flexible prims), and those of the whole write journal
    of the frame (`journal_kb`), the texture memory (live textures, texture
    pages and their allocated memory), the geometry memory, and the objects
    whose full sync is waiting for a frame that has time (`sync_backlog`:
    new objects waiting for their first sync included);
  - the video memory work of the second besides the passes, **totals**
    (`w_*`): the bytes the streamed uploads copied (`w_staged_mb`), the
    texture bytes moved from page to page by the compaction and the
    reductions (`w_moved_mb`), the texture pages that entered the table
    (`w_pages_new`, `w_pages_new_mb`: fresh video memory) and those handed
    over to be destroyed (`w_pages_freed`, `w_pages_freed_mb`), the frames
    that made the textures' bind group again (`w_rebuilds`), the buffers
    made larger (`w_grown_mb`: geometry and draw records, the new buffers
    whole) and the interface's own textures written (`w_ui_tex_kb`);
  - the costliest named steps of the main thread, **ms a frame**, longest
    first, at most 24 and from 0.01 ms (`steps:`, `-` when none): the windows'
    calls named in `slow step` lines; the pieces of `u_tags` (`tags_before`:
    the interface's start, the voice and the look-at marks; `tags_names`: the
    name tags and floating texts, itself in `tags_avatars` and `tags_texts`,
    each avatar's and object's turn, and `tags_texts_paint`,
    `tags_classic_paint`, `tags_plates_paint`, in which `plates_face` lays the
    plates' texts out and `plates_surface` draws their surfaces;
    `tags_markers`: the beacon; `tags_hover`; `tags_hud`); and those of
    `u_bars`, in their order: `bars_places` (favourites and landmarks),
    `bars_status`, `bars_toolbar`, `bars_items`, `bars_prepare`, `bars_misc`,
    `bars_bottom` (the bottom bar or the dock), `bars_room`, `bars_top` (the
    top toolbar), `bars_side` (the left and right toolbars), `bars_chrome` and
    `bars_chat` (the islands' status and chat), `bars_floating` (the floating
    blocks and the conversations' thumbnails), `bars_after` (the windows' room,
    the edits' history and the bars' actions); the environment windows
    (`env_windows`) and the Preferences: `options_state` (what the window reads
    from the viewer), `options_show` (the window, its pieces apart:
    `options_count` (the modified-settings count: every page after an input or
    a search, else one page at a time), `options_sidebar`, `options_page`,
    `options_footer`, `options_modals`) and `options_after`; the inventory
    window (`inventory::show`), in its order: `inv_facts` (what it reads from
    the world: worn items, names), `inv_prepare` (fetches and copied folders),
    `inv_window` (the window itself, in which `inv_counts` counts its sidebar's
    places, `inv_scope` chooses and searches what the list shows and `inv_list`
    draws the list: `inv_view` sorts the inventory again where it changed,
    `inv_tree` lists the open folders), then its dialogs and other windows; a
    sort of the whole inventory, at the window's first opening or after a
    change too large to follow, names its parts inside `inv_view`:
    `view_scopes` (Trash and outfits), `view_dates` (the folders' dates),
    `view_entries`, `view_shapes`, `view_keys` (a column's sort keys),
    `view_sort` and `view_index`;
  - `xmode=old|new` at the end of the line with `AURORA_SYNC_SLICE=alt`:
    the path of the sync during that second.

  A frame twice the last second's median or slower gets a `slow frame:`
  line of its own, at most four a second: its time, its laps from 1 ms
  (`laps:`), the time they spent off the processor (`off_cpu:`) and the
  frame's own named steps from 0.1 ms, longest first (`steps:`), which
  the summary's averages thin out. Opening the Preferences also writes
  `preferences shown: page <name>`, the page that frame drew. A font
  atlas egui emptied (at 80 % full it forgets every glyph and every
  laid-out text, and that frame lays its texts out again) writes
  `font atlas emptied: <before> % full before, <after> % now`.

  On a hybrid processor (performance and efficiency cores, read on
  Windows; `cpu cores:` at the start of the log says which), the summary
  ends with ` | cores: main_e=<share>% frames_e=<n>`: the share of the
  main thread's laps that ended on an efficiency core, and the frames with
  at least one such lap. A `slow frame:` line then has `e_laps:`, those
  laps of the frame (`-` for none). Where cores are kept for the frame
  (`AURORA_FRAME_CORES`), `cores:` also gives `main_r=`, the share of the
  main thread's laps that ended on one of them, and a `slow frame:` line
  `off_r:`, the laps that ended off them; with `alt`, the `xmode=old`
  seconds give them too, against the same cores: where the system put the
  main thread.

### Network

With `AURORA_PROFILE=1`, one `net summary` line per second during a grid
session (none at the login screen or in demo mode, which has no circuit).
Times are in milliseconds, distances in metres; counts are those of the
second, `-` means "not measured in this second". The Performance window shows
the input delay, the corrections, the loop pause and the event wait without
the variable.

- `ping`, `avg`: last round trip to the agent's simulator (measured every
  5 s) and the smoothed value the resend delay is computed from.
- `udp in= out= pkt/s`, then `in / out kb/s`: packets and throughput of all
  the circuits.
- `resent`, `given_up`: reliable packets we sent again, and those abandoned
  after their last resend. An ordinary reliable packet waits five times
  the Legacy Viewer's averaged ping, at least 1 s, fixed when it is sent
  and at each resend, then is given up after three resends. That average
  starts at 1 s (a 5 s wait), is at least 1.6 s after the first ping reply
  (a 100 ms ping gives 1,620 ms, an 8.1 s wait) and stops at 2 s, which
  it also is while a ping is unanswered (a 10 s wait). The login circuit
  code keeps a fixed 5 s wait. `dup`: packets the
  simulator resent although we had them (our acknowledgement was late or
  lost). `unacked`: reliable packets still waiting for their acknowledgement.
- `gaps`, `late`, `lost`: provisional sequence holes, those filled before
  their deadline, and confirmed losses. A hole becomes `lost` only after
  sixteen smoothed round trips (ping floored at 100 ms), at most 5 s, like
  the Legacy Viewer; an unanswered ping can extend that grace. A
  resend or reordered packet arriving within that grace is not a loss.
  The displayed loss percentage and the simulator bandwidth regulator
  use `lost`, with received packet counts over the same period, even if a
  slow frame makes the period longer than a second. Sequence restarts and
  wraps do not create losses. `gaps - late` may include holes still pending
  or cleared by a restart; use `lost` to diagnose actual timeouts.
- `loop_max`: the longest time the session loop spent on one wake-up (a
  packet, a tick, a command). During that time no circuit is read,
  acknowledged or answered: a value of tens of milliseconds is a pause of
  the whole network side.
- `events`, `left_max`, `wait_max`: events applied by the main thread, the
  most left in the channel at the end of a frame (its 8 ms box was full) and
  the longest time an applied event had waited since the network sent it.
  A position update that waited is drawn that much later.
- `agent_updates`, `input_delay_max`: AgentUpdates sent, and the longest
  wait between a change of the control flags (a key pressed or released)
  and the AgentUpdate that carried it. This is what the viewer adds to the
  ping before the simulator knows about a key.
- `corrections`, `largest`: reports of the simulator that put our avatar
  more than 0.5 m from where it was extrapolated (Firestorm's
  `AGENT_POSITION_SNAP`), and the largest distance of the second, moves of
  more than 10 m left out. A lagging simulator shows here as rubber-banding.
- `http active= queued= done= failed= retries=`, then its throughput: asset
  requests in flight and waiting at the end of the second, finished, failed
  for good and sent again during it. The line `asset host <name> answers in
  HTTP/…` appears once per host: the protocol decides how many requests one
  connection carries.
- `event_queue idle= errors=`: polls of the simulators' event queues that
  ended without an event after being held 10 s or more (the normal case:
  about two a minute per simulator in a quiet place), and polls counted as
  errors (ended sooner, or refused). Fifteen errors in a row, each one
  waited for 3 s longer than the one before, close the queue; when it is the
  agent's region the session ends with "connection lost", as in Firestorm.
- `objects full= cache_hit= cache_miss=`: objects the simulators sent in full
  (ObjectUpdate, ObjectUpdateCompressed), and those they announced by their
  cache entry (ObjectUpdateCached) that the object cache held, or did not
  and were asked for in full. Second after second, the curve of an
  arrival: in a region already visited, whether it waits for the
  announcements or for the objects missing from the cache (with
  `left_max`: whether the main thread keeps up with them).

Three more lines are written without the variable, to read next to
`loop_max` and `gaps`:

- `udp socket buffers: receive … bytes (system default …), send …`: once per
  session, the sizes the system granted for the circuits' socket (800,000 and
  200,000 are asked for, as Firestorm does).
- `object cache for <region>: … entries, read in … ms`: the cache file of a
  region, read when its handshake arrives; the reply to the handshake leaves
  after it.
- `object cache written: … objects, … KiB in … ms`: a cache that changed,
  written every two minutes, when its simulator goes and at the end of the
  session. Neither the read nor the write is done by the session loop: their
  time must not show in `loop_max`.

### Every 10 seconds

With `AURORA_PROFILE=1`, additional lines every 10 s, in demo mode too, to
rank what a long session costs by area. Counts are those of the 10 s,
durations in ms; a duration's `n= p50= p95= max=` is read from buckets a
quarter of a power of two wide: the percentiles are within 19 % (never above
`max`, which is exact). The probes cost a relaxed atomic addition or two
where they count (a packet, a request, a decode job) and nothing without the
variable; the lines themselves are written by the main thread once in 10 s,
the objects walked once for `avatar summary` (well under a millisecond for
tens of thousands of objects), the threads listed by a thread of their own.

- `msg summary`: UDP messages, `in` then `out`: messages and kilobits per
  second, then the 15 heaviest types as `Name=count/kilobytes` (whole
  packets, headers and appended acknowledgements included; resends count
  again), `others=` for the rest. Then `objects`: objects received in full
  uncompressed (`full`, ObjectUpdate) or compressed (`compressed`),
  `terse` moves, `cached` announced by their cache entry, of which
  `cache_hit` held by the object cache and `cache_miss` not, `requested` in
  full (RequestMultipleObjects) and `killed`.
- `http summary`: `queued` asset requests waiting for a slot at the end,
  `queue_peak` the most during the 10 s; then one segment per kind of
  request seen — `texture`, `mesh`, `anim`, `sound`, `material`,
  `settings`, `landmark`, `asset` (bakes and others), `inventory` (folder
  fetches) and `cap` (the other LLSD capability calls; the event queue polls
  are not counted) — with `started`, `done`, `failed` (by class:
  `failed_none` no response, `failed_4xx`, `failed_5xx`, `failed_other`),
  `retries`, throughput, `in_flight` at the end and its `peak`, `latency`
  from the request's slot to its result (retries included) and, for the
  assets, `wait` in the queue before a slot. `hosts:` the 5 asset hosts
  that sent the most: `host=responses/kilobytes errors= ttfb_avg= ttfb_max=`
  (time to the response headers). A long `wait` with a short `latency`:
  the queue is the limit, not the servers.
- `asset summary`: `texture_decode` the decode jobs (JPEG 2000 to the
  staged chain), `bc7` the BC7 encoding of those that tried it,
  `decoding` the textures waiting for a decode or decoding and
  `upload_wait` those decoded waiting for the GPU (average over the frames
  and most), `j2k_cache` disk cache reads found or not and `bc7_cache_hit`
  textures read back as BC7 without a decode; `mesh_decode` a level of
  detail decoded into geometry, `mesh_parse` header and skin of the bytes
  downloaded or read, `mesh_cache` disk cache reads found or not,
  `meshes_fetching_max`; `jobs` the background jobs queued or running,
  `geom_pending_max`; `gpu_upload` the MB per second of textures and of
  geometry written to the GPU.
- `object flow` counts newly inserted objects (`added`) and among them
  non-avatar roots (`new_roots`), excluding repeated updates and changes
  of local ID. Compare with `msg summary` for traffic and cache requests.
  The remaining fields describe the last sample. `known` counts objects
  in the store and `worn` counts attachments excluding HUDs. `missing_roots`
  counts listed attachment roots still missing within draw distance, or
  `-` before an outfit survey. The simulator does not announce a total
  number of expected scenery objects. `sync_wait` counts deferred syncs,
  `geometry_wait` includes objects parked on geometry and those showing
  fallback levels, `prepared` counts objects with draw records, and
  `visible` comes from the last cull. These categories overlap.
  `camera activity` marks seconds in which the eye, aim, focus distance
  or field of view changed. It records no coordinates. Compare these
  times with new roots, geometry and visibility to separate incoming
  objects from a change of view.
- `avatar summary`: in the last frame, the avatars of the scene (`total`,
  `max` over the 10 s), drawn in full (`full`, `full_in_view`), as impostors
  (`impostors`, `impostors_in_view`, `pictures/s` taken), as silhouettes
  over the complexity limit and hidden while loading; `complexity` sum,
  largest and average over the avatars it is known for; `attachments` worn
  (HUDs left out), those of the avatars drawn in full, `rigged` meshes and
  their triangles in thousands (`rigged_tris_k`, then `full=` for the
  avatars drawn in full) and `worn_tris_k_full` all the worn triangles of
  the avatars drawn in full, at the level of detail built; `animations`
  playing on the posed skeletons (and the most on one); `posed` skeletons
  per frame and `skeletons_rebuilt` per frame (a shape, an attachment or
  their age changed).
- `memory summary` (MB): the process's `working_set`, its `peak`, its
  `private` committed memory and its page faults per second; the GPU:
  `budget` the system grants the process, `usage` what the driver counts,
  `allocated` its live textures and buffers (VK_EXT_memory_budget, `-`
  without it), `other` what `allocated` holds beyond the texture pages and
  the geometry (render targets, shadow maps, tables); then the textures
  (`texture_mb` their levels, `pages`, `pages_mb` allocated),
  `texture_target_mb` and `pressure` of the texture budget, `geometry_mb`
  the geometry arena and `geometry_used_mb` what is used of it. On Linux
  `working_set` is the resident memory (`VmRSS`), `peak` its high-water
  mark (`VmHWM`) and `private` the anonymous memory, resident or swapped
  out (`RssAnon` + `VmSwap`). On macOS `working_set` is the resident
  memory, `peak` its high-water mark and `private` the physical footprint
  (`phys_footprint`, Activity Monitor's Memory column: resident or
  compressed).
- `cpu summary` (Windows, Linux and macOS), written by the `aurora-probe` thread:
  the process's CPU time as a share of one core and of all the cores,
  `machine=` how busy all the cores were (every process: another program
  loading the PC shows there), then each group of threads as a share of
  one core, the busiest first: `main`, `aurora-render`, `aurora-worker`
  (the frame's parallel loops), `aurora-jobs` (decodes, meshes, disk),
  `aurora-net` (the network runtime), `aurora-pages`, `aurora-trash`,
  audio, voice, `unnamed` (the driver's and the system's threads)…; a pool
  gives its threads and its busiest one (`aurora-jobs=320%(14t max=31%)`);
  the groups under 0.1 % of a core are only counted (`quiet_groups=`).
  `main` near 100 %: the main thread is the limit; a pool near its thread
  count × 100 %: that pool is; `machine` near 100 %: the PC is.

### Teleports and region crossings

With `AURORA_PROFILE=1`, a teleport or a region crossing writes one
`teleport timeline:` or `crossing timeline:` line when it ends: its
outcome and length, then every step as `+<ms since the start> <step>`, then
`link:` what the circuits lost meanwhile (`lost` = `gaps` − `late`,
`resent`, `given_up`, `dup`, `event_queue_errors`). Regions are named by
their grid coordinates (`1000,1003`).

- A teleport starts at the request sent (TeleportLocationRequest,
  TeleportLandmarkRequest, TeleportLureRequest) or at a TeleportStart the
  viewer did not ask for (`begun by the simulator`); its steps:
  TeleportStart, each TeleportProgress with its text, TeleportFinish, the
  new region's circuit (`UseCircuitCode sent`, or `already open for … s` when
  it was a neighbour, whether it was acknowledged, then `UseCircuitCode sent
  again … TeleportFinish`), `circuit … up`
  (UseCircuitCode acknowledged), CompleteAgentMovement sent, the seed
  capability asked once that message has gone and its reply (number of
  capabilities and time, or the error), `event queue … started` and its
  first event, EstablishAgentCommunication, AgentMovementComplete received,
  the viewer applying the arrival
  (seated or not, objects worn), RegionHandshake and its reply, the first
  object update of the region, the first update of our avatar after the
  arrival (and how far it was from where it was drawn), the previous region
  kept as a neighbour or its circuit closed, the appearance or outfit
  version asked, corrections of our avatar's position. It ends `arrived
  (teleport screen hidden)` (`…, old screen)` with `AURORA_TP_SCREEN`),
  `failed (TeleportFailed: <reason>)`, `failed (the
  region did not confirm the arrival in time)`, `arrived` 20 s after
  AgentMovementComplete without a screen, `timed out` after 90 s, or
  `interrupted by the next one`. A teleport inside the region ends 2 s after
  its TeleportLocal.
- A crossing starts at the CrossedRegion event; same steps from the
  circuit on, then `arrived` 5 s after AgentMovementComplete (the
  corrections and the first update of our avatar in those 5 s show how far
  it snapped; between CrossedRegion and AgentMovementComplete no
  AgentUpdate leaves: the avatar does not answer the keys), or `timed out`
  after 30 s.
- `region link:` lines, as they happen: EnableSimulator,
  EstablishAgentCommunication, UseCircuitCode sent, circuit up (or not
  acknowledged), UseCircuitCode sent again (an EnableSimulator or a
  TeleportFinish for a circuit already open), event queue started or given
  up, DisableSimulator, circuit closed (with how long it was open). Inside a
  timeline they are steps too. Without `AURORA_PROFILE`,
  `RUST_LOG=info,aurora_net::session=debug` still writes each
  `UseCircuitCode sent again to region <handle>` and each event of the
  queues.
- The demo's remote teleport (`AURORA_DEMO_TP=remote`) writes a timeline
  with its simulated steps only (no simulator: no messages).

### Prims of the mini-map

With `AURORA_PROFILE=1`, one `map prims:` line every 10 s for each map
that draws its objects (the mini-map, the map of People › Near you):
the prims outlined around the frame, how many times their outlines were
redone since the last line, and the longest of those in ms: what it took
on the frame (the copy of the prims to outline) and away from it (the
outlines themselves, made by a background job while the map keeps
drawing the last ones) (`ui/minimap/prims.rs`). Standing still with the
zoom left alone, expect 0 in a place where nothing large moves: an
update that changes neither where a prim is, how it is turned, its size
nor its kind redoes nothing. A prim that moves redoes them at most four
times a second (40 per line), a zoom or a flight at most ten times a
second; the footprint of a mesh that has just been made redoes them
once. The cost of the maps per frame is `u_maps` in `perf summary`: the
part on the frame must stay well under a millisecond in a busy region.
The outlines themselves cost the frame nothing: the renderer keeps them
(`AURORA_MAP_PRIMS` above gives the way before, for a comparison), so
`ui_vertices` must not grow with the number of prims outlined.

### Object under the cursor

With `AURORA_PROFILE=1`, one `hover summary` line per second as long as the
cursor is over the world (none when it is over the interface, in mouselook
or when Alt, Ctrl or Shift is held): what the search for the object under
the cursor did (`scene/hover.rs`), apart from the `hover` step of
`perf summary`, which also counts the HUDs and the setting of the cursor.

- `search=new|old`: the way of searching of that second
  (`AURORA_HOVER_LEGACY`);
- `hud_ms_per_frame`: the time of the HUD pick, made each frame before
  searching in the world;
- `asked`: the frames that requested the object, `searches`: those where it
  had to be searched (the others kept the answer), `ms_per_frame`: the
  search time spread over each frame, `longest_ms`: the longest search;
- `why:` why the kept answer no longer held (a search can count in
  several): `none` no answer, `ray` the cursor or the camera moved, `depth`
  the depth read under the cursor changed, `index` an object moved or
  changed near the ray, `refresh` the answer was 100 ms old;
- `index:` what disturbed the index first: `bounded` an object with its
  bounds, `always` an object tested whatever the ray (avatar, rigged mesh),
  `changed` an object updated without moving, `reset` everything was
  removed;
- `per search:` per search, the candidates of each stage — `ignore` (IGNORE
  objects that stop the ray), `see_through` (transparent faces with an
  action), `point` (object at the point found) —, the time of the pass over
  the index (`index_ms`, classes to establish included), of the search for
  the point (`point_ms`) and for the object at that point (`object_ms`),
  then the exact tests: `tested` objects whose triangles were requested,
  `boxes` those whose box the ray hits, `triangles` triangles tested one by
  one, `hierarchies` faces that went through their hierarchy instead;
- `ignored`: the searches that met an IGNORE object (they take all the
  candidates again), `classes_set`: the classes established in the second,
  `repaired`: the classes found wrong by the rotating verification since
  launch (must stay at 0).

### Texture loading

Without any variable, the log receives a `texture load:` line at the end of
each texture load (`scene/texture_load.rs`): from the first file read,
downloaded or decoded until nothing is left to read, download, decode or
send to the GPU for 2 s. Small loads (fewer than 200 decodes and less than
5 s) do not get one. A loaded region never stops completely (a few
downloads always remain in progress): as long as a load lasts, a
`texture load (running):` line gives its progress every 10 s, and the
arrival in another region (login, teleport) closes the one in progress
(`cut by an arrival`) so that the next one only counts the new region. Each
line gives:

- the duration of the load, the "time until everything is loaded" to
  compare from one version to another and with Firestorm at the same place,
  and the textures loaded out of those known;
- the JPEG2000 decodes, including those of a texture already displayed at a
  coarser level and those whose texture goes to BC7, and their number per
  reduction level (`discard 0..5`, 0 = full resolution); the megapixels
  decoded;
- `decode jobs` sums elapsed time across workers, including waits.
  `codec` and `convert` cover JPEG2000 and conversion to 8-bit pixels.
  `rgba`, `mips` and `bc7` cover expansion, alpha classification, filtering,
  encoding and quality checks. `staging` includes the picking mask, cache
  serialization, waiting for mapped space and the write lock, and the CPU
  copy. GPU commands execute later. Compare pixel work per decoded
  megapixel and staging per job at similar byte counts and concurrency.
- the bytes downloaded and the number of responses, the successful and
  missed reads of the disk cache (JPEG2000 data), and the textures read
  back from the transcoded cache (`read as BC7 without a decode`): sent to
  the GPU without decoding or encoding;
- `first pixels of … downloaded textures … s after their request on
  average, … s weighted by their size on screen`: for the textures that
  had to be downloaded, the time between their first request and their
  first pixels on screen. The second figure weights each texture by the
  area it covers: how long a pixel of a new texture stays without its
  picture, which is what an arrival looks like. `… asked before that size
  was known` counts the first requests sent for a texture not seen on
  screen yet (out of view, or just arrived): they leave at the lowest
  rank and for the smallest range.

While meshes download or generated levels of detail are made (those made
once the scene has loaded come after the last download), a `mesh load:` line
(`scene/meshes.rs`) gives every 10 s the requests sent and the megabytes of mesh assets downloaded since
the start of the session, and the meshes loaded, downloading and failed:
beside the bytes of the `texture load:` line, what an arrival costs in
meshes. It ends with the levels of detail that "Repair poor levels of
detail" rebuilt for their few triangles, rebuilt for their shape (a level
with enough triangles that stands away from the high level), rebuilt for
their texture (the right shape under texture coordinates that point
elsewhere), lightened and
kept as uploaded among those it looked at, their triangles as uploaded and
as drawn, and the time of the jobs that made them, the comparisons with
the high level included (summed over the background tasks); then the same
for the high levels that "Lighten dense meshes seen from a distance" gave
a lighter version, or kept as uploaded for want of triangles to lose;
then, among all of these, the generated levels of the meshes worn by
avatars, with their triangles as uploaded and as drawn.

What the simplifier behind it costs, and how far its levels are from the
source, is measured outside the viewer, on generated meshes or on a folder
of mesh assets, next to the meshoptimizer library at the same triangle
counts:

```powershell
cargo run --release -p aurora-assets --example lod_bench
```

Options: `--runs <n>` (best of 5 by default), `--samples <n>` (points of
the distance measure), `--only <name>`, `--uv <weight>`,
`--border <weight>`, `--normal <weight>` (0: the normals do not count),
`--detail <width>` (the width the normals are averaged over, a fraction
of the mesh's size), then a folder. Per mesh and per level (1/4, 1/16 and
1/64 of the triangles): the triangles reached, the time of the whole
chain, and the distance between the two surfaces (root mean square and
largest, as a fraction of the mesh's largest dimension).

The cost of decoding alone is measured outside the viewer on a folder of
cached textures (read-only), per size class, on one thread then on as many
threads as the background tasks:

```powershell
cargo run --release -p aurora-assets --example j2k_bench -- "$env:LOCALAPPDATA\Heartcore\HeartcoreViewer\cache\tex"
```

Options: `--sample <n>` (2000 textures by default), `--threads <n>`,
`--levels 0,1,2,3`.

What BC7 compression gives on the same folder (share of the textures that
pass the quality check, video memory with and without it, cost of encoding
against decoding), opaque textures and textures with alpha apart:

```powershell
cargo run --release -p aurora-render --example bc7_check -- "$env:LOCALAPPDATA\Heartcore\HeartcoreViewer\cache\tex"
```

Options: `--sample <n>` (1000 by default), `--discard <n>` (decoded level,
0 by default).

#### Quiet bridge discovery

The viewer asks for the bridge on the worn root's own channel through ScriptDialogReply (agent ObjectID, zero button index, exact worn root in the label), at most every five seconds while connecting/recovering. The scripts accept only their owner's exact request and apply their own five-second throttle; the offline bridge simulator answers these commands and never sends a hello by itself. These checks are offline and do not validate simulator delivery.

**`AURORA_DEMO_BRIDGE_QUERY=radar|scripts|object|error`** — authenticated read-only bridge services. Set `AURORA_DEMO=1` and use the usual automated-window title/border. The scenario provisions the real offline factory; all BridgeQuery commands receive synthetic replies without using a network endpoint. `radar` adds Sky Visitor with an unknown coarse altitude (1020 m), opens People / Nearby and returns 2048 m through the bridge service; its displayed distance must become approximately 2 km. Known native/coarse heights remain authoritative and are not queried. The demo opens the real radar options to inspect the simple correction toggle without diagnostic counters. `scripts` asks for a demo object at frame 700; local chat must show 12/17 running scripts, 1088 KiB allocated memory, 1.250 ms CPU and 0.200 ms pathfinding (localized decimal separators). `object` dispatches the real Object information context action at frame 700 and reports the basic script summary followed by all extended object fields (three prims, land impact two, nineteen inventory items, four-metre distance, identity links, UTC timestamps and attachment status), without changing a preference. `error` produces a safe missing/unavailable-object report rather than a raw HTTP body or private address. Capture at frame 1050 or later, after the factory save/reattach delay. These fixtures cover UI and dispatch, not the real LSL runtime.

Read-only bridge unit coverage includes batch/rate limits and fair coverage of a 320-avatar crowd, partial/empty results, strict requested-UUID/numeric/name decoding, known-position priority, fourteen-second expiry, region/session/teleport cleanup, disabled correction, inspection priority/provisioning/timeouts and stale replies. A failed current query triggers only quiet throttled discovery, preserving the confirmed lock and the command in flight; obsolete replies cannot initiate recovery. The actual shipped LSL query/auth control flow is also evaluated with deterministic API stubs for bounded requests, token rejection, unavailable targets, unusual names and metric units. This is not a simulator/Havok test.

**`AURORA_DEMO_AO=firestorm|empty`** — AO startup reconstruction. `firestorm` seeds a synthetic Legacy Viewer catalogue and an empty shared Heartcore parent; the real bootstrap and inventory-mutation callbacks must create #Heartcore/Heartcore AO, preserve sets/links/options and the four actual legacy swim mappings and select the remapped set without changing any #Firestorm folder or item. Floating, Swimming Forward, Swimming Up and Swimming Down (including their Swim.H/N/U/D aliases) must be fetched and copied when present; The approved completion copies available donor configurations into the slots only Heartcore has. A missing donor for a required slot must keep swimming unavailable; copying the set must not enable the swimming preference. `empty` opens an AO without either source and must create no AO data or upload prompt. `swim` remains the visual check that the old import-pack button is gone in English/French. All scenarios are offline and never log into a grid.

**`AURORA_DEMO_AO=firestorm-wait`** — cached inventory with delayed write/readback services. Seeds a synthetic MonSet with Standing:CT15.00:CY:RN under #Firestorm/#AO and no native AO. Before frame 720, the ordinary AO window must show loading and no new AO folder. At frame 720 both synthetic capabilities become available through the same writable gate as production; the real bootstrap must reconstruct exactly one #Heartcore/Heartcore AO/MonSet, preserve the standing options, the four actual swim mappings and the original source. Capture at 620 (waiting) and 1000 (saved); offline only.

**`AURORA_DEMO_AO=migrate|migrate-done`** — explicit Legacy Viewer migration beside an already existing native AO. Both modes seed two synthetic legacy sets and one native default, so automatic fallback must do nothing. `migrate` opens the real picker at frame 360, initially showing the duplicate-name guard for Heartcore AO. Choose Old Walk Set or change the destination name, then migrate; cancel must leave inventory and the native selection unchanged. `migrate-done` chooses Old Walk Set and invokes the real action at frame 720; capture at 1000 to check the new selection and saved status. The native default is retained, only one set is added, the legacy source stays unchanged and the four actual swim mappings retain their original animation targets, order and cycles. These fixtures are offline only.

**`AURORA_DEMO_AO=migrate-alchemy|migrate-alchemy-done`** — the same fixture plus one synthetic Alchemy set, Alchemy Dance Set, in an `Animation Overrides` folder at the inventory root. `migrate-alchemy` opens the picker with Alchemy chosen and that set selected; switching back to the first choice lists the two legacy sets again and drops the Alchemy choice. `migrate-alchemy-done` migrates Alchemy Dance Set at frame 720; capture at 1000. The native default is retained, the Alchemy folder stays unchanged and the four swim slots are completed like a Legacy Viewer set.

Merge validation after main integration (2026-10-16, PR #493): PowerShell parsing, formatting and workspace/all-target Clippy pass; the full unfiltered workspace test run reports 3,210 passed, zero failures and 24 ignored. The previously excluded transparent-mesh GPU test now passes on this combined source. Bridge reception preserves the original datagram timestamp, with a buffered-motion regression; the toolbar catalogue lists each new feature once and retains the legacy move_lock alias. Shortcut coverage preserves the newer Ctrl+Space library binding when jump is rebound to Space. Object-menu regression expectations now recognize bridge script information as available. Public protocol capability names have two narrow, explained Gitleaks annotations. LSL lint reports zero errors/warnings; deterministic actual-source evaluations retain 15 quiet-discovery cases, 81 run cases, 50 passage cases and water/surface-return ownership and bounds checks; these are not Havok simulations.

Construction inspector proposal (2026-10-16): use the General, Transform,
Materials and Create demos to inspect title permission states, numeric step
buttons, inline material options, shared rez-under-land-group, and the vertical
coordinate column. On the grid, the human checks both picker resource types,
all three sources, collapse/reopen, UUID acceptance/rejection and cancellation.
Link two independent objects and wait for simulator confirmation: one root,
child-colored outlines, one whole-object selection and consistent bounds.
Compare linked-prim navigation with script-side link numbers, especially for
pre-existing linksets; UDP ObjectUpdate carries ParentID but no link number.

### Interactive water

| Variable | Purpose |
|---|---|
| `AURORA_DEMO_WATER=medium` | Offline coast, moving hull, pillars, wading and submerged avatars |
| `AURORA_DEMO_WATER=off:exclusion` | Invisible water exclusion above/below the surface; use `medium` for enhanced water |
| `AURORA_DEMO_WATER_SHADERS=1` | Load water shader sources for offline material iteration |
| `AURORA_WET_DEBUG=1` | Wet avatars tinted by how their material takes water: red soaks it up, green sealed, blue see-through (hair, fur), white where beads sit (demo and grid) |
| `AURORA_DEMO_WATER=high:wet` | Wet avatars: five bathers in different outfits soak in the lagoon, walk up the beach and dry (`:wet-close` frames the sealed suit, `:wet-line` the bathers chest deep in the water for the water line, `:wet-lamp` a lamp on the beach before them, for the look at night, `:no-wet` turns the look off, `:no-line` the water line where the water meets avatars and objects) |
| `AURORA_DEMO_WATER=medium:sea` | Wind-driven sea over the demo lagoon, with a wind panel, sheltering structures, floating objects and an island (`:sea-low`, `:sea-boat`, `:sea-island`, `:sea-mirror`, `:sea-lake`, `:sea-floor`, `:sea-high`, `:sea-sweep`, `:sea-turn`, `:sea-panel`, `:sea-beach`, `:sea-crash`, `:sea-spray`, `:sea-roof`, `:sea-reef`, `:sea-kelp`, `:sea-lakeshore`) |
| `AURORA_DEMO_SEA_WIND=<m/s>[,<from°>]` | Initial wind of the `:sea` modes (6 m/s from the west by default) |
| `AURORA_WATER_SHORE_MAP=0` | The sea grid's shore map off: meshes in the water shelter as their boxes, to compare (demo and grid) |
| `AURORA_DEMO_SEA_PRESET=<preset>` | With the `:sea` modes: the Sea panel's preset (`calm`, `breeze`, `swell`, `storm`, `stylized`), set there |
| `AURORA_DEMO_SEA_SHAPE=<wind m/s>,<swell>,<chop>,<crests>,<foam>,<spray>` | With the `:sea` modes: the Sea panel's sliders set to these (scales: 1 is 100 %), on `AURORA_DEMO_SEA_PRESET`'s shape or the default one, to reproduce a sea tuned on the grid |

Water exclusion: compare `off:exclusion-control` with `off:exclusion`, then
`medium:exclusion-control` with `medium:exclusion`. The left red floor must
remain visible, with water removed only through the invisible face above it.
The right green floor has an exclusion below water: the nearer water remains.
No grey texture, scene-depth occlusion, shadow or reflection should appear.
Repeat with `AURORA_CPU_CULL=1` and with MSAA; Ctrl+Alt+T reveals the hidden
faces. Actual edited faces and persistence across reconnect need human grid
validation, following the same checkbox/confirmation flow as the Legacy Viewer.

The enhanced-water master is disabled by default (2026-10-19), including
missing/partial saved preferences and Aurora section reset. Individual effects
stay selected for an explicit opt-in; saved on/off choices survive reload and
graphics-preset changes. Only the global activation carries the shared experimental
warning triangle and its localized tooltip in Preferences › Water. Compare
disabled and enabled FR/EN captures: individual controls have no warning marks,
disabled effect controls stay readable and the global warning must not overlap
text or its switch.

Experimental water defaults validation (2026-10-19): final `scripts/check.ps1` green, 3,576 passed, zero failures, 26 ignored; scripts/formatting/Clippy clean. Regressions cover fresh/missing/partial defaults, disabled render flags, saved choices, all graphics presets, Aurora section reset and explicit bulk opt-in. Built the default dev viewer and inspected `.scratch/ao-water-spacing-final-fr.png`, `ao-water-spacing-final-en.png` (1024x768), `water-experimental-off-fr.png` and `water-experimental-on-en.png`, compared with `ao-optional-water-controls-fr.png` and `water-experimental-before-fr.png`. The two gesture gaps are wider and scrolling remains available. Water preferences show exactly one warning on global activation, with ordinary individual controls and readable disabled choices. Both water modes are explicit offline fixtures; they do not verify a real user's saved preference. Last-five disabled-water preferences before/after medians: 60 FPS, UI 0.83/0.80 ms and GPU 1.95/1.59 ms; baseline compilation and desktop load vary, so no isolated performance gain is claimed. Preferences captures have zero warnings/errors/panics; AO captures have no errors/panics and only the baseline synthetic missing-outfit warning. Human acceptance remains required before PR.

Modes `off`, `low`, `medium`, `high`, `ultra` explicitly select the demo's initial master/quality, overriding the normal disabled default; `medium:underwater` (or another quality with `:underwater`) starts the camera below the surface. The `cycle` mode (also `cycle:window` for the underwater camera) switches the master and each individual effect, cycling all four qualities every 60 frames; its log records each transition. Camera suffixes `:shore` and `:close` inspect grazing reflections/shore breakers and detailed hull/foot contacts; `:foam` inspects close shoreline coverage and reflected highlights, and `:avatar` inspects wading droplets (`:avatar:run` raises horizontal speed to exercise running) (also test with `AURORA_DEMO_TOD=3` for sunset lighting); `:underwater` inspects refracted caustics and bubble lighting. `:caustics` looks down at the lagoon's bed 2 to 4 m under the water, from under it: with `AURORA_DEMO_TOD=5` (midday) the caustics must show no repeating grid, their lines broken up without a period, with faint red and blue fringes. `:glint` looks down 56 degrees at the lagoon from 12 m above it, toward the sun of `AURORA_DEMO_TOD=5` (`:glint-<heading>`: another heading, in degrees from east, 45 by default): the sun's glint on the ripples and the caustics on the bed must be scattered, never set out in rows. `:deck` looks down from 5 m at a low deck over the lagoon, its top 0.15 m above the water, so the swell's crests rise over it (#4565): a crest crossing it must show the deck under the crest's glints, never a dry disc sweeping over it with each wave; also with `AURORA_AA=3`. `:deep-lights` looks down at a floor 48 m under the water line, a warm point light just above it and a pale blue one over a slab 30 m under: the lamps light the floor around them in their own colour (seen through the water's fog, which stays), where before the fix the depth dimmed them as the sunlight and only a faint blue glow was left. `:surface` follows a horizontal swimmer; `:window` looks up through the water at a colored above-water crossbar, and `:window-grazing` inspects internal reflection at shallow angles. `:alpha` (#1678) adds three semi-transparent boxes, green under the water, yellow across its surface and magenta above it: from above (`off:shore:alpha`, `medium:shore:alpha`), the green one and the lower half of the yellow one must be refracted and fogged by the water like the ground around them, never drawn crisp over the surface, while the upper half and the magenta one look as before; from below (`:underwater:alpha`) nothing changes. `:alpha-layers` adds, with its own camera, blended layers stacked under the water, as the animated surfaces of a pond lying in region water: a blue and a yellow sheet tilted opposite ways, crossing along a line, and a red tile under both. From above (`off:alpha-layers`, `medium:alpha-layers`, also with `AURORA_AA=3` for the MSAA path), both sheets must tint the whole area they cover and the red tile must show through them, on both sides of the crossing; before the fix the first sheet drawn cut the other out along the crossing line and hid the tile. The water must still fog and refract them like the ground around. `:alpha-cross` adds, with the same camera, one faint white sheet crossing the water plane, half just under the water and half just above it: the water must keep its fog and its reflection on both sides of the crossing line. Use a dense fog to see it (`AURORA_DEMO_SKY=midday AURORA_DEMO_WATER_EEP=0.5,0.4,0.04,2,0.25,0.648,0.953,32`, without `AURORA_DEMO_TOD`; `off:alpha-cross`, `medium:alpha-cross`, also with `AURORA_AA=3`): before the fix the half under the water was a dark hole in the blue, the bed seen without any fog, cut along the sheet's edge; with `off:alpha-layers` and the same fog, the stacked sheets were such a hole too. Only demo mode reads it. The inspection view stays fixed across frames unless free camera is active; action scenarios retain their own framing. Preferences remain editable. Combine with `AURORA_DEMO_OPTIONS=graphics/3:cogs` for Preferences › Graphics › Reflections and water (Aurora water); `AURORA_AO=gtao:2` for the GTAO integration; `AURORA_PROFILE=1` for CPU/GPU timings. Capture several settled frames: shoreline and pillar foam should persist, the moving hull should leave an expanding wake, immersed avatar motion should emit bubbles, and droplets should fall back into the water. From above, submerged particles enter the refracted scene; below, they are seen directly through water fog. Switch each effect independently, change quality, and disable/enable the master switch: saved choices remain intact, physics and motion do not change. Also test MSAA 4×, SMAA, TAA, a night sky, a region crossing, and a teleport (no stale trails). Grid validation requires the human: boats, scripted objects, attachments, animated/custom avatars and region water at different heights. These effects target native region water, not arbitrary mesh pools.

Wet avatars (`:wet`, best with `AURORA_DEMO_TOD=5`): five bathers side by side stand chest deep in the lagoon for 15 s, walk up the beach for 10 s and stand on the sand, every 90 s; the camera looks at them on the beach from the sunny side. Each wears another outfit at the pelvis: none (the plain body, no material), a sealed glossy suit (PBR, roughness 0.2), a dark cloth, a white cloth and see-through fur; `:wet-close` frames the sealed suit. `:wet-lamp` stands a warm lamp on the beach between the camera and the bathers: with `AURORA_DEMO_TOD=4` (night) the bathers drying on the sand must still read as wet by the lamp, their sheen and the sealed suit's beads catching it as they catch the sun by day (before the fix only the sun and the sky lit the look, and at night it was gone). Check: what soaks water up (the cloths) comes out much darker with only a faint sheen, the white cloth grey; the plain body, which has no material, is taken as in between (darker, a light sheen, a few beads); the sealed suit darkens less, shines, and carries beads of water (domes catching the sky, drawn out into short trickles while fresh), fewer as it dries; the fur darkens with a soft sheen and no beads; the dry hair and head stay as they were; everything dries in patches, unevenly, over a minute or so, the lowest parts last; under the water line the body is wet at once, the line following the waves (scene/avatar_wet.rs). `:no-wet` (or "Wet avatars" off in Preferences › Graphics, enhanced water) draws it dry, to compare. The waders of the other water modes are wet up to where they stand. Grid validation by the human: mesh bodies and rigged clothes, worn prims (a hat dipped), a sitting avatar in a hot tub (wet up to the water on its pose), an arm dipped from a pier. The Sea page's "Wet avatars" card sets how much darker and shinier wet things get, how fast they dry, the beads, the drips, and whether others get wet; the Enhanced water card's "Water line" draws a thin bright line where the water meets a bather, moving with the waves, and round what stands in the water (the boat and the pier's posts of `:sea-boat`); to test the look without water, Debug Settings' `water_effects.wet_test_level` puts your own avatar in still water up to that share of its height (0 for none; it is a saved setting, set it back to 0 after).

Wind-driven sea (`:sea`): the camera looks from the dunes over the lagoon, and a "Sea wind (demo)" panel sets the wind's speed (0-25 m/s) and where it comes from; it shows the sea it makes (Beaufort force, roughness, swell length and height). `:sea-low` puts the camera at the waterline along the beach, for the breakers. `:sea-crash` looks at the breakwater's seaward face from the open water: as each crest of the swell arrives it crashes on the face, throwing up sheets of water fanned out from where it hit, clear at their foot and white where they tear, that rise, spread and bend out to sea, then tear apart from their rims down and fall, with fine streaked droplets torn off their rims (each stretch of the face hit its own way: harder or softer, a moment early or late; the swell in front of the face hides the spray's foot); then white water streams back down the face and a lace of foam spreads on the sea at its foot (`scene/water_crash.rs`: static prims standing through the water and steep shores of the ground, when they face the incoming swell, within 70 m); the dock's pilings throw a little too. `:sea-spray` looks low beside the dock's seaward pilings at the spray thrown up on them and off the crests round the camera (best in a gale, `AURORA_DEMO_SEA_WIND=16`): white billows lit from the sun's side, their thin wisps glowing against a low sun (`AURORA_DEMO_SUN=60,15`), with clear drops round them that catch the light; far off the drops fade to soft points, never a pepper of dark specks. Nothing goes through what stands overhead: under the house's floor (less than 0.6 m above the water) its stilts throw nothing, and under a higher deck the spray flattens against its underside. `:sea-roof` shows it side by side: four short walls in the open sea facing the swell, the first under open sky, the others under decks 3 m, 1.5 m and 0.4 m above the water (nothing thrown under that one). A wave on a gentle beach never crashes. `:sea-reef` looks down onto a reef in the open sea west of the breakwater, a mesh standing through the water whose shape is a thin wall running corner to corner across its 14 m box: the sea is calm along the wall and in its lee, and open over the rest of its box (its meshes are seen by their shape on the sea grid's shore map, `aurora-render/src/water_shore.rs`; the log says `water sea grid: baking with the shore map` a few frames after a grid is due). With `AURORA_WATER_SHORE_MAP=0` the meshes shelter as their boxes, the core of the box calm: compare the two. On the grid, check that mesh docks, rocks and hulls standing in the sea calm it where they stand and hold the crests under their decks, and that nothing pops as the camera moves.`:sea-beach` looks down onto the lagoon's beach: each wave's swash runs up the sand as one sheet (timed from where the swell meets the shoreline, not point by point) and drains back. `:sea-sweep` drives the speed itself, for recordings: calm for 10 s, up to a breeze (6 m/s) held 15 s, up to a gale (20 m/s) held 25 s, then back to calm over 25 s, every two minutes (the direction stays the panel's). Check: calm is glassy (only the region's normal maps move), the swell lengthens, rises and turns with the wind without snapping or racing, crest foam grows with the wind and its patches and streaks run along it, and near the beach the waves shorten, steepen and break in a foam line instead of fading out. With `:surface` or `:avatar` (`medium:sea:surface`), the swimmer and the waders ride the same waves, with their camera. The `:sea` modes also build a dock on pilings off the beach, a house on stilts in the lagoon and a breakwater (west of the lagoon), all static: the sea calms around the pilings and stilts and in the breakwater's lee (downwind, east with the default wind), and stays under the deck and the house's floor (sheltered water, `scene/water_shelter.rs`); the wind still ruffles sheltered water, only the swell is held back. A thin floor laid at the water (`:sea-floor` frames one) holds the sea under its top: no wave, chop or wake ripple shows through it, even in a gale. Meshes over 64 m (a sim surround) and prims over 128 m in two directions shelter nothing: their box is nothing like their shape. A physical boat (a hull, a linked cabin and a 5.5 m mast) and three physical buoys float in it: they rise, pitch and roll with the waves under them, the cabin and the mast with the hull; `:sea-boat` frames the boat and a buoy. Each rides as heavy as it is big (movement/water_ride.rs): the sea is read over its whole hull, and it answers with a natural period by its size (the buoys bob in a second or two, the boat rolls over some 3 s), so a long swell lifts and tilts it as it is while a gale's short chop (`AURORA_DEMO_SEA_PRESET=storm`) rocks the boat far less than the buoys and never flips it quickly from side to side. It is sized by its hull (the prims that reach down to the water; a sailboat's boom, sails and bowsprit stand clear of it) and turns about its waterline: as the demo's boat rolls, its hull at the water stays where it is and the mast's top swings, never the hull sideways under the mast; someone stands on the boat's deck and is drawn riding with it. A floating object eases back to flat when it leaves the water (dragged up and out, or sunk) and while it is selected in Edit, so the edit tools stay on it; it rides again, eased, once back in the water and unselected. In a gale nothing static should be swamped, and the boat should never pass through the waves it rides. Shores: waves turn to face every sloping beach and break by its steepness (spilling with broad foam on a gentle beach, plunging on a steeper one, crashing white on rocks and walls), and the swash runs up the sand and slides back: as it falls, a glossy sheet of water drains down the sand behind its front with a lace of foam dragged seaward, and the sand stays wet as far as each wave reached, drying behind it (drawn on the terrain, not the water's mesh); over flat shallows (a sandbar) the wind's waves cross lower and break white, never bulging up as a block. Shores up to about 250 m away have their waves, and nothing should pop as the camera moves. The sea modes add a small island to the lagoon (`:sea-island` frames it): the swell refracts, its crests turning to face each shore and wrapping round the island, and dims downwave of it (the island shadow). Try the wind from several sides (`AURORA_DEMO_SEA_WIND=14,0` along the beach, `14,225` oblique, `14,270` onto it): near the shore there is one sea, never the open swell crossing a second set of shore waves. `:sea-turn` turns the wind 3° a second, as the region's wind often does on the grid: the wind chop turns with it within some 20 s while the long swell keeps its way and turns over about four minutes, and nothing ever jumps (when the swell has turned enough for the sea grid to be baked again, the refraction is kept as its offset from the open sea's plane wave and the new grid fades in over 3 s). On the grid, the log's `water sea:` line gives the wind's way and the swell's. The sea modes also hollow out an inland lake east of the plaza (`:sea-lake` frames it): no ocean swell reaches it, and over its short fetch the wind raises a lake's own chop instead of the open sea's waves (`aurora_render::water_fft::LAKE`): short, steep waves some 2 to 4.5 m long, a few decimetres high and whitecapped in a gale (`AURORA_DEMO_SEA_WIND=20`), small ripples in a breeze, with wind ripples in drifting gust patches; wakes stand out more on calm water. Its shores get the lake's own waves (`Sea::main`): as the water shoals the chop lines up into a train running downwind, which breaks and runs up the downwind (east) shore as swash, wetting the sand, as high as the chop (none up the upwind shore, and no surf in a breeze); `:sea-lakeshore` looks onto that shore. `:sea-high` looks down from 150 m: the crests' foam must not alias into combs of stripes. In a gale (`AURORA_DEMO_SEA_PRESET=storm`), the far sea's shape must not shimmer or vibrate as the waves run: the water's mesh takes each wave only where its cells can show it (common.wgsl `water_fx_ocean_shape`), the light keeps every wave. (The demo's storm water by the coast is shallow, which holds its chop down: the spikes on a storm's near crests that this fixed showed on the grid's open sea, not here.) On the grid, the log writes the sea's state every 10 s (`water sea: wind … roughness … swell …`). The other water fixtures keep a 5 m/s breeze, the sea they were made under. Outside the demo, the wind is Aurora Weather's while its wind blows, else the region's at the camera, unless the Sea panel says otherwise. The wind's chop is a spectrum (`aurora_render::water_fft`): an irregular sea of many waves, with no lattice of crossing trains; whitecaps grow with the wind, a dense core on each folding crest in a torn veil. `:sea-panel` opens the Aurora Weather window on its Sea page (the window shows the Weather or the Sea page, chosen at its top) (in cards as the Weather page's: "Sea now", the sea drawn now seen from the side, moving, with its Beaufort force, swell and chop in words, and the height limit as a dashed amber line; Wind: Waves from, Sea state, Wind from; Preset, and Save as; Shape: style, swell, chop, fetch, crests; Foam and spray; Limits: the height limit, Extreme waves); with `AURORA_DEMO_SEA_PRESET=storm` (or `calm`, `breeze`, `swell`, `stylized`; any `:sea` mode takes it, the window open or not) the panel sets the sea itself, that preset chosen, and the demo's wind panel no longer applies. The other water runs reset the Sea panel to its defaults (the demo keeps its settings from one run to the next). Check: each preset changes the sea at once (eased over a few seconds), Stylized brings back the clean crossing waves, a lower Height limit in the Sea panel flattens a storm (and with Limits › Extreme waves on, the sliders go far past nature's), and a saved preset comes back with its name.

`:sea-mirror` looks low over the open sea, across the swell at the lagoon's island (22 m high there, so it stands well over the waves): with "Water reflections" on (Preferences › Graphics › Reflections and water) each wave reflects along its own slope (env.wgsl `water_mirror`), from Medium water quality up: at `low:` the reflection is the flat one, moved a few pixels by the slope, as before. The island's reflection must be broken up by the waves: the faces turned to the camera show the sky, the backs of the crests the water's own colour, never the whole island standing across them as on a flat sea. With `AURORA_DEMO_SEA_WIND=0` it is whole again, right under the island. Along the screen's sides the reflections go on to the edge. In `:sea-boat` and `:sea-crash`, nothing of the boat, the posts or the walls may show on the waves far behind them.

`:sea-kelp` looks along a bed of kelp on the lagoon's floor from under the water: 25 flexible blades some 4.7 m down, half with the wind sensitivity at 0 (the Legacy Viewer's default). Under the water a flexible prim takes the water's motion instead of the air's wind (`scene/flexible.rs` `FlexiWater`): the swell's surge, back and forth under each crest and trough, fading with the depth as the swell's orbital motion does (all the way to the bed in the shallows), with a little buoyancy so the blades stand up rather than droop; all of them sway, whatever their wind sensitivity. Compare with `AURORA_FLEXI_WATER=0`: the blades droop and stand still (no wind) or lean with the air's wind. On the grid, check kelp, seaweed and hair under the water, and a flexible prim half out of the water (its part above keeps the air's wind).

With `AURORA_DEMO_WATER_SHADERS=1`, an offline viewer loads common/spectrum, scene object/environment, water simulation, swept-wake and caustics WGSL from the source checkout the viewer was built in (the one `cargo run` started it from, else the first checkout above the executable; never the working directory's) when pipelines are created, and names it in the log (`demo water shaders: WGSL from …`); an executable outside its checkout keeps the baked shaders. Restart the demo after editing shaders, or reload them in place with `AURORA_SHADER_RELOAD` (development builds, in the rendering table); no build is needed for each visual comparison. This switch is ignored without `AURORA_DEMO`; normal viewers and final acceptance runs use baked shaders. Missing source files fall back to the baked version.

Water contact checks: foam must have continuous torn edges without a regular dotted pore pattern, including close views and low quality. Static terrain must not acquire object-contact foam. Walking/running and surface swimming must leave a visible short wake and modest bow spray even with a pose without foot downstrokes. Individual shallow downstrokes add droplets; deeply submerged bodies/limbs create no spray through the surface. Only the head releases air while immersed and moving/entering, at most one packet every 1.25 seconds: two small bubbles at low quality, three at medium, four at high/ultra. The water underside must show the exterior crossbar and sky through a wave-distorted window, with submerged-scene reflection toward grazing angles. Moving a target farther along the same ray after its exit into air must not add underwater fog. Idle avatars emit none. Ripples can remain active with spray and bubbles disabled; switching particle effects must not change displacement. The GPU packs particle emitters separately from particle-free events and honours the shared particle budget.

Water performance A/B (2026-10-19): compare `AURORA_DEMO_WATER=off:shore`
with `medium:shore`, then `off:underwater` with `medium:underwater`, in the
same optimized Dev executable. Both modes use quality 1 and identical
individual-effect choices; only the master changes, with base water retained.
Set `AURORA_DEMO=1`, `AURORA_GRAPHICS_PRESET=high`, `AURORA_AO=gtao:2`,
`AURORA_AA=6`, `AURORA_WINDOW_SIZE=1920,1080`, `AURORA_NOVSYNC=1`,
`AURORA_PRESENT_MODE=immediate`, `AURORA_FPS_LIMIT=500` and `AURORA_PROFILE=1`.
Clear other demo switches. Exit through a unique `AURORA_CAPTURE` with
`AURORA_CAPTURE_EXIT=1`, `AURORA_CAPTURE_FRAMES=12000`; use the automated
window title/border. Run order: shore A/B, underwater B/A; shore B/A,
underwater A/B; shore A/B, underwater B/A. Select one-second profile summaries
at 12-22 s after the first startup log and take each run's median, then the
median of its three repetitions. Animated actors use elapsed time; end-of-run
captures occur at different elapsed times and illustrate the views rather
than serving as timing samples.

RTX 3090 (Vulkan, NVIDIA 617.42), i9-12900K, High/SMAA/GTAO High:

| View | GPU off/on (ms) | FPS off/on | Paired GPU delta range (ms) |
|---|---|---|---|
| Shore | 2.705 / 3.200 | 344.15 / 298.95 | +0.40 to +0.77 |
| Underwater | 3.100 / 3.870 | 303.80 / 251.35 | +0.09 to +0.81 |

Twelve runs supply 119 selected intervals; normalized profile settings differ
only in the master, with zero warnings/errors/panics. The 500 FPS ceiling is
not reached by a selected interval, but pacing is still configured. Real
Windows `Process.TotalProcessorTime` counters sampled around 12-22 s in
repeats 2/3, normalized by mean logged FPS, give approximate total CPU cost
across all threads: shore 4.20/5.55 ms per frame and underwater 4.05/5.32 ms
off/on. This cumulative parallel CPU time cannot be added to GPU time.
`.scratch/water-ab-20261018/results.json` contains the protocol, binary SHA256,
source revision, per-run values and paired deltas; `comparison.csv` and
`runs.csv` accompany raw samples/logs/captures. Both camera pairs were inspected.
Shared-desktop load and animated-scene variation remain visible in the ranges;
this small local scene is not a prediction for a busy grid region or another
water quality. No production code or human grid session changed.

Underwater camera immersion (2026-10-18): the existing absorption control
(Preferences > Graphics, depth colour and underwater
haze) now enables
RGB extinction, EEP-coloured scattering and progressive depth lighting while
the camera is submerged. Emissive/fullbright sources lose their warm wavelengths
along the view path, without receiving a second sunlight-depth attenuation.
Enter/leave near the surface, look at objects at several distances, swim deeper,
look up through the exterior window, then test a night/custom EEP water/sky.
Repeat at Low quality, with absorption disabled, and with the master disabled;
above-water lighting and sky must remain unchanged. No new pass, texture, GPU
readback or simulation allocation. The inexpensive medium model is identical
across qualities; existing surface, reflection and particle detail still scale.

Offline checks: full `scripts/check.ps1` green (3,530 passed, zero failures,
26 ignored). The actual production-WGSL GPU test samples air-boundary clipping,
RGB attenuation, deeper paths, zero path/density, near-surface fade, night
scattering and Legacy scalar transmission when disabled/above water. Six
source-shader previews inspected without warning/error/panic: reference fog,
enhanced underwater, upward window, midnight, Low and adjacent surface MSAA.
At 1440 x 900 High/SMAA/GTAO High, reference/enhanced underwater intervals both
sustain 60 FPS, GPU 1.98/1.94 ms and water 0.211/0.202 ms. Shared desktop load
and animated geometry/waves vary; these samples do not establish a speedup.
Plain water inspection cameras now remain fixed across normal camera updates;
free camera and animation-action framing are retained. `:underwater-deep` uses
a lower lagoon view above its seabed, `:no-absorption` compares the previous
scalar fog at the same camera position. Human grid acceptance remains pending.

Wave crossings: `high:waterline-crest` places the offline camera 5 cm above
native water under a moving crest; `high:waterline-trough` places it 5 cm below
native water in an exposed trough. These inspection views choose a nearby
crest/trough each frame and disable interactions to isolate macro waves.
These waterline views omit the moving hull so it cannot obscure the interface.
The frame-900 demo log records camera and sampled surface heights. The crest
must show underwater fog across all exposed seabed pixels, including below the
near-clipped surface; the trough must show the ordinary above-water view.
Also check `low:waterline-crest`, `high:waterline-crest:no-waves` and
`off:waterline-crest`, ordinary underwater/window/surface views, and MSAA/TAA.
Camera immersion uses the shore-damped inverted Gerstner surface and the
current GPU wake height near the waterline. Outside the possible wake crossing
band, classification needs no field fetch; its small fog-boundary adjustment
fades away by 38 cm of separation. Coloured attenuation now follows metres
travelled in water, with no camera-depth fade under shallow crests. The physical
water plane and swimming controls stay unchanged. Full `scripts/check.ps1`:
3,531 passed, zero failures, 26 ignored. Reference/optimized underwater samples
at 1440 x 900 High/SMAA/GTAO High: median GPU 2.22/2.44 ms and water
0.161/0.214 ms across the last three intervals; shared desktop load and moving
geometry vary, so these are observations rather than an isolated cost estimate.
Human grid check: slowly cross crests and troughs with the camera while
floating/swimming, then disable waves/master and repeat.

Near-plane crossings: `high:waterline-split:no-waves` holds the eye 1 cm above
flat water with a horizontal view; the near rectangle crosses the interface.
The exposed lower strip must use the same water/refraction as the rest of the
surface, rather than showing a clear unfiltered seabed. `high:waterline-split`
follows the same crossing on waves; append `-under` to `waterline-split` to
inspect the inverse crossing from 1 cm below the surface. Inspect SMAA, TAA,
MSAA, Low, disabled absorption and master-off variants. Fully emerged/deep
views must retain correct coverage and opaque-object occlusion.

The geometric revision replaces the procedural near-plane patch with the
actual displaced mesh. Hardware depth clamping retains its real perspective
and coverage through the near plane. Adapters without depth-clip control use
a portable pipeline only near water: the vertex shader retains real XY/W,
and the fragment shader restores the actual clamped depth for occlusion.
Append `:portable-depth` to any water demo to force this fallback at device
creation; it has no effect outside demo mode. The demo log identifies the
selected path. A separate single-sample depth target selects the closest real
interface before water shading. Its monotonic view-distance depth preserves
ordering even for two surfaces before the normal near plane. This prevents
distant top faces from overwriting a nearby underside; the ordinary scene
depth stays intact for submerged blended objects. The prepass runs only with
displaced waves/interactions and reuses the existing indirect water draws.
At 1440 x 900 its target is about 4.9 MiB. This interface prepass adds no scene
colour render, copy or readback; GPU Water timing includes it. The exterior
capture described below has its own reduced colour/depth target.

The interface side comes from its actual geometric tangent. Transmission and
reflection use known submerged segments without clipping them a second time
to a fictitious flat surface. Coloured attenuation depends on water distance,
including millimetre-deep camera positions. Surface/underwater paths share
the same extinction model; source water fog is removed before applying the
new path once. Immersed opaque endpoints retain their partial water path
even with the eye just above the local surface; all-air rays remain clear.
This avoids unfiltered holes at the analytic/triangulated wave boundary and
keeps attenuation continuous at the exact waterline. Submerged sunlight
attenuation depends on object depth, and
the classic lighting model stays stable when the camera crosses the surface.
Fullbright/emissive sources retain their own emission. Sky and EEP parameters
are unchanged. Existing absorption/Fresnel/master controls remain independent.

The production vertex/fragment GPU test renders both sides, fully clear/deep
cameras, roll and front/behind opaque depths on native and portable paths at
1x/4x MSAA. The real interface depth shader also renders overlapping sheets
in both draw orders, before and beyond the near plane, retaining the closest
sheet. Production fog tests cover actual interface segments, air clipping,
RGB extinction, eye positions 1 mm above/below the surface, partial entry
from air, entirely dry rays, zero path/density, disabled absorption, night,
crests/troughs and GPU wake entry. Full `scripts/check.ps1`: 3,532 passed,
zero failures, 26 ignored; formatting and Clippy clean. Eight baked native
captures cover flat/wavy crossings, portable Low/MSAA, TAA underside, upward
window, adjacent surface, deep water and disabled master/absorption; all exit
0 without warnings/errors/panics. High/SMAA/GTAO High at 1440 x 900 stays at
60 FPS. The deep-view last-three water medians before/after nearest-interface
selection are 0.269/0.273 ms; total GPU medians are both 1.89 ms. Shared-desktop
spikes and moving geometry vary, so these observations do not isolate cost.
Human grid acceptance: reproduce the screenshot at the waterline, tilt/roll
the camera and move slowly through crests/troughs, then check the upward
window and deeper underwater view. No clear unfiltered strip should open
below the near-clipped water surface.

Exterior optics: `high:optics-60:no-waves` fixes the camera, animation time and
four coloured air reference panels. The old main-screen-only refraction loses
three panels at this angle because they are outside the main frustum. Append
`:screen-only` to reproduce that baseline in the same binary, or `:air-quarter`
to compare quarter-resolution exterior capture with High's half resolution.
`optics-<degrees>` accepts upward pitches from 0 to 89 degrees; inspect 20, 45,
60 and 89, omit `no-waves` for the same frozen wave phase, and append `:near-eye`
for an eye 1.5 cm below the flat region plane. All these tokens are demo-only.
The existing `:no-fresnel` token also disables the auxiliary capture and keeps
the baseline transparent material. Main camera FOV, sky and EEP are unchanged.

At 60 degrees upward the flat interface should transmit most of the exterior;
at grazing angles, total internal reflection of the submerged scene is
expected. The production GPU dielectric probe checks that distinction rather
than weakening reflections arbitrarily. Inspect panel/shoreline continuity,
wave distortion and the waterline variants above, including Low/MSAA and
portable depth. The auxiliary view uses quarter/three-eighths/half/three-quarters
linear resolution at Low/Medium/High/Ultra, only while an underwater exterior
window can be visible. It captures opaque/masked air geometry with stored
depth, reuses reflection draw candidates and existing pipelines, and does not
rerender shadows or GTAO. High's extra colour/depth target is about 3.7 MiB at
1440 x 900; GPU Water timing includes the capture. Transparent exterior layers
and single-depth disocclusions remain approximate. Use identical frozen
`optics-*` views for timing comparisons, then validate the moving ordinary
`window`, `underwater`, `surface` and waterline views.

Verification (2026-10-18): full `scripts/check.ps1` green, 3,536 passed, zero
failures, 26 ignored; the separately run GPU culling comparison also passes
with distinct reflection/exterior frusta. Production GPU tests distinguish
total internal reflection at grazing angles from strong upward transmission;
the capture-camera test aligns the central interface exit with its refracted
axis at 45/60/89 degrees. Baked fixed-camera images recover all four air panels
where screen-only loses red/green completely. Final RTX 3090/Vulkan at
1440 x 900 High/SMAA/GTAO High, last-five-interval medians for
screen-only/half/quarter exterior are Water 0.151/0.155/0.128 ms and total GPU
1.16/1.08/1.17 ms, all at the 60 FPS cap. CPU parameter work is
0.10/0.09/0.10 ms. Shared desktop load varies; these local simple-scene
observations do not establish a general speedup or a busy-grid cost.

### Received inventory filing

`AURORA_DEMO_INVENTORY=received-filing` exercises new direct deliveries, an offline delivery, an intact folder and an accepted scripted gift below their sender/owner legacy names. `aurora-received-filing` shows the same fixture in Aurora's wide inventory. Both use the real filing state machine and synthetic inventory acknowledgements; at frame 700 the Received tree expands for capture. `aurora-received-unread` and `aurora-received-unread-compact` leave the Received tab unopened to show the combined red badge in the sidebar and compact tabs. Use `AURORA_CAPTURE_FRAMES=900`. Preferences › Inventory (`AURORA_DEMO_OPTIONS=inventory`) shows the OFF-by-default switch with the shared experimental icon; there is no warning paragraph below it. No grid access or old-inventory classification. On the grid, the human checks enabled/disabled direct and object-owner deliveries, offline retrieval, rejection, folder contents, and Marketplace purchases above the sender folders. Check another gift from the same sender raises the red badge after opening Received, that type destinations never override sender filing, and that empty sender folders move to Trash (MarketPlace and nonempty/unloaded folders stay).

Received items are the last group of Preferences › Inventory; Aurora's water is on Graphics › Reflections and water (`AURORA_DEMO_OPTIONS=graphics/3:cogs`).

Unread state is account-specific and survives reconnecting, restarting and clearing the inventory cache. On first use, existing history establishes a baseline without a red total. Check that reading Received and reconnecting shows no red badge, a new offline gift counts once, and an unread gift stays unread after restart. Automated regressions use real isolated state files and fresh inventory models, including old creation dates, late folder metadata, arrivals during initialization and a read before disk loading completes.

### Anti-spam validation (#678)

`AURORA_DEMO_ANTI_SPAM=1` opens Preferences > Protections and enables the disabled-by-default protection for this demo run. At frame 700 it injects 15 script prompts, 15 scripted inventory offers, 15 teleport offers, 65 sounds and 65 sound preloads. Capture after frame 900. Modes `off` and `global` disable protection or combine the categories. Mode `text` sets the event allowance to 2, newline allowance to 5 and includes own objects: four own scripted gifts admit two notifications, then a six-LF object chat and a six-LF resident IM are suppressed. It lists three IM blocks (own gift owner, chat object and resident), told in one notice with their count. Use both `--language en` and `--language fr` and compare `AURORA_DEMO_OPTIONS=protections` without this fixture for the normal disabled state.

Mode `burst` (`world::anti_spam::burst_window`) sets the event allowance to 2. At frame 700 twelve objects say three lines each in nearby chat, as a rezzer's temporary prims flood it: their first two lines each pass, then one notice reads "12 sources blocked by the anti-spam for this session (Nearby chat)", a single line whose count grows while the blocks come. 15 s later, past the 10 s window, Nova Example floods alone: a second notice names her. Preferences > Protections lists the thirteen blocked sources, each with Unblock.

With protection enabled, ten prompts/offers of each source and sixty sounds/preloads pass; the next event blocks that source/category for the session. The blocks of one burst share one nearby-chat notice ("5 sources blocked by the anti-spam…", with the categories), edited in place as they come. Preferences lists five blocked pairs. The two sound queues stay independent. In global mode the sound and preload counts combine. Reset clears all counters/blocks; Unblock removes one listed source/category. Changing a setting clears the session counters and blocks. Existing accepted notifications stay available. Typing, saved text IMs, self/nil sources, known own objects (unless included), collision sounds and sound-stop commands are exempt. The object and its owner are both checked for sounds, preventing rotation of object UUIDs from bypassing the owner limit. A bounded source table falls back to a shared overflow counter at 8,192 active pairs rather than allocating without limit; reset also clears that fallback.

Nearby chat has its own event queue. The single-message limit defaults to 70 LF characters (5–1,000 in Preferences), following checkNewlineFlood; the first line and visual wrapping do not count, so exactly 70 LF passes and 71 blocks. This check also covers saved text IMs, independently of their rate exemption. Both chat and IM newline floods create a persistent IM block, as in the Legacy Viewer; later chat checks consult it too. With own objects excluded, chat newline checks aggregate by owner; with them included they use the speaking source. System/self text, group invitations and IMs from known own objects retain the reference exemptions. Script/debug and internal bridge traffic keep their existing routing.

Human validation: enable the protection, exercise ordinary inventory/teleport offers and script dialogs, and confirm they still work. Repeated deliveries from one test source must stop at the threshold while another source still works. Set 2 events / 30 seconds and Include my own objects, then run four llGiveInventory calls from one owned cube: two notifications and sounds pass, the third blocks, and later offers stay suppressed. TASK_INVENTORY_OFFERED carries the owner UUID, not the object UUID: multiple cubes owned by the same resident share this counter. Deliberate improvement over the Legacy Viewer's blanket self exemption: Include my own objects also applies to our scripted gifts, without counting self text. Test per-source unblock, reset, the own-object switch and sound stopping. Test a five-LF nearby message with a limit of 5 (passes), then six LF (suppressed and source blocked); its next short message stays hidden until unblock/reset. IM tests require another resident or their object because known own object IMs are exempt. Repeat with protection off and at the default 70/71 boundary. Grid validation is performed by the human in a controlled setup; no credentials or grid connection are used by automated tests. Incoming inventory/teleport offers use the common IM queue, as in process_improved_im; suppressed offers are dropped without automatic acceptance, decline or inventory mutation. Sound changes carried by full object updates respect existing sound blocks without counting unchanged loop snapshots as new sound events.

## Fuzzing

`fuzz/` feeds arbitrary bytes to the readers of data that any resident or
simulator controls, the way the viewer calls them: JPEG2000 textures
(`j2k`), the same decoded by OpenJPEG alone behind the viewer's checks
(`openjpeg`: `j2k` reaches OpenJPEG only with what pnj2k refuses),
mesh assets and their sections (`mesh`), animations (`anim`), LLSD
in its three encodings and XML-RPC replies (`llsd`), GLTF materials and
their per-face overrides (`material`), UDP packets with the object and
terrain messages (`packet`), compressed object updates and texture
animations (`object`), texture entries, extra parameters and particle
systems (`prim`), prim shapes from their quantized parameters (`volume`),
sculpt maps of any size (`sculpt`), terrain and wind patches (`terrain`),
sounds (`sound`), notecards, task inventories, gestures, wearables and
avatar base meshes (`misc`), and what a local editor sends to the external
script editor sync and the chat of the scripts it follows (`editor`). A reader must return an error for any input:
a panic, an input that runs for more than 10 s or an allocation of more
than 1 GB is a bug. The seeds are valid inputs made by our own encoders (or
shipped assets), never content of the grid cache.

`fuzz/` is its own Cargo workspace: the viewer's builds and `check.ps1` do
not compile it. It has no `Cargo.lock` of its own: copy the viewer's first,
so that every shared crate is fuzzed at its shipped version (cargo only adds
`libfuzzer-sys` and drops what `fuzz/` does not use). On this PC (stable
Rust, Windows), `fuzz-local` mutates the seeds without coverage feedback:

```powershell
Copy-Item Cargo.lock fuzz/Cargo.lock
cargo run --release --manifest-path fuzz/Cargo.toml --bin fuzz-local -- all --seconds 60
cargo run --release --manifest-path fuzz/Cargo.toml --bin fuzz-local -- mesh --seconds 300 --seed 7
cargo run --release --manifest-path fuzz/Cargo.toml --bin fuzz-local -- --replay mesh fuzz/artifacts/mesh/crash-…
cargo test --release --manifest-path fuzz/Cargo.toml --lib   # every target reads its seeds
```

A finding goes to `fuzz/artifacts/<target>/` with a `.txt` note (panic
message and location, or the refused allocation); the run ends with code 1.
Fix the reader, add a unit test with the minimized input as bytes, and
replay the file. `--timeout` and `--max-alloc-mb` change the limits.

The Fuzz workflow (`.github/workflows/fuzz.yml`) runs the coverage-guided
version every night on Linux: libFuzzer through `cargo fuzz` on nightly
Rust, with AddressSanitizer, 10 minutes per target (`workflow_dispatch`
takes another duration). `cargo fuzz` instruments the Rust only: the
workflow builds the C of the crates (OpenJPEG) with clang and
`-fsanitize=address,fuzzer-no-link`, so that AddressSanitizer sees its
memory errors and its branches guide the mutations. The corpus each target
grows is kept from one run to the next; a failing input is uploaded as the
job's artifact. Locally on Linux:
`CC=clang CFLAGS=-fsanitize=address,fuzzer-no-link cargo +nightly fuzz run -O openjpeg --features libfuzzer`.
Pull requests that change `fuzz/` only check that every target reads its
seeds.

### Lost inventory recovery

`AURORA_DEMO_INVENTORY=lost` opens Lost And Found with three synthetic originals:
a null-parent orphan, a simulator return using the categorization sentinel, and
an item with a missing parent. A dangling folder and its child exercise startup
hierarchy repair. The normal background orphan request receives a synthetic reply;
all filing uses the production model and reliable-move planner. Capture at frame
900. Originals keep their UUIDs and permissions; recovery does not attach them.
Check ordinary `AURORA_DEMO_INVENTORY=1` and the existing attachment regressions
alongside it. Online validation is done by the human: check returned objects,
startup orphan retrieval and ordinary script attachments remaining in Objects or
their original folder. No credentials or grid actions are automated.

`AURORA_DEMO_BUILD=link,0,0` selects two synthetic prims with different owner
availability in ObjectUpdate, receives their full selection properties and
links them with the last selected as root. `link-ready,0,0` stops before
linking, for manual Ctrl+L and button checks. `link-denied,0,0` leaves one prim
without Modify and attempts the same link: the refusal dialog must appear and
both prims stay separate. Capture at frame 720 or later. These use no grid
assets.

### Large PBR material imports (#4211)

Run `cargo test --workspace material_` for document, file and folder admission
regressions. For a local glTF/GLB with more than 1 GiB of decoded material maps,
set `AURORA_DEMO_IMPORT_FILE` to its absolute path, then run
`cargo test --workspace large_material_fixture_passes_the_ordinary_file_import -- --ignored --nocapture`.
The test reports the material count, decoded bytes and loading time without
connecting or uploading. In demo, combine that path with
`AURORA_DEMO_IMPORTS=type-material`; all material rows should load and be checked
for upload automatically, with the total cost covering the checked materials.
Drag the queue column's edge to reveal complete names (220 to 440 points;
below half way it folds to a rail of thumbnails); its width is saved.
Double-click the edge to reset it. Shrinking the window fits the columns
without discarding the preferred queue width.
The human checks the same document in the online PBR importer and confirms
the ordinary price/permission dialog before uploading.
