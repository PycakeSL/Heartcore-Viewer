# Privacy

The people who make Heartcore Viewer receive nothing from it. It has no
statistics, no crash or bug report and no advertising, and Heartcore has no
server.

This page says what the viewer sends to others because Second Life or
something you open needs it, and what it keeps on your computer.

## What it sends to Linden Lab

To log in and to be in Second Life, like any viewer:

- your user name, a hash of your password (never the password itself), and the
  code of your authenticator app if your account uses one;
- the viewer's name and version, your system's version, and hashes of your
  network card's address and of your disk's serial number, which Linden Lab
  uses for its bans;
- everything you do in Second Life: chat, messages, movements, purchases,
  uploads, and your voice when you turn your microphone on;
- the statistics Linden Lab asks of every viewer, every five minutes: frame
  rate, memory, network, processor, graphics card and its driver.

The search, the map, the destinations, the marketplace and the profiles are
Linden Lab's too.
[Its privacy policy](https://www.lindenlab.com/privacy) applies to all of this.

## What it asks of others

Each of these sees your IP address, as any website does:

- **Parcel music and media on objects**: the address the owner of the land or
  the object chose. By default nothing plays before you ask.
- **Links in private and group messages**: a picture or the thumbnail of a
  video shows under the links to well-known sites (YouTube, Imgur and others),
  so that site is asked for it. Any other site waits for your click. Preferences › Chat turns the
  previews off.
- **Web pages** you open in the viewer's browser follow their own rules, and
  may leave cookies there.
- **GitHub**, at each start: the list of Heartcore's versions, to tell you when
  a newer one is out. It sees which version you have; nothing is downloaded or
  installed. Preferences › Language and links turns this off.
- **GitHub**, once: the web and media support, after the viewer has asked you.
- **The drand time network** (`api.drand.sh` and `drand.cloudflare.com`), only
  if you use Time lock: the real time when you open its window, lock something
  or a lock is due, and the public key of a lock's date once that date has come.
  For a lock with a random date, the keys of its possible moments, each once
  it has passed, until one fits. It learns those dates. The text, its name and
  the lock are never sent.

## What other residents and their objects can see

- RLVa is always on in Heartcore. The objects you own can ask it what the RLVa
  protocol provides, such as its version, the clothing layers and attachment
  points you wear, your active group, and the folders under `#RLV` in your
  inventory; they can also restrict what you do. A relay you wear passes on
  the commands of other people's objects.
- Scripts can read the language you chose, unless you turn off "Language
  visible to scripts" (Preferences › Privacy).
- The scripting bridge is an attachment the viewer makes in your inventory and
  wears for you. It talks to your own viewer only.

## What it keeps on your computer

| What | Where |
|---|---|
| Settings, contact sets, conversations | `%APPDATA%\Heartcore\HeartcoreViewer` |
| Cache (encrypted), logs, crash reports, web and media support | `%LOCALAPPDATA%\Heartcore\HeartcoreViewer` |
| Second copies of your time locks (encrypted) and their list, with the names you gave them | `config\locks` in the settings folder |
| The password of each account that logged in, as a hash, until "Forget password" in Manage accounts removes it | Windows Credential Manager |
| The secret half of your keyholder card, only if you make one, and what reads your own keyholders' answers, only if you ask one | Windows Credential Manager |

The conversations are plain text files: anyone who uses your Windows account
can read them. A crash report stays on your computer; read it before you send
it to someone.

Preferences › Language and links › "Remove Heartcore from this computer"
deletes what Windows keeps for it (passwords, link handler, keyholder card) and
lists the folders to delete.

## Questions

[Open an issue](https://github.com/PycakeSL/Heartcore-Viewer/issues). Issues
are public: leave out anything private.
