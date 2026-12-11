use clap::{Arg, ArgAction, Command};

fn flag(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name)
        .long(name)
        .help(help)
        .action(ArgAction::SetTrue)
}
fn opt(name: &'static str, help: &'static str) -> Arg {
    Arg::new(name).long(name).help(help)
}
fn pos(name: &'static str) -> Arg {
    Arg::new(name).required(true)
}
fn leaf(name: &'static str, about: &'static str) -> Command {
    Command::new(name).about(about)
}
fn group(name: &'static str, about: &'static str) -> Command {
    leaf(name, about)
        .subcommand_required(true)
        .arg_required_else_help(true)
}
fn level(name: &'static str, about: &'static str, mute: bool) -> Command {
    let mut c = leaf(name, about)
        .arg(
            Arg::new("percent")
                .help("Set an absolute percentage from 0 to 100")
                .value_parser(clap::value_parser!(u8).range(0..=100)),
        )
        .subcommand(leaf("get", "Read the current percentage"))
        .subcommand(
            leaf("set", "Set a percentage from 0 to 100")
                .arg(pos("percent").value_parser(clap::value_parser!(u8).range(0..=100))),
        )
        .subcommand(
            leaf("up", "Increase by percentage points").arg(
                Arg::new("step")
                    .default_value("5")
                    .value_parser(clap::value_parser!(u8).range(0..=100)),
            ),
        )
        .subcommand(
            leaf("down", "Decrease by percentage points").arg(
                Arg::new("step")
                    .default_value("5")
                    .value_parser(clap::value_parser!(u8).range(0..=100)),
            ),
        );
    if mute {
        for name in ["mute", "unmute", "toggle"] {
            c = c.subcommand(leaf(name, "Change the mute state"));
        }
    }
    match name {
        "volume" => c.visible_alias("vol"),
        "brightness" => c.visible_alias("br"),
        _ => c,
    }
}
fn awake_seconds(raw: &str) -> Result<u32, String> {
    let invalid = || "Use positive seconds or a duration such as 1h30m.".to_owned();
    let mut rest = raw;
    let mut total = 0u32;
    let mut last = u32::MAX;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let value = rest[..digits].parse::<u32>().map_err(|_| invalid())?;
        rest = &rest[digits..];
        let unit = match rest.as_bytes().first() {
            Some(b'h') => 3600,
            Some(b'm') => 60,
            Some(b's') => 1,
            None if last == u32::MAX => 1,
            _ => return Err(invalid()),
        };
        if unit >= last {
            return Err(invalid());
        }
        last = unit;
        if !rest.is_empty() {
            rest = &rest[1..]
        }
        total = total
            .checked_add(value.checked_mul(unit).ok_or_else(invalid)?)
            .ok_or_else(invalid)?;
    }
    if total == 0 {
        return Err(invalid());
    }
    Ok(total)
}
fn switch(name: &'static str, about: &'static str) -> Command {
    group(name, about)
        .subcommand(leaf("get", "Read the current state"))
        .subcommand(leaf("on", "Enable"))
        .subcommand(leaf("off", "Disable"))
}

pub fn parse<I, T>(args: I) -> clap::error::Result<clap::ArgMatches>
where
    I: IntoIterator<Item = T>,
    T: Into<std::ffi::OsString> + Clone,
{
    let matches = command().try_get_matches_from(args)?;
    // clap's args_conflicts_with_subcommands also rejects global flags before actions.
    let mut node = &matches;
    while let Some((_, child)) = node.subcommand() {
        if node.try_get_one::<u8>("percent").ok().flatten().is_some() {
            return Err(clap::Error::raw(
                clap::error::ErrorKind::ArgumentConflict,
                "Use either a percentage or a level subcommand, not both.\n",
            ));
        }
        node = child;
    }
    Ok(matches)
}

