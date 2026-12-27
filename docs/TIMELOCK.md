# Time lock: specification

Status: **all of it is built**; the tests by hand of section 14 are left.
Written on 26 December 2026.

Time lock turns a text into a locked file that nobody can open before a date:
not its author, not someone who edits the viewer, not the makers of Heartcore.
Three things can open the file, and any one of them is enough:

| Way | When | Always there? |
|---|---|---|
| **The date** | when the chosen date has passed | yes |
| **The safety unlock** | after about 24 hours of computer work, or longer if chosen | yes |
| **The keyholder** | when a person you chose agrees | only if you add one |

Part 1 says how it behaves. Part 2 says how it is built.

---

# Part 1: how it behaves

## 1. Words

- **Lock**: a text and its rules, saved as one file, `<name>.heartlock`.
- **Lock** (the action): encrypting. It is not hashing: a hash cannot be turned
  back into text.
- **Time network**: a public service that publishes a new key every 3 seconds.
  The key of a future moment does not exist until that moment.
- **Unlocker**: a small separate program that opens locks without the viewer.
- **Keyholder**: someone who can let you open a lock early.

## 2. Making a lock

Menu: **Me › Time lock**, tab **New lock**.

1. **Text**: up to 64 KB, about 10,000 words.
2. **Name** (optional): what the list shows. It is *not* secret, and the window
   says so.
3. **Opens in**: 10 minutes, 1 hour, 1 day, 1 week, 30 days, 90 days, 1 year,
   or a date and time of your own.
   - Shortest: 1 minute. Longest: 365 days.
   - Shown in your own time and in Second Life time.
   - **Random date** (optional): the lock opens at a secret moment up to that
     date, see section 6.
4. **Safety unlock**: 24 hours (the default and the shortest), 48 hours,
   72 hours, 1 week, 2 weeks or 30 days.
   - Chosen when locking. It cannot be changed afterwards.
   - The window says what it means: "Someone determined can open this after
     about 24 hours of computing, whatever the date."
5. **Keyholder** (optional, off by default): see section 5.
6. **Lock…** opens a summary: the date, the safety unlock, the keyholder and the
   warnings of section 8. One box must be ticked: "I do not need this in an
   emergency, or I have another way."
7. The file is saved where you choose. The viewer keeps a second copy of the
   locked file in its own folder.
8. The lock is calculated twice and opened once with its own keys, to find a
   mistake of the computer. Only after that, and after both copies are written and
   read back, is the text cleared. The text cannot be changed meanwhile.

If the text went through the clipboard, the clipboard is emptied (on Windows) and a
line says to delete it where it was copied from and in Windows' clipboard history,
which no program can be sure to clean. An opened text that is copied stays out of
that history.

There is no undo. A **Try it with 1 minute** button makes a test lock first.

Locking needs the internet, to know the real time. The computer's own clock is
never trusted: if it is wrong by more than 2 minutes the window says so and uses
the network's time.

## 3. Opening a lock at its date

Tab **My locks** lists each lock with its name, date, countdown and state:
*Waiting*, *Any time now* (a random date), *Ready*, *Opened* or *File missing*.

- A notification says when a lock is ready. Nothing opens by itself.
- **Open** fetches the key, opens the file and shows the text, with **Copy** and
  **Save as text**.
- The locked file stays until you delete it. Opening it again works.
- **Add a file…** adds a lock made on another computer or by someone else.
- **Show in folder**, **Save another copy** and **Remove from the list** do what
  they say. Removing looks at your own file, then asks: it deletes the viewer's
  copy, and says so in other words when that is the last one it can find.
- Of the viewer's copy and your own file, a damaged one never wins: the whole one
  is used, the viewer's copy is repaired from yours, and a file added again only
  replaces a copy that is not whole. A line says when your own is gone or damaged.

Opening needs the internet once, for the key. The viewer fetches it by itself
when the date has come, checks it and keeps it in its list: from then on the lock
opens without the internet, and would even if the time network closed one day.
Without the internet and without a kept key, the lock says so and stays *Ready*.
A key only exists once the date has come, so there is nothing to keep earlier.

