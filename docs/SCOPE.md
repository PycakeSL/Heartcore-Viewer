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
| **RLVa** | everything Aurora ported from Firestorm, always on, silent in the chat, with its own entry in the main menu |
| **Picture** | ray tracing, FSR (with its frame generation), global illumination, reflections, shadows, LOD fading, volumetric clouds, water, PBR, environments (EEP) |
| **Speed** | GPU culling, texture memory management, impostors, frame limiter |
| **Everyday Second Life** | chat, IM, groups, people, radar, contact sets, voice, inventory, outfits, appearance and shape, hover height, AO, gestures, notecards, search, places, map and mini-map, teleport history, parcels and region, media and parcel music, photos, profiles, money, marketplace listings |
| **Building** | the build window with all its modes, mesh and texture upload, materials, script editor, object export |
| **Camera** | normal camera, the four views, mouselook, one compact camera and movement controls window |

## Heartcore's own

- **Time lock** (Me › Time lock, [TIMELOCK.md](TIMELOCK.md)): a text in a file
  nobody can open before its date, or before a random one, with a safety
  unlock and an optional keyholder. It is separate from RLVa on purpose: no script makes, reads or
  releases a lock, and no restriction blocks its window. A small second program,
  the Unlocker, opens locks without the viewer. Not wanted: a secret code maker,
  locking for someone else, a condition of time spent in the viewer.
- **Notice of a new version** (Preferences › Language and links, on): at each
  start it asks GitHub which versions of Heartcore are published, and a card
  opens the download page when there is a newer one. Not wanted: downloading or
  installing it from the viewer, and an update that blocks the login.

## Removed from Aurora

Nothing below comes back without the human's word, and a merge from Aurora
drops its changes to them.