pub fn command() -> Command {
    Command::new("mac")
        .version(env!("CARGO_PKG_VERSION"))
        .about("An English-only command center for macOS 14+ on Apple Silicon")
        .arg(
            flag("json", "Emit a versioned JSON result")
                .global(true)
                .conflicts_with("plain"),
        )
        .arg(flag("plain", "Use plain output without decorative bars").global(true))
        .arg(flag("yes", "Confirm the explicitly requested destructive action").global(true))
        .arg(flag("experimental", "Allow experimental settings").global(true))
        .subcommand(
            leaf("status", "Show a system overview").arg(
                opt("only", "Comma-separated components to query")
                    .value_delimiter(',')
                    .value_parser(["battery", "display", "volume"]),
            ),
        )
        .subcommand(leaf("menu", "Browse and run commands interactively"))
        .subcommand(
            leaf("commands", "List commands and capability information").arg(
                Arg::new("group")
                    .num_args(1..)
                    .help("Command path or alias, such as audio output or vol"),
            ),
        )
        .subcommand(leaf(
            "doctor",
            "Check platform, permissions, and hardware without requesting access",
        ))
        .subcommand(leaf(
            "battery",
            "Show battery charge, health, and power source",
        ))
        .subcommand(
            level("brightness", "Control display brightness", false).arg(
                opt("display", "Display ID; defaults to the built-in display")
                    .global(true)
                    .value_parser(clap::value_parser!(u32)),
            ),
        )
        .subcommand(
            group("display", "List displays and configure a display mode")
                .subcommand(leaf("list", "List connected displays"))
                .subcommand(
                    leaf("modes", "List modes for a display")
                        .arg(pos("id").value_parser(clap::value_parser!(u32))),
                )
                .subcommand(
                    leaf("set", "Set a listed mode on a display")
                        .arg(pos("id").value_parser(clap::value_parser!(u32)))
                        .arg(pos("mode").value_parser(clap::value_parser!(u32))),
                ),
        )
        .subcommand(level("volume", "Control output volume", true))
        .subcommand(
            group("audio", "Manage audio devices")
                .subcommand(
                    group("output", "Select an output device")
                        .subcommand(leaf("list", "List output devices"))
                        .subcommand(
                            leaf("set", "Select an output device by ID or exact name")
                                .arg(pos("device").value_parser(crate::audio::parse_target)),
                        ),
                )
                .subcommand(
                    group("input", "Select an input device")
                        .subcommand(leaf("list", "List input devices"))
                        .subcommand(
                            leaf("set", "Select an input device by ID or exact name")
                                .arg(pos("device").value_parser(crate::audio::parse_target)),
                        ),
                )
                .subcommand(level("gain", "Control input gain where supported", false)),
        )
        .subcommand(
            group("keyboard", "Control keyboard backlight and input sources")
                .visible_alias("kb")
                .subcommand(level("brightness", "Control keyboard backlight", false))
                .subcommand(
                    group("source", "Manage keyboard input sources")
                        .subcommand(leaf("list", "List selectable input sources"))
                        .subcommand(leaf("set", "Select an input source by ID").arg(pos("id"))),
                ),
        )
        .subcommand(
            group("wifi", "Control Wi-Fi")
                .subcommand(leaf("status", "Show Wi-Fi status"))
                .subcommand(leaf("on", "Enable Wi-Fi"))
                .subcommand(leaf("off", "Disable Wi-Fi"))
                .subcommand(leaf(
                    "scan",
                    "Scan nearby networks; may require Location Services",
                ))
                .subcommand(
                    leaf(
                        "connect",
                        "Connect to a Wi-Fi network; securely prompt for its password",
                    )
                    .arg(pos("ssid"))
                    .arg(flag("open", "Connect to an open network")),
                ),
        )
        .subcommand(
            group("bluetooth", "Control Bluetooth and paired devices")
                .subcommand(leaf("status", "Read Bluetooth power"))
                .subcommand(leaf("on", "Enable Bluetooth"))
                .subcommand(leaf("off", "Disable Bluetooth"))
                .subcommand(leaf("list", "List paired devices"))
                .subcommand(leaf("scan", "Discover nearby Bluetooth devices"))
                .subcommand(
                    leaf("connect", "Connect a paired device by address").arg(pos("address")),
                )
                .subcommand(
                    leaf("disconnect", "Disconnect a device by address").arg(pos("address")),
                ),
        )
        .subcommand(
            group("network", "Inspect network configuration")
                .subcommand(leaf("ip", "List local interface addresses"))
                .subcommand(leaf("interfaces", "List network interfaces"))
                .subcommand(leaf("ports", "List listening TCP ports"))
                .subcommand(
                    group("dns", "Manage DNS servers")
                        .subcommand(
                            leaf("get", "Read DNS servers for a network service")
                                .arg(pos("service")),
                        )
                        .subcommand(
                            leaf("set", "Set DNS servers for a network service")
                                .arg(pos("service"))
                                .arg(pos("servers").num_args(1..)),
                        )
                        .subcommand(
                            leaf("reset", "Return a network service to automatic DNS")
                                .arg(pos("service")),
                        )
                        .subcommand(leaf("flush", "Flush the system DNS cache")),
                ),
        )
        .subcommand(
            group("power", "Control power policy")
                .subcommand(leaf("status", "Read power settings"))
                .subcommand(switch("low-power", "Control low power mode"))
                .subcommand(
                    leaf(
                        "sleep-after",
                        "Set sleep timers in minutes; zero disables the timer",
                    )
                    .arg(pos("minutes").value_parser(clap::value_parser!(u32).range(0..=1440)))
                    .arg(
                        opt("target", "Timer to change")
                            .value_parser(["system", "display"])
                            .default_value("system"),
                    ),
                )
                .subcommand(
                    leaf("awake", "Keep the system awake until the timeout or Ctrl-C").arg(
                        pos("seconds")
                            .value_name("duration")
                            .help("Seconds or a duration such as 1h30m")
                            .value_parser(awake_seconds),
                    ),
                ),
        )
        .subcommand(
            group("appearance", "Control appearance and wallpaper")
                .subcommand(leaf("get", "Read the current appearance"))
                .subcommand(
                    leaf("set", "Set the appearance")
                        .arg(pos("mode").value_parser(["light", "dark", "auto"])),
                )
                .subcommand(leaf("wallpaper", "Set wallpaper on all screens").arg(pos("path"))),
        )
        .subcommand(
            group("search", "Manage Spotlight Search Privacy")
                .subcommand(leaf("list", "List folders excluded from Spotlight"))
                .subcommand(
                    leaf("exclude", "Exclude a folder from Spotlight indexing").arg(pos("path")),
                )
                .subcommand(
                    leaf("include", "Remove a folder from Spotlight exclusions").arg(pos("path")),
                ),
        )
        .subcommand(settings_command())
        .subcommand(
            group("profile", "Save, compare, and apply selected settings")
                .subcommand(
                    leaf("save", "Save selected settings to a TOML file")
                        .arg(pos("file"))
                        .arg(pos("keys").num_args(1..)),
                )
                .subcommand(leaf("show", "Read a profile").arg(pos("file")))
                .subcommand(
                    leaf("diff", "Compare a profile with current settings").arg(pos("file")),
                )
                .subcommand(
                    leaf("apply", "Apply a profile with rollback on failure").arg(pos("file")),
                ),
        )
        .subcommands(
            ["lock", "sleep", "screensaver", "restart", "shutdown"]
                .map(|n| leaf(n, "Control the current macOS session")),
        )
        .subcommand(
            group("capture", "Capture the screen or recognize text")
                .subcommand(
                    leaf("screenshot", "Capture a screen, region, or window")
                        .arg(
                            opt("mode", "Capture mode")
                                .value_parser(["screen", "region", "window"])
                                .default_value("screen"),
                        )
                        .arg(opt("file", "Output PNG path").conflicts_with("clipboard"))
                        .arg(flag("clipboard", "Copy the image to the clipboard")),
                )
                .subcommand(
                    leaf("text", "Recognize text directly from the screen").arg(
                        opt("mode", "Capture mode")
                            .value_parser(["screen", "region", "window"])
                            .default_value("region"),
                    ),
                )
                .subcommand(leaf("ocr", "Recognize text in an image file").arg(pos("path"))),
        )
        .subcommand(
            group("clipboard", "Read, write, or clear the text clipboard")
                .subcommand(leaf("read", "Read clipboard text"))
                .subcommand(
                    leaf("write", "Write text; reads stdin if text is omitted")
                        .arg(Arg::new("text")),
                )
                .subcommand(leaf("clear", "Clear the clipboard")),
        )
        .subcommand(
            group("system", "Inspect system resources")
                .subcommand(leaf("info", "Show hardware and OS information"))
                .subcommand(leaf("memory", "Show virtual memory statistics"))
                .subcommand(leaf("cpu", "Show CPU load averages"))
                .subcommand(leaf("processes", "List processes by CPU use")),
        )
        .subcommand(
            group("disk", "Inspect and eject volumes")
                .subcommand(leaf("list", "List disks and partitions"))
                .subcommand(leaf("usage", "Show mounted filesystem usage"))
                .subcommand(leaf("eject", "Safely eject a volume or disk").arg(pos("target"))),
        )
        .subcommand(
            group("backup", "Inspect and start Time Machine backups")
                .subcommand(leaf("status", "Read Time Machine backup status"))
                .subcommand(leaf("start", "Start a Time Machine backup")),
        )
        .subcommand(
            group("files", "Inspect file sizes without deleting files")
                .subcommand(leaf("size", "Calculate the size of a file or folder").arg(pos("path")))
                .subcommand(
                    leaf("largest", "List largest files under a folder")
                        .arg(pos("path"))
                        .arg(
                            opt("limit", "Maximum number of results")
                                .default_value("20")
                                .value_parser(clap::value_parser!(u32).range(1..=1000)),
                        ),
                ),
        )
        .subcommand(
            group("trash", "Inspect or empty your Trash")
                .subcommand(leaf("size", "Read Trash size"))
                .subcommand(leaf("empty", "Empty your Trash after confirmation")),
        )
        .subcommand(
            group("update", "Manage macOS software updates")
                .subcommand(leaf("list", "List available macOS updates"))
                .subcommand(
                    leaf("install", "Install one explicitly named update").arg(pos("label")),
                ),
        )
        .subcommand(
            leaf("weather", "Open the built-in Weather app")
                .subcommand(leaf("open", "Open Weather")),
        )
        .subcommand(
            group("apps", "Discover and open applications and utilities")
                .subcommand(leaf(
                    "list",
                    "List installed applications and utility aliases",
                ))
                .subcommand(
                    leaf("open", "Open an application by name, alias, or bundle ID")
                        .arg(pos("name")),
                ),
        )
        .subcommand(
            group("calendar", "Read and manage Calendar events")
                .subcommand(leaf("list", "List calendars"))
                .subcommand(leaf("today", "Read today's events in the local time zone"))
                .subcommand(
                    leaf("events", "Read an RFC3339 date range")
                        .arg(pos("start"))
                        .arg(pos("end")),
                )
                .subcommand(
                    leaf("add", "Create an event with RFC3339 start and end")
                        .arg(pos("title"))
                        .arg(pos("start"))
                        .arg(pos("end"))
                        .arg(opt(
                            "calendar",
                            "Calendar ID; defaults to the default calendar",
                        )),
                )
                .subcommand(
                    leaf("delete", "Delete one event occurrence by ID")
                        .arg(pos("id"))
                        .arg(opt(
                            "start",
                            "RFC3339 occurrence start; required for recurring events",
                        )),
                ),
        )
        .subcommand(
            group("reminders", "Read and manage Reminders")
                .subcommand(leaf("lists", "List reminder lists"))
                .subcommand(leaf("list", "List reminders").arg(opt("list", "Reminder list ID")))
                .subcommand(leaf("search", "Search reminder titles").arg(pos("query")))
                .subcommand(
                    leaf("add", "Create a reminder")
                        .arg(pos("title"))
                        .arg(opt("list", "Reminder list ID")),
                )
                .subcommand(leaf("complete", "Complete a reminder by ID").arg(pos("id")))
                .subcommand(leaf("delete", "Delete a reminder by ID").arg(pos("id"))),
        )
        .subcommand(
            group("notes", "Read and create Notes")
                .subcommand(leaf("folders", "List note folders"))
                .subcommand(leaf("list", "List note titles and IDs"))
                .subcommand(leaf("search", "Search note titles").arg(pos("query")))
                .subcommand(leaf("read", "Read a note by ID").arg(pos("id")))
                .subcommand(
                    leaf("add", "Create a plain-text note")
                        .arg(pos("title"))
                        .arg(pos("body"))
                        .arg(opt("folder", "Target folder ID")),
                ),
        )
        .subcommand(leaf("play", "Resume the system's current media session"))
        .subcommand(leaf(
            "next",
            "Skip to the next track in the system's current media session",
        ))
        .subcommand(leaf(
            "previous",
            "Return to the previous track in the system's current media session",
        ))
        .subcommand(leaf("pause", "Pause the system's current media session"))
        .subcommand(
            group("music", "Control the Music app").subcommands(
                ["status", "play", "pause", "toggle", "next", "previous"]
                    .map(|n| leaf(n, "Read or control Music playback")),
            ),
        )
        .subcommand(
            group("shortcuts", "List and run Apple Shortcuts")
                .subcommand(leaf("list", "List available shortcuts"))
                .subcommand(
                    leaf("run", "Run a named shortcut")
                        .arg(pos("name"))
                        .arg(opt("input", "Input file"))
                        .arg(opt("output", "Output file")),
                ),
        )
}
fn settings_command() -> Command {
    group(
        "settings",
        "Browse and change the typed macOS settings catalog",
    )
    .subcommand(leaf(
        "list",
        "List settings; include experimental entries with --experimental",
    ))
    .subcommand(
        leaf("history", "List recent settings operations for undo").arg(
            opt("limit", "Maximum operations (1-100)")
                .value_parser(clap::value_parser!(u32).range(1..=100))
                .default_value("10"),
        ),
    )
    .subcommand(leaf("get", "Read one setting").arg(pos("key")))
    .subcommand(
        leaf(
            "reset",
            "Remove one preference override and record its previous value",
        )
        .arg(pos("key")),
    )
    .subcommand(
        leaf("set", "Change one setting and record its previous value")
            .arg(pos("key"))
            .arg(pos("value")),
    )
    .subcommand(
        leaf(
            "undo",
            "Undo a recorded operation; refuses conflicting newer changes",
        )
        .arg(pos("operation")),
    )
}

