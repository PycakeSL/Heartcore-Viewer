# What Heartcore is, and what it is not

Heartcore Viewer is a small Second Life viewer built around RLVa. It is a
modified version of [Aurora Viewer](https://github.com/Aurora-Viewer/Aurora-Viewer),
taken at its commit `2ed2a4243` of 24 December 2026, and it follows
[Firestorm](https://www.firestormviewer.org) for features and RLVa.

This page is the list the rules of [AGENTS.md](../AGENTS.md) refer to
(section 2). A change that adds or removes a feature updates it.

## Kept on purpose

| Area | What |
|---|---|
| **RLVa** | everything Aurora ported from Firestorm, on by default, with its own menu |
| **Picture** | ray tracing, DLSS, global illumination, reflections, shadows, LOD fading, volumetric clouds, water, PBR, environments (EEP) |
| **Speed** | GPU culling, texture memory management, auto-tune, impostors, frame limiter |
| **Everyday Second Life** | chat, IM, groups, people, radar, contact sets, voice, inventory, outfits, appearance and shape, hover height, AO, gestures, notecards, search, places, map and mini-map, teleport history, parcels and region, media and parcel music, photos, profiles, money, marketplace listings |
| **Building** | the build window with all its modes, mesh and texture upload, materials, script editor, object export |
| **Camera** | normal camera, presets, mouselook, flycam and joystick, one camera controls window |

## Removed from Aurora

Nothing below comes back without the human's word, and a merge from Aurora
drops its changes to them.

| Feature | Note |
|---|---|
| Second camera window | the main camera, its presets and the flycam stay |
| Director | the camera track, scenes and recording tools |
| Aurora Weather | its rain, snow, wind, thunder and debris; region environments (EEP) stay |
| VR view | the headset renderer and its settings |
| Stream title window | parcel music stays, with its title in the music controls |
| Address bar | the place's name stays in the status bar; teleport by the map, search and links |
| Portals | landmarks and teleports stay |
| Vehicle instruments and menu | vehicles themselves work as in any viewer |
| IK Edit and poser | animations, AO and pose stands stay |
| Avatar studio | the ordinary appearance and shape windows stay |
| LiveMesh (Blender and Maya) | mesh upload stays |
| Dual-panel inventory | the ordinary inventory stays |
| Quick Library window (Ctrl+Space) | the Library folder of the inventory stays |
| Compass and "Face nearest avatar" | |
| Movement enhancer, swimming, water walk | walking, running and flying are the server's, as in Firestorm |
| Focus, Move and Create entries of the Build menu | they are modes of the build window |
| The hidden cat, jelly name tags, click counter | jokes |
| Toolbar buttons that did nothing yet | Flickr, Primfeed, Discord, Phototools |
| Aurora's update check, crash and bug reports, news feed | they belong to Aurora |

## Under discussion

Present today, and not needed by everyone. The human decides.

| Feature | Why it could go |
|---|---|
| Gaming mode | pauses the picture while a game runs |
| 360° photos, photo filters | the plain snapshot is enough for many |
| GIF picker, link previews | contact outside services |
| Money tracker | |
| Immersive mode, immersive sound | |
| Interface editor | the toolbar can be arranged without it |
| Destination guide, avatar welcome pack | Second Life web pages |
| Developer toolbox | useful to debug Heartcore itself |