## 4. The safety unlock

For an emergency, or if the time network ever disappears.

- It is in the **Unlocker**, `heartcore-unlock.exe`, in the same zip as the
  viewer. It needs no login, no internet and no graphics card.
- You give it the file and press **Start**. It works on a puzzle whose steps
  can only be done one after the other, so more computers do not help.
- It shows the progress and an estimate for this computer.
- **Pause and resume** at any time. The progress is saved every minute and
  survives a restart. It can be moved to another computer.
- The save before the last one is kept too, and a shorter one never takes the
  place of a longer one. When neither can be read, the Unlocker says so and asks:
  it never starts from zero by itself, and never deletes what it could not read.
- **After a restart** (an update, a power cut), Windows opens the Unlocker again
  when you sign in, and it goes on by itself. Pausing or closing it cancels that.
  On Mac and Linux, open the file again and press **Go on**.
- It uses one processor core at low priority, keeps the computer awake while it
  works, and pauses on battery unless told otherwise.
- If the date passes while it works, it offers to open the file by the date.
- The Unlocker also opens files by the date and with a keyholder's answer.

**About 24 hours** means 24 hours on a fast home computer. A slower one takes
longer: an old laptop could take two or three times as long. The window measures
this computer for half a second and says what the choice means on it, before
locking and in the summary.

## 5. The keyholder (optional)

A keyholder can let you open a lock early. They cannot delay the date or stop the
safety unlock, and can only read your text if they get the locked file: do not send
it to them if they should not.

**Once, to become one.** The keyholder opens the tab **Keyholder** and presses
**Make my card**, then **Copy my card**. The card is one line of text, made for
sharing. The secret half stays in their computer's password store. Until they save
its backup file, a warning stays on the page: a computer that breaks takes the
secret with it. The backup is read back before the warning goes.

**When locking.** You paste their card. The window shows its check number, 12
digits (for example `1234 5678 9012`), that you can compare with the keyholder by
voice or message, to be sure the card is theirs. Making another card with the
same number takes about a trillion tries, days of work for a good computer. Nobody
can add, change or remove a keyholder after locking.

**To ask.** In *My locks*, **Ask the keyholder** copies a request to send them.
It holds the lock's number and date, not the text and not its name.

**To agree.** The keyholder pastes the request. Their viewer shows the lock's
real opening date and two buttons, **Release** and **Close**. Release copies an
answer to send back. You paste it, and the file opens.

- An answer opens that one lock only, and only on the computer that asked: it is
  encrypted to it. Someone who reads the conversation and has a copy of the lock can
  do nothing with it. The viewer and the Unlocker of one computer share what reads
  the answers, in its password store.
- The viewer never sends any of this by itself: you send the lines, by IM or any
  other way.
- A keyholder who loses their secret, or never answers, changes nothing: the
  date and the safety unlock still work.

You can name yourself keyholder with a second card. That is a back door you
chose, and the summary says so when the card is your own.

## 6. The random date (optional)

You choose the latest date as usual, and turn on **Random date**. The lock then
opens at a random moment between **Not before**, which you choose too, and that
date.

- *Not before* is a part of the time: from none of it to three quarters, half
  when you do not change it. A 10-day lock at half opens between day 5 and day
  10, and never in the first minute.
- The viewer picks one of up to 366 moments, spread evenly over that time, with
  the system's random numbers, and forgets it. For a day-long range they are 4
  minutes apart, for a year about a day.
- **Nobody can see which one it is**: not you, not someone who edits the viewer
  or reads the file, not your keyholder. The file only says "between … and …".
- While the viewer runs, it tries the key of each moment that has passed, and
  the notification says when one fits. The next start tries those it missed.
- **Open** can be pressed any time after *Not before*: it opens, or says that the
  moment has not come yet. The Unlocker does the same.
- The latest date always opens it. The safety unlock and the keyholder work as
  usual; the keyholder sees the latest date.
- There must be 2 minutes or more between the two ends.

## 7. What it does and does not stop