pub fn leaves(c: &Command, prefix: Vec<String>) -> Vec<(Vec<String>, Command)> {
    let mut result = Vec::new();
    if !prefix.is_empty() && !c.is_subcommand_required_set() {
        result.push((prefix.clone(), c.clone()));
    }
    for child in c.get_subcommands().filter(|s| s.get_name() != "help") {
        let mut path = prefix.clone();
        path.push(child.get_name().to_owned());
        result.extend(leaves(child, path));
    }
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn awake_duration() {
        for (s, n) in [
            ("5400", 5400),
            ("1h30m", 5400),
            ("1h0m5s", 3605),
            ("5m", 300),
            ("15s", 15),
        ] {
            let m = parse(["mac", "power", "awake", s]).unwrap();
            assert_eq!(
                m.subcommand_matches("power")
                    .unwrap()
                    .subcommand_matches("awake")
                    .unwrap()
                    .get_one::<u32>("seconds"),
                Some(&n)
            );
        }
        for bad in [
            "0",
            "",
            "0m",
            "-1",
            "1.5h",
            "2m1h",
            "1h1h",
            "1h30",
            "4294967296",
            "4294967295h",
            "1193046h1696s",
            "1ü",
        ] {
            assert!(awake_seconds(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn history_default_limit() {
        let m = command()
            .try_get_matches_from(["mac", "settings", "history"])
            .unwrap();
        let h = m
            .subcommand_matches("settings")
            .unwrap()
            .subcommand_matches("history")
            .unwrap();
        assert_eq!(h.get_one::<u32>("limit"), Some(&10));
    }

    use super::*;
    #[test]
    fn cli_is_consistent() {
        command().debug_assert();
    }
    #[test]
    fn percentage_validation() {
        assert!(command()
            .try_get_matches_from(["mac", "volume", "set", "101"])
            .is_err());
        assert!(command()
            .try_get_matches_from(["mac", "brightness", "set", "-1"])
            .is_err());
        assert!(command()
            .try_get_matches_from(["mac", "keyboard", "brightness", "set", "0"])
            .is_ok());
        assert!(command()
            .try_get_matches_from(["mac", "--json", "reminders", "add", "Çalışma"])
            .is_ok());
    }
    #[test]
    fn level_shorthand() {
        for name in ["vol", "volume", "br", "brightness"] {
            for value in ["0", "50", "100"] {
                let m = command()
                    .try_get_matches_from(["mac", name, value])
                    .unwrap();
                assert_eq!(
                    m.subcommand().unwrap().1.get_one::<u8>("percent").copied(),
                    Some(value.parse().unwrap())
                );
            }
            for value in ["101", "-1", "50.5", "loud"] {
                assert!(command()
                    .try_get_matches_from(["mac", name, value])
                    .is_err());
            }
            assert!(parse(["mac", name, "50", "up"]).is_err());
            assert!(command().try_get_matches_from(["mac", name, "up"]).is_ok());
        }
        let m = command()
            .try_get_matches_from(["mac", "vol", "50", "--json"])
            .unwrap();
        assert_eq!(m.subcommand_name(), Some("volume"));
    }
    #[test]
    fn level_options_preserve_actions() {
        for args in [
            ["mac", "br", "--display", "7", "set", "65"],
            ["mac", "br", "set", "65", "--display", "7"],
        ] {
            let m = parse(args).unwrap();
            let set = m.subcommand().unwrap().1.subcommand_matches("set").unwrap();
            assert_eq!(set.get_one::<u32>("display"), Some(&7));
            assert_eq!(set.get_one::<u8>("percent"), Some(&65));
        }
        for line in [
            "mac vol --json down",
            "mac vol down --json",
            "mac audio gain --plain down",
            "mac keyboard br --plain down",
        ] {
            let m = parse(line.split_whitespace()).unwrap();
            let mut leaf = &m;
            while let Some((_, child)) = leaf.subcommand() {
                leaf = child;
            }
            assert_eq!(leaf.get_one::<u8>("step"), Some(&5));
            assert!(leaf.get_flag(if line.contains("--json") {
                "json"
            } else {
                "plain"
            }));
        }
        for line in [
            "mac vol 50 up",
            "mac br 0 get",
            "mac keyboard br 100 down",
            "mac audio gain 20 set 10",
            "mac vol --plain --json get",
        ] {
            assert_eq!(parse(line.split_whitespace()).unwrap_err().exit_code(), 2);
        }
    }
    #[test]
    fn catalog_covers_features() {
        let paths: Vec<_> = leaves(&command(), vec![])
            .into_iter()
            .map(|(p, _)| p.join(" "))
            .collect();
        for name in [
            "volume set",
            "play",
            "pause",
            "next",
            "previous",
            "music next",
            "music previous",
            "weather",
            "calendar today",
            "settings reset",
            "settings undo",
            "keyboard brightness set",
            "notes read",
            "menu",
        ] {
            assert!(paths.contains(&name.to_string()), "{name}");
        }
    }
}