| Feature | Note |
|---|---|
| Second camera window | the main camera and its presets stay |
| Controllers, 3D mouse and flycam | moving the avatar and the camera with a gamepad, a joystick or a SpaceMouse; the photo window's free camera, driven by the keys and the mouse, stays |
| Director | the camera track, scenes and recording tools |
| Aurora Weather | its rain, snow, fog, thunder, debris and northern lights; region environments (EEP) stay, and so do the waves and the wind on the sea (Sea window). Its shaders and passes are gone from `aurora-render` too |
| Snow on the login screen | Aurora's, all December; the sky, its stars and its ridgelines stay |
| Night sky settings: star hour, place, star and Milky Way brightness | the real sky is the one of Paris, its hour from the region's sun, as bright as before; the choice between it and the Legacy Viewer's random stars stays |
| Environments saved for parcels | an environment applied to oneself stays until the user changes it, as in Firestorm |
| Parcel filtering | the objects of every parcel in view are drawn, as in Firestorm; derender still hides what is not wanted |
| Planet curvature | the world is drawn flat, as in Firestorm; the bloom and the motion blur stay |
| Stochastic transparency | the order of transparent surfaces is Standard or Exact |
| Floating objects that rock with the waves | a boat or a buoy is drawn where the region says, as in Firestorm; Enhanced water effects stay |
| Actions of clicks on name plates | a click on a name plate is a click on its avatar, and the right-click menu has them all, as in Firestorm |
| Name tags shown briefly | the name tags are on or off, each of one's own, the friends' and the others' |
| MMO-style mouse buttons, and walking with both buttons held on the world | holding both buttons on one's own avatar walks, as in Firestorm |
| Combat aids in mouselook | Firestorm's option too, off by default there: the name of who one aims at and arrows toward the others |
| The mouselook crosshair | nothing is drawn in the middle of the screen in mouselook, as with Firestorm's ShowCrosshairs off |
| The choice of the mouselook camera's place | it always stays between one's own eyes and follows them |
| The choice of the mouse pointer | its shapes, colours and size, and those of the hand over an object to touch: the system's own pointer, the hand and the action cursors stay |
| The fades of the parcel music, and unmuting after a teleport | the music always fades (3 seconds in, 2 out) when the station changes; a teleport never turns a muted sound back on |
| The hologram of the objects being moved | in the build tools; the hologram that shows where a new object, or "Place on surface", would go stays |
| The toolbar buttons for each type of import | textures, sounds, animations, materials, meshes, local files, the advanced import and its options: the Import button opens the import window (Ctrl+U), and Build › Import lists them |
| Photos sent to the profile or by e-mail | the photo window saves to the disk or to the inventory; the profiles' Feed tab stays |
| Quick sort of the contact sets | friends are put in sets from the set's panel, by dragging, or from a resident's menu |
| Login cards breaking into fragments | the chosen card still moves to the middle with the progress in it, and the others fade out |
| VR view | the headset renderer and its settings |
| Stream title window | parcel music stays, with its title in the music controls |
| Address bar | the place's name stays in the status bar, whose menu has a field to teleport by region name or link |
| Portals | landmarks and teleports stay |
| Vehicle instruments and menu | vehicles themselves work as in any viewer |
| IK Edit and poser | animations, AO and pose stands stay |
| Avatar studio | the ordinary appearance and shape windows stay |
| LiveMesh (Blender and Maya) | mesh upload stays |
| Dual-panel inventory | the ordinary inventory stays |
| Folder tabs of the inventory | with the windows dragged out of them; All, Recent, Worn and the other lists stay, and a folder still opens in a new window |
| Quick Library window (Ctrl+Space) | the Library folder of the inventory stays |
| Compass and "Face nearest avatar" | |
| Movement enhancer, swimming, water walk | walking, running and flying are the server's, as in Firestorm |
| Instant movement | the drawn avatar no longer runs ahead of the simulator; it moves as in Firestorm |
| Aurora's foot placement and dynamic ground sit | feet stand as in Firestorm; "Automatic" for the on-ground height went with their solver, its slider stays |
| Mesh optimization test bar | the optimizations stay |
| Aurora's gradients | Heartcore's own goes from red to black, everywhere a brand gradient is drawn |
| RLVa's switch, and its "restricted" lines in the chat | RLVa cannot be turned off; a refused action simply does not happen |
| The "Remember password" switch | the password is always remembered once a login works, as a hash in the system's credential store; a refused login keeps it, and "Forget password" in Manage accounts removes it |
| Focus, Move and Create entries of the Build menu | they are modes of the build window |
| The "Just for fun" page | the hidden cat, jelly name tags, click counter, contactless payment card |
| Automatic outfit pictures | the portrait taken by itself, the batch and the paid HD picture; a picture can still be given to an outfit |
| Outfit showcase | the large second gallery; the gallery of tiles and the list stay |
| Outfit files | an outfit's list exported to or imported from JSON; saved outfits, and the appearance XML export, stay |
| Rule-builder inventory search | the chips, the saved searches and "Find similar"; the search field and the Filters window stay |
| 360° photo | the photo window's 360° format, the toolbar button and the texture preview's 360° view |
| Photo viewfinder | the photo window stays, with its Light section and full-frame view; the camera presets are Firestorm's again |
| Photo filters, world filters and LUTs | |
| Photo quality | the switch that raised every graphics setting while the photo window was open, with its warning and its guard after a crash; a photo is drawn with your own graphics settings, as in Firestorm |
| Composition guides of the photo window | the lines over the preview (thirds, golden, diagonals, centre); the window opens with its depth of field off and the aperture at f/22, so a photo is sharp until you ask for the blur |
| Photo reel | the photos are in their folder, and the window lists the latest |
| "Look at camera", "Turn to camera" and the photo's isolation | |
| Message of the day | the grid's line in the chat after the login, and the Contents entry that repeated it |
| GIF picker | link previews stay |
| 3D sound for headphones and reverb | world sounds are panned between the ears, as in Firestorm; the Doppler shift, and sounds muffled behind walls (on by default), stay |
| Other grids (OpenSim, Hypergrid, the grid manager) | Second Life and its beta grid, Aditi, stay; with the avatar baking, region settings, currencies and suitcase only the other grids have. An account saved for one of them is kept in the file, not shown |
| Developer toolbox | with its debug drawings and copied diagnostics; "Show transparency" stays |
| Admin tools | Request Admin Status (Ctrl+Alt+G) and the Admin menus: they are for Linden Lab's staff; an estate's owner and managers keep Region / Estate, and a teleport sent by the staff still arrives |
| Debug traces of the scene and of worn objects | `AURORA_STILL_CHECK`, `AURORA_SYNC_CHECK`, `AURORA_SYNC_SLOW`, `AURORA_WORN_TRACE`, `AURORA_OBJECT_MOTION_TRACE` and the reports of the light probes' walk; `AURORA_PROFILE` stays |
| Mini AO window | the AO's toolbar panel and its full window stay |
| Far terrain | the land drawn past the draw distance, its light objects and its Saved regions window; past the draw distance there is fog, as in Firestorm. |
| Commands typed in the chat bar | teleport, draw distance, dice… : menus and shortcuts do them |
| Chat bubbles over the heads and above objects | the chat stays in its window and above the chat bar |
| Contact set markers | the shapes over the heads of a set's members; the set's colours on the name plates stay |
| Hover tips | the information box about the object, the resident or the land under the pointer, with its shortcut (Ctrl+Shift+T), its menu and its tab in Preferences; a right click says the same |
| Pie menu | the list menu stays |
| Menu editor | the padlock of the right-click menus, their hidden shelf, groups and notecards; the menus keep their order |
| "Bumps, pushes & hits" | with its nearby chat lines and its report to scripts |
| Group title by region | the Group titles window stays: every title in one list, one click to wear it |
| Region tracker | with the world map's Track region button |
| Money tracker | the payment cards, the notices and the L$ at the balance stay |
| Performance window | its graph, the resource monitor (threads, memory, network, disk…), the target frame rate (Autotune) that lowered the draw distance and the avatars by itself, and the traffic indicator of the top bar; the frame rate stays in the top bar, with the graphics presets under the pointer and in its right click |
| Windows outside the viewer | a window dragged or sent out of the viewer's into one of the system |
| Separate windows for landmarks and places | with their setting; a place profile opens in Places |
| The skin folder | theme.json, layout.json and icons read from a folder; the interface colours are chosen in Appearance |
| Choosing the buttons of the window title bars | every button is shown; the title bar's right-click menu keeps the window's actions |
| Conversations at startup | Conversations never opens by itself; the mini-map keeps its switch |
| The traffic and the names of the parcel's rights in the top bar | the rights stay as icons, each with its tooltip |
| The favourites' row under the top bar and their button in the dock | the favourites are the button of the place island, with its menu |
| The second style of each window | Firestorm's version of the windows Aurora had redrawn (bars, inventory, chat lines, notifications, profiles, groups, search, places, land, region, map, build, controls…) and the Preferences › Aurora page that chose; the other settings of that page moved to the pages they belong to |
| Reset button of the window titles | "Reset window" is in the title bar's right-click menu |
| Conversations and Contacts in windows of their own | no Detach in a menu, and an entry dragged out of the list goes back to its place; everything stays in the Conversations window, where the entries still drag to another place |
| "Windows stop at the screen edges" | windows slide partly off the left, right and bottom, as in Firestorm |
| Game Controls | the mapping of a gamepad's buttons and sticks sent to the scripts (GameControlData) |
| Guided object replacement | the build window's step-by-step swap of an object for another |
| Build window layouts | taking a section or the transform block out into its own window, "Organize options…" and the layouts saved in notecards; every tool and option stays, in the default order, and Shift+click still shows two sections |
| Three mouselook settings | mouselook is always available (RLVa can forbid it), our avatar always shows in it, and nothing on screen says how to leave |
| Camera position, focus point, "Custom" and "Follow body part" | the exact offsets in Preferences and their window (the Position button of the Controls window); the four views stay, with the Ctrl and Shift wheel |
| Camera settings, now one behaviour | the camera comes back behind the avatar once it moves and after a teleport inside the region, and the mouse wheel always zooms |
| Channel selector of the nearby chat | "/5 text" says it on channel 5, as before |
| Recent emojis under the chat fields | the row, its arrow and its two settings; the emoji button opens the picker, which keeps its favourites |
| Small rows for the lines no person sent | objects' lines, their messages and the viewer's notices look like the others, count as unread and ask for attention |
| Conversations as bubbles, in a window of tabs | the messages grouped by sender |
| Compact chat, one row per message | the messages grouped by sender are the only look |
| Chat settings, now one behaviour | the time of every message always shows; the chat bar is always on screen, and Enter in the world always types in it; the chat lines stand above it; the Contacts tab always shows; a conversation opens in the Conversations window, in the order they came, under the resident's display name, flashes while it is unread, without a glow, and keeps a tick until it is read; messages received offline do not open the window; the button back to the latest messages always shows; a script's error is never said again on a chat channel; seven points stand between two toasts; an IM is not announced before it is sent |
| Chat Service history | the grid's copy of the private messages, fetched at login and merged with the ones kept here, and its archive; the conversations read the transcripts on this computer, like the group chats |
| Reopening conversations at login | nothing opens by itself; a conversation opens with its first message or from Contacts, with its lines of before |
| The large Controls window | its tabs, view buttons, saved positions and views, object view, mouselook and reset buttons, and the free camera's collisions; the compact window is the only one, for the camera and for the movement |
| Film recording | the Director's recorder, its sound and the ffmpeg download |
| Badge of the Aurora team | the list of its avatars; Linden Lab's tag stays, it tells real employees from the others |
| The stars and the shine around Linden Lab's staff | on their name tag and over their profile; the "Linden Lab" tag after their name stays |
| The customizable interface | only the buttons of the bottom toolbar are added, removed and dragged; the top bar and its islands are fixed, and the side bars, blocks, separators, drawers and floating blocks, the names, icons and shortcuts given to buttons, the ready-made and saved interfaces, their notecards and the "modular interface" notice are gone |
| Floating import bar | Import (Ctrl+U) opens the import window |
| "Give calling card" | the menu entry that gave ours; the cards others offer still arrive, and Become friends is just above |
| Place of the online / offline pop-ups | they always stand at the top right, under the bell; the switch that shows them stays |
| Opacity sliders | windows, bars, menus, chat lines, name tags and the mini-map keep the see-through look they always had; "Disable glass" makes everything solid |
| Your own language file (.ftl) | every language of the list stays |
| Other ways to show avatars that load | the grid, the particle cloud and the bar under the name, as before |
| Extras of the restart alert (shakes, announcement on a channel) | the alert, its countdown and its sound |
| Colors for the icons of inventory folders | the usual icons |
| Pathfinding lists ("Show in region objects", "Show in characters") | the pathfinding line of an object in the build window |
| Backup of the media streams to a file | the saved streams of the music controls |
| My Linden Home (World menu) | Show owned land |
| Contents menu (L$ market data, script library, browser entry) | Inventory and Gestures, in Me; the browser opens with a web link, or from its toolbar button |
| Grid status (Help menu and toolbar) | the window that listed the outages of Second Life, and its flashing button; the status page is on the web |
| Server release notes (Help menu) | the web page about the version of the region's server |
| Report abuse and the lines of key hints in the Help menu | a right click on the resident or the object reports it, and so does the optional toolbar button; the keys are in Preferences › Shortcuts, the version in About |
| Preferences in the RLVa menu, Quick preferences in the Advanced menu | Preferences › RLVa; the optional toolbar button of the Quick preferences window |
| Three RLVa chat settings | out-of-character lines are filtered like any other, filtered chat never shows as "...", and others always see that we type while our chat is redirected |
| "Replace only unlocked attachments" (RLVa) | always on: wearing an object on a point keeps the locked ones there |
| "Enable the experimental command set" (RLVa) | always on: a script can use every command Heartcore knows |
| "Allow environment locks" (RLVa) | always on: a script may lock the sky and the light |
| "Allow temporary RLV attachments" (RLVa) | always on: a temporary attachment controls like any other; the experience rating and the blocked experiences stay choices |
| "Allow inventory gifts to #RLV" (RLVa) | always on: a folder given for `#RLV` goes there once accepted |
| "Answer RLVa queries in private messages", "Share restriction lists without asking again" (RLVa) | always on: `@version`, `@list` and `@except` sent in a private message are answered, without a question |
| "Wear shared objects without point names", "Name shared attachments when worn" (RLVa) | the first is always on: what a script puts on from `#RLV` is worn even when its name gives no attachment point; the second only served when it was off |
| Particle editor (Build menu) | the particles of others and those of a script show as before; a script makes them with `llParticleSystem` |
| WebSocket sync of the script editor (Preferences › Build) | "External editor…" in the script editor still opens a script in another program and takes back each save |
| Landmarks and skies as toolbar buttons | Favorites and Places for the landmarks, "Personal lighting" and the inventory for the skies; a saved button of this kind leaves the toolbar |
| Movelock options: locking by sitting on the ground, and the indicator over the world | Movelock always holds through the bridge; its toolbar button shows its state and what keeps the bridge from working, and turning Movelock off and on again repairs the bridge |
| "View as" in About Land and Region / Estate | Both windows always show the parcel and the region with your own rights |
| Extra graphics settings: colored sky ambient, reflection precision, direct display, smooth detail changes, fading of objects, the mesh optimization, adaptive texture loading, scenery textures first, avatars from the cache | the viewer decides: detail changes and objects fade, heavy meshes are lightened from afar, the texture loading adapts by itself and avatars come from the cache |
| Extra avatar settings: the distance in the name tags and the names colored by it, full plates for friends only, the sign before "is typing"; the names, lines and own target of the look-at targets | name tags look as before; "Look-at targets" shows the others' targets with their complete name; not sending your own target is still in Preferences › Privacy |
| Extra chat settings: the duration asked at each snooze, the moderators' two text styles, emotes grouped with messages, the unread count in the window title, blocked residents' chat folded or greyed, whose payment opens a conversation | a snooze lasts the time of Preferences › Chat, moderators are in bold when highlighted, an emote stands alone, blocked residents' chat never shows, a friend who pays you opens their conversation |
| Extra layout settings: the clock's seconds and 12 / 24 hours, the highlight and the background of floating texts, the width of the place bar, the last view on the loading screens, bringing the window back after a display change | the clock shows its seconds in the 12 or 24 hours of Windows, floating texts are drawn plain and fade with the distance, the place bar fills its room, the last view shows blurred while loading, the window always comes back |
| Switches of the voice indicators | the waves over the heads, the dot of the name tags and the mark of a conversation in a call always show |
| Quickjump, Double-click on the ground and Quiet photos in the menus | they repeated Preferences; the settings stay there, and Quickjump keeps its toolbar button |
| RLVa self-test | the test of development builds that wore its own objects on the grid and wrote a report, with its menu entry; the automatic tests of the RLVa rules stay |
| Region console of estate managers | the estate and region tools of Region / Estate |
| Rendering types (switches that stop drawing the water, the sky, the avatars…) | "Hide particles" in World › Show more, and derender |
| Rendering features (the whole interface not drawn, Ctrl+Alt+F1) | "Show user interface" (Alt+Shift+U) and immersive mode, in Me |
| Mouselook, Reset camera, Hide name tags and Save photo to disk in the World menu, Graphics preferences in Advanced | the wheel, M and Esc; Preferences; their optional toolbar buttons |
| Avatar welcome pack (the page of ready-made avatars) | the outfit a new account wears at its first login |
| Contact set extras | the badge of a set, the size of its members' name tags and its own automatic replies; a set keeps its name, colour, members, online notices, order and section of Conversations, and the usual automatic replies go to everyone |
| Other hover heights for sitting and crouching | one height, set by hand or automatic, whatever the posture |
| Follow window | its distance slider and "Teleport if stuck"; Follow stays 2 m behind the resident and stops when something blocks the way, and Stop following is in the same menu |
| Windows that stuck together | with Alt while moving, and at an edge while resizing, a window met the next one and moved with it; every window now moves and resizes alone |
| Name tags that grew under the mouse | a tag keeps the size its distance gives it, and still grows as the camera comes closer; under the pointer it only lights up a little |
| The quality card under the frame rate | it opened when the mouse rested on the number; a right click on the number has the same choices |
| Conversation thumbnails' settings | the thumbnails always show, in a column under the notifications' button, flash for a new message and list in a "+N" square the ones that do not fit |
| Toolbar buttons that did nothing yet | Flickr, Primfeed, Discord, Phototools' camera |
| Aurora's updater, crash and bug reports, news feed | they belong to Aurora; the crash window stays, on this computer only, and Heartcore's own notice of a new version installs nothing |
| NVIDIA DLSS | with its Ray Reconstruction, frame generation, Reflex, the installer in Preferences and the setup scripts; FSR and its frame generation stay for every card, MetalFX on a Mac |