| Someone tries to… | Result |
|---|---|
| change the computer's clock | nothing: the clock is not used to open |
| edit the viewer, or write their own | nothing: the key does not exist yet |
| edit the date in the file | the file still needs the key of the real date; a changed file is reported |
| find the moment of a random date in the file | nothing: it is not there, and the encryption does not tell which key it needs |
| run a fake time server | refused: every key is checked against the network's signature |
| ask the makers of Heartcore | they have no key and no way to make one |
| copy the file to other computers | the same waiting everywhere |
| read the messages with the keyholder, with a copy of the lock | nothing: only the computer that asked can read the answer |
| put a damaged or made-up file in the lock's place | the whole copy stays, and the window says so |
| start the safety unlock on the first day | **works, by design**, after its hours of computing |
| use special hardware for the safety unlock | **much faster**: for a puzzle of the same kind, a special chip took about 2 months where a home computer took 3.5 years, some 20 times less |
| keep a copy of the text before locking | **cannot be stopped** |
| make a lock longer than a year with an edited viewer | **cannot be stopped**; it only affects their own lock |
| bribe the time network | needs more than half of its independent operators |

Said plainly: **the real strength of a lock is the shorter of its date and its
safety unlock.** A 1-year lock with a 24-hour safety unlock holds for a year
against giving in, and for about a day against someone determined. Choose a
longer safety unlock for a stronger lock.

## 8. Safety rules

These are part of the feature, not options.

1. Every lock has a safety unlock. The viewer cannot make one without it.
2. The summary warns: never lock the only way out of something physical, a
   medical or emergency contact, or the only copy of something you cannot lose.
   Anything that holds a person needs a release that depends on no computer.
3. A lock never opens later than the date it shows because of Heartcore: no
   update, account or server of ours is involved.
4. Files of every published version stay readable by later versions.
5. RLVa, scripts, chat commands and the scripting bridge cannot make, read,
   extend, release or list locks. No RLVa restriction blocks the Time lock window
   or the Unlocker.
6. A lost file is a lost text. The window says so, and the viewer's second copy
   helps. "Remove Heartcore from this computer" names the locks that are waiting.

## 9. Privacy

- The text, its name and the lock never leave the computer unless you send the
  file yourself.
- The time network's servers see an IP address and which moment's key is asked
  for. The request carries nothing about you, the lock or Second Life. A key is
  never asked for before its time.
- While it runs, the viewer asks for the key of each lock once its date has come.
  For a random date, it asks for the key of each possible moment, once it has
  passed, until one fits.
- The text is never written to the logs, the crash reports, the settings or the
  chat history. The field has no autosave.
- [PRIVACY.md](../PRIVACY.md) says the same.

---

# Part 2: how it is built

## 10. The three ways, in cryptography

Each lock has a random 32-byte **file key**. The text is encrypted with it once
(AES-256-GCM). The file key is then wrapped separately for each way.

**Date.** Timelock encryption (`tlock`) to a round of the drand network
*quicknet*:

| | |
|---|---|
| Chain hash | `52db9ba70e0cc0f6eaf7803dd07447a1f5477735fd3f661792ba94600c84e971` |
| Scheme | `bls-unchained-g1-rfc9380` |
| Period, first round | 3 seconds, Unix time 1692803367 |
| Round for a date `t` | `ceil((t - 1692803367) / 3) + 1`, never before `t` |

A random 16-byte seed is encrypted to the round; HKDF-SHA256 of the seed wraps
the file key. The chain's public key is built into the program.

