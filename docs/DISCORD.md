# Discord Rich Presence

The desktop app can show Flare in the person's Discord status: "Animating in Flare", with a
line saying what the editor is doing. It is on by default and can be turned off in
Preferences > General.

## What is sent

Only this, and only to the Discord app running on the same computer:

| Field | Value |
| --- | --- |
| Details | `Animating in Flare` |
| State | one of `Drawing` (a drawing tool is in hand), `Editing the timeline` (any other tool), `Idle` (the movie is playing) |
| Start time | when Flare started, as seconds since the Unix epoch |
| Picture | the asset key `flare`, from the Discord application |
| Process | the id of the Flare process, which Discord uses to know the app is open |

Nothing else leaves the computer through this feature. No project name, file path, user name,
document content, layer or symbol name, or text the person typed is ever part of it. The test
`the_activity_carries_only_fixed_words_never_a_path_a_name_or_a_user` in
`crates/services/flare-platform/src/presence/tests.rs` holds the activity to these fixed words.

## How it works

`flare-platform`'s `presence` module speaks Discord's local IPC protocol: a Unix socket
(`discord-ipc-0` to `-9` in `$XDG_RUNTIME_DIR`, `$TMPDIR`, `$TMP`, `$TEMP` or `/tmp`, and the
Flatpak and Snap subfolders), or the named pipe `\\.\pipe\discord-ipc-N` on Windows. The
connection runs on a thread of its own: the app never waits for Discord.

- The status changes at most once every 15 seconds, and never repeats the state already shown.
- If Discord is not running or refuses, nothing is shown and nothing is reported; the connection
  is tried again with a delay that grows to 30 seconds.
- Each read and write is bounded: a frame over 64 KiB is refused before it is read, and a write
  that Discord does not take within 2 seconds is abandoned.
- Turning the preference off, or quitting, clears the status and disconnects. Quitting waits at
  most a second for that.

## Building with the feature

The Discord application id is public, but it belongs to the build, not to the source. It is read
at compile time from `FLARE_DISCORD_APP_ID`:

```
FLARE_DISCORD_APP_ID=123456789012345678 cargo build -p flare-desktop --release
```

When the variable is absent or empty, or is not digits, the build is made without the feature:
the checkbox in Preferences is dimmed, with "Not available in this build" on hover, and nothing runs. Forks
and builds without the secret therefore build as usual. The release workflow passes the
repository secret `DISCORD_APP_ID` to the platform build; `DISCORD_PUBLIC_KEY` is not used.

The application in the Discord developer portal needs a large image named `flare` for the
picture to show; without it the text still shows.

## Turning it off

- In the app: Preferences > General, uncheck "Show Flare in my Discord status".
- In the saved preferences file: set `"discord_presence": false`.
- For a build: leave `FLARE_DISCORD_APP_ID` unset.

## Where it is not available

The browser build and the command line and MCP server do not have a Discord desktop app to talk
to, so they have no presence (see [SURFACES.md](SURFACES.md)). On Android and iOS there is no
Discord desktop app either; the checkbox is dimmed there with that reason.
