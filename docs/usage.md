# Usage details

## Levels

    mac vol --json down
    mac br --display 1 set 65
    mac kb br 30

Use `mac display list` to find the display ID. Options can go before or after
the action. Use either a percentage or a subcommand, for example `mac vol 50`
or `mac vol down 5`.

## Spotlight Search Privacy

    mac search exclude "~/Projects/Build Output"
    mac search list --json
    mac search include "~/Projects/Build Output"

`exclude` adds an existing folder to Spotlight Search Privacy. `include`
removes its entry. A parent folder may still be excluded. The commands
verify the list after each change. Spotlight may take time to update results.
Repeating either command returns `changed: false` when the entry already
matches the request.

Relative paths and `~/` work. Use the actual folder instead of a symlink
for the last path component. Files and the filesystem root are rejected.
The commands use private CoreServices functions as in
[mdexclude](https://github.com/mattt/mdexclude). If unavailable, use
Search Privacy in System Settings.

## Settings and profiles

    mac settings list
    mac settings list --experimental
    mac settings get dock.autohide
    mac settings set dock.autohide true
    mac settings set dock.size 48
    mac settings set dock.autohide-delay 0.1 --experimental
    mac profile save desktop.toml dock.autohide dock.size finder.path-bar
    mac profile show desktop.toml
    mac profile diff desktop.toml
    mac profile apply desktop.toml
    mac settings history --limit 5
    mac settings undo OPERATION_ID

History shows the 10 most recent operations by default (limit 1–100). Copy the operation ID to undo a change. The skipped count covers invalid records encountered while collecting results.

The catalog describes types, ranges, restart requirements, and experimental
settings. A missing override means that macOS chooses the default. Some changes, including
keyboard and trackpad preferences, require an application restart or sign-in.

Profiles are TOML files containing only explicitly selected catalog settings.
Saving refuses to replace an existing file. Experimental entries require
--experimental when applied.

Settings changes are journaled under $XDG_STATE_HOME/mac-cli or
~/.local/state/mac-cli with private permissions. All entries are validated before
writing. Failures trigger rollback, including restoring the absence of a key.
Undo refuses unrelated newer values. Dock/Finder restarts are combined per
operation. Pending journals from an interrupted process can be recovered with
mac settings undo OPERATION_ID.

## Built-in apps

    mac weather
    mac apps list
    mac apps open activity-monitor
    mac apps open disk-utility
    mac apps open com.apple.Console
    mac calendar list
    mac calendar today
    mac calendar add "Review" 2026-09-10T10:00:00+03:00 2026-09-10T11:00:00+03:00
    mac reminders lists
    mac reminders add "Check backups"
    mac reminders complete REMINDER_ID
    mac notes folders
    mac notes search "Project"
    mac notes add "Project" "First steps"
    mac pause
    mac play
    mac next
    mac previous
    mac music status
    mac music toggle
    mac shortcuts list
    mac shortcuts run "My Focus Shortcut"

`mac pause`, `mac play`, `mac next` and `mac previous` target the media session
selected by macOS Now Playing,
including compatible browsers and third-party players. Only one session is
controlled. Repeating pause keeps playback paused. With no session, the request
may have no effect. Output reports whether the command was sent.
`mac music ...` targets Apple Music directly.

`mac weather` opens Apple's Weather app. To control Focus or run other custom
actions, create a Shortcut and run it with `mac shortcuts run`.

Calendar times require RFC3339 with an explicit offset. "Today" uses the local
time zone. Delete removes one identified event occurrence or reminder, after
confirmation. Recurring event deletion requires --start with the occurrence
start returned by calendar events; a series is never deleted implicitly.
Notes access covers plain text; locked notes and attachment export
are not supported.

## Permissions and output

Run mac doctor to inspect support without requesting application-data access.
Feature commands request permission only when needed:

| Feature | macOS permission |
| --- | --- |
| Calendar / Reminders | Calendars / Reminders |
| Notes / Music / appearance / empty Trash | Automation for the selected app |
| Wi-Fi names and scanning | Location Services for the responsible terminal |
| Bluetooth devices | Bluetooth |
| Screenshots | Screen Recording |

macOS may attribute command-line permissions to your terminal or signing
identity. Rebuilding an ad-hoc binary can change that identity and require
permission again.

--yes confirms only the destructive operation explicitly requested. Without it,
non-interactive deletion, shutdown, or update installation fails before accessing
the affected data. It does not bypass OS permissions or administrator authentication.

JSON results have schema_version, command, ok, and either data or error.
Feature failures exit 1; argument errors exit 2; platform failures exit 78.
Diagnostic system utilities may return their English output under data.text.

## Audio devices

    mac audio output list
    mac audio output set "Studio Speakers"
    mac audio input set "USB Mic"

Names must match exactly. For duplicate names or an Unknown device, use the numeric ID from the list. Use name:123 to select a device named 123.

## Keep awake

Use `mac power awake 1h30m` or `mac power awake 5400` to prevent idle system sleep for 90 minutes. Combine whole hours, minutes and seconds in that order. Press Ctrl-C to stop early.

## Screen text

`mac capture text` reads text from a selected region. Use `--mode screen` or `--mode window` for other captures. The temporary PNG is removed after recognition or cancellation. The clipboard stays unchanged.

## Status

`mac status --only battery,volume` queries just the battery and volume. Available components are `battery`, `display` and `volume`.

## Reset a setting

`mac settings reset dock.size` removes the Dock size override. Restore it with `mac settings undo OPERATION_ID`. Experimental settings require `--experimental`.

## Find commands

`mac commands audio` lists audio commands. Narrow the list with `mac commands audio output` or use an alias such as `mac commands vol --json`.