**Random date.** The same, to one round picked at random among the evenly
spaced ones the file lists. The encryption is anonymous (Boneh and Franklin's):
without the key of a round, nobody can tell which round it was made for. With the
key, a check inside the encrypted seed says whether it fits.

**Safety.** The time-lock puzzle of Rivest, Shamir and Wagner:

- `N = p × q`, 1984 bits from two random 992-bit primes made for this lock;
  `a` is random;
  `b = a^(2^T) mod N`; HKDF-SHA256 of `b` wraps the file key.
- The maker computes `b` at once through `p` and `q`, then erases them. Anyone
  else has to square `T` times in a row.
- `T` = hours × 3600 × the **reference speed**, 1,700,000 squarings a second, one
  constant of format version 1: 24 hours is about 147 billion. It is never
  measured on the maker's computer: a slow laptop would make weak locks. A Ryzen 9
  5900X does 1.62 to 1.66 million a second, so a little over 24 hours. For scale,
  the solver of MIT's 1999 puzzle did about 720,000.
- The solver is the hand-written assembly of AWS-LC, the fastest found for a home
  processor. The newest processors have instructions (AVX-512 IFMA) that special
  code could use to finish perhaps 3 to 4 times earlier; the Unlocker does not
  have that code. A longer safety unlock is the answer for whoever minds.
- The work runs modulo `N × c` with a 64-bit prime `c`, 2048 bits in all, the size
  the assembly is made for: the part modulo `c` can be
  verified at once, so each saved step is checked and a memory error costs a
  minute, not a day.

**Keyholder.** X25519 with a one-time key, then HKDF-SHA256 and AES-256-GCM. The
lock's number and date are authenticated with it, so the keyholder sees the real
ones. The request also carries a public key of the computer that asks; the answer
is the file key encrypted to it the same way, with a new one-time key and names of
its own. Both lines are base32 with a checksum. A keyholder who has a copy of the
lock can read it with their secret: that is what a keyholder is.

## 11. The file

UTF-8 text holding one JSON object, at most 1 MB; binary values are base64.

| Field | Content |
|---|---|
| `format`, `version` | `heartlock`, `1`, or `2` with a random date |
| `id` | 16 random bytes |
| `name` | optional, readable by anyone |
| `created`, `opens` | Unix time, UTC |
| `date` | chain hash, round, encrypted seed, wrapped file key; for a random date also `random`: its first round and the rounds between two moments |
| `safety` | hours, `T` (`steps`), `N` (`n`), `a` (`start`), `c` (`check`), wrapped file key |
| `keyholder` | absent, or: card fingerprint, one-time public key, wrapped file key |
| `text` | encrypted text, tag |
| `sum` | SHA-256 of the rest: finds accidental damage |

- Each key encrypts one thing only and is never used again, so no nonce is stored.
- The timestamp is there twice: readable in `opens`, and again inside the
  encrypted text. They are compared when the file opens.
- Every readable field is authenticated with the text, so a change is reported.
- The text is padded to 256 bytes, 1 KB, 4 KB, 16 KB or 64 KB before
  encryption, so the size does not tell the length of a password.
- In a lock with a random date, `opens` and the round are the latest ones. The
  reader tries the key of each moment that has passed, 8 at a time. Version 2
  makes an older program refuse the file with a clear message, where it would
  have waited for the last moment.
- The reader treats the file as hostile: sizes and numbers are bounded before
  use, and an unknown version is refused with a clear message.

## 12. The time network

- Servers: `api.drand.sh`, `api2.drand.sh`, `api3.drand.sh`,
  `drand.cloudflare.com`. All are asked for the current time together; the newest
  answer with a valid signature wins. One is enough.
- Answers are checked against the built-in public key. A server can refuse to
  answer; it cannot lie about a key or give a time in the future.
- Ordinary time servers (NTP) are not used: this does their work, and cannot be
  faked.
- A computer whose date is far off cannot make a secure connection at all. It opens
  nothing earlier; the message about a network that does not answer names the clock.
- HTTPS, through the viewer's proxy settings, a 10-second limit, and no name of
  the viewer in the request.
- Risk: the network could be replaced within a year, as its earlier *fastnet*
  was by *quicknet*. The safety unlock is the answer to that, which is another
  reason it is always there.

## 13. Where the code goes

| Part | Place |
|---|---|
| Format, date, puzzle, keyholder, network | `crates/aurora-timelock` |
| The Unlocker, `heartcore-unlock.exe` | `crates/aurora-unlock`, a small window that does not need Vulkan |
| The viewer's window | `ui/timelock.rs`, `ui/timelock/looks.rs`, `app/timelock.rs` |
| The list and the second copies | `%APPDATA%\Heartcore\HeartcoreViewer\config\locks\` |
| The keyholder's secret, and what reads the answers | the system's password store |

- New library: `blst` (Apache-2.0), the pairing curve of the time network. The
  `tlock` crate (0.0.10) is not used: it stops the program on a wrong key and cuts
  zero bytes off the end of a text. Its method is written again in `beacon.rs`,
  and tests open files that crate made. AES, HKDF, X25519 and the big numbers come
  from AWS-LC, which the viewer already has for its connections.
- Texts and keys are wiped from memory after use, as far as Windows and the
  interface library allow; the text field's undo history is cleared.
- Nothing runs on the frame: the network and the encryption are off the main
  thread. Without the window open, the viewer only compares dates, and fetches a
  lock's key when its date, or a moment of its random date, has passed.
- Both windows show the same parts: a picture and the date in large on top, then
  one card for each choice or each way to open; a bar shows the time that has
  passed, and lights the part where a random date can open.
- Interface texts through `tr!`, in English, French and Japanese.
- `scripts/package.ps1` adds the Unlocker; `scripts/release.ps1` checks it like
  the viewer.

## 14. Tests

By program:

- the published drand test values, and a file made by the official `tle` tool's
  method, open correctly;
- a file does not open with the key of the round before its date;
- a wrong, damaged or fake key is refused; so is each changed field;
- a file changed on purpose (an earlier date, the parts of a lock that is open, a
  shorter safety unlock, another keyholder) opens nothing earlier;
- a wrong bit in a puzzle, its answer or its steps is found before the text is
  cleared;
- small puzzles (a few seconds) solve to the maker's result; stopping, resuming
  and a deliberately damaged progress file all end right;
- the keyholder's request, answer, wrong answer and an answer for another lock or
  another computer;
- 365 days is accepted and one second more is refused;
- a random date opens with the key of its moment and no other, two locks with
  different moments read the same, every moment can be picked, and a range that
  makes no sense is refused;
- the text never appears in the logs, crash reports or settings;
- random and oversized files never crash the reader.

By hand, before it is published:

1. A 1-minute and a 1-hour lock open at their time and not before.
2. The computer's clock moved a day ahead: the lock stays closed.
3. A lock opens on another computer with the Unlocker alone.
4. A complete 24-hour safety unlock, with a pause and a restart of the computer.
5. A keyholder on another computer releases a lock.
6. A random date within 10 minutes: the notification comes by itself between
   the two times, and *Open* says "not yet" before it.

## 15. Steps

| Step | What |
|---|---|
| **1** | locking, the date, the list, the safety unlock and the Unlocker, the keyholder |
| **2** | the random date |

It is published when the tests by hand pass. Step 1 started with the two risky
parts alone, and both hold: a real 1-minute lock was refused before its time and
opened after it, by the real network; and the puzzle runs at the speed section 10
gives.

## 16. Left out, and why

- **A secret code maker** (a password locked without anyone seeing it) and **a
  lock made for someone else.** Thought of, and not wanted.
- **Time spent in the viewer** as a condition. An edited viewer can lie about it,
  so it would be weaker than a date.
- **Adding time to a lock.** An old copy of the file would still open on the old
  date.
- **A keyholder who must agree even after the date.** If they vanish, the text is
  lost; the date must always be enough.
- **A safety unlock shorter than 24 hours, or none.** Too weak, or too dangerous.
- **A server of our own.** We could then open the locks, and they would die with
  it.
- **Sending locks through Second Life by the viewer.** Nothing of Heartcore's own
  goes into what Second Life stores.
- **Pictures and other files.** Text only; the format can grow.

## 17. References

- drand, timelock encryption: <https://docs.drand.love/docs/timelock-encryption/>
- The `tlock` paper: <https://eprint.iacr.org/2023/189>
- `tlock` for Rust: <https://docs.rs/crate/tlock/0.0.10>
- MIT's time-lock puzzle of 1999 and its solution: <https://en.wikipedia.org/wiki/LCS35>,
  <https://people.csail.mit.edu/rivest/pubs/Riv19f.pdf>