## Its own things on the grid

- **The scripting bridge** (`world/bridge/*.lsl`) is Heartcore's: Movelock and
  the read-only services, without Aurora's movement motors and posing consent.
- **Its folder is `#Heartcore`.** What Aurora left in `#Aurora` is never moved,
  renamed or deleted: the resident may still use that viewer. The AO there is
  copied once, as links; the favorite wearables are used where they are.

## Left as Aurora has it

- **The web and media plugins** are the ones Aurora built, at a pinned size
  and SHA-256, downloaded once and after a question. On Windows they come from
  Heartcore's own releases, which hold an unmodified copy. Linux and macOS
  still read Aurora's: they need a copy before a Heartcore is published for
  them.

## Under discussion

Present today, and not needed by everyone. The human decides.

| Feature | Why it could go |
|---|---|
| Avatar cache tools | rarely opened |

Offered for removal in December 2026 and kept: gaming mode, link previews, the destination guide,
Omnifilter, Markdown notecards, the zoom of each HUD, L$ received and spent,
Marketplace listings, favorite wearables, the sound and animation explorers,
the 3D object stage of Inspect and Area Search, the small chat extras ("(You)",
brackets around system messages, `:` for `/me`, closing `((` brackets),
Phototools, bloom and motion blur, the synchronized animations, the automatic
hover height, the globe of the world map, immersive mode, quick preferences,
the auto-replace of typing errors, the import from the Legacy Viewer, the Sea
window and the water's switches, wet avatars, the sectors of the world map, the
video options of the chat, keyword alerts, the colors of the interface, the
fonts of the PC, the AO's preview, the tiles of Inspect and Area Search, the
views of the inventory, the animation speed, the OBJ and glTF export, the extras
of the uploads, the crash reports, the LSL preprocessor, the conversation log,
the color marks of the avatars, the beacons, the muffled sounds, and the choice
of each interface sound with the L$ threshold of the payment sounds.
