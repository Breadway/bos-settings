//! Lucide icons, made by scripts/gen-icons.py. Each is SVG path data in a
//! 24x24 viewbox, for a 2px round stroke (see VectorIcon in theme.slint).
//! Do not edit by hand.

pub fn name(value: &str) -> &str {
    value
}

pub fn commands(name: &str) -> &'static str {
    match name {
        "home" => HOME,
        "wifi" => WIFI,
        "bluetooth" => BLUETOOTH,
        "share" => SHARE,
        "monitor" => MONITOR,
        "volume" => VOLUME,
        "mic" => MIC,
        "battery" => BATTERY,
        "mouse" => MOUSE,
        "keyboard" => KEYBOARD,
        "printer" => PRINTER,
        "palette" => PALETTE,
        "window" => WINDOW,
        "lock" => LOCK,
        "bell" => BELL,
        "grid" => GRID,
        "package" => PACKAGE,
        "power" => POWER,
        "download" => DOWNLOAD,
        "history" => HISTORY,
        "drive" => DRIVE,
        "memory" => MEMORY,
        "shield" => SHIELD,
        "users" => USERS,
        "globe" => GLOBE,
        "a11y" => A11Y,
        "info" => INFO,
        "search" => SEARCH,
        "moon" => MOON,
        "zap" => ZAP,
        "plane" => PLANE,
        _ => crate::extra_icons::commands(name),
    }
}

pub const HOME: &str = "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8 M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";
pub const WIFI: &str =
    "M12 20h0.1 M2 8.82a15 15 0 0 1 20 0 M5 12.859a10 10 0 0 1 14 0 M8.5 16.429a5 5 0 0 1 7 0";
pub const BLUETOOTH: &str = "m7 7 10 10-5 5V2l5 5L7 17";
pub const SHARE: &str = "M 15.0 5.0 A 3.0 3.0 0 1 1 21.0 5.0 A 3.0 3.0 0 1 1 15.0 5.0 Z M 3.0 12.0 A 3.0 3.0 0 1 1 9.0 12.0 A 3.0 3.0 0 1 1 3.0 12.0 Z M 15.0 19.0 A 3.0 3.0 0 1 1 21.0 19.0 A 3.0 3.0 0 1 1 15.0 19.0 Z M 8.59 13.51 L 15.42 17.49 M 15.41 6.51 L 8.59 10.49";
pub const MONITOR: &str = "M 4.0 3.0 H 20.0 A 2.0 2.0 0 0 1 22.0 5.0 V 15.0 A 2.0 2.0 0 0 1 20.0 17.0 H 4.0 A 2.0 2.0 0 0 1 2.0 15.0 V 5.0 A 2.0 2.0 0 0 1 4.0 3.0 Z M 8.0 21.0 L 16.0 21.0 M 12.0 17.0 L 12.0 21.0";
pub const MIC: &str = "M12 2 A3 3 0 0 0 9 5 L9 12 A3 3 0 0 0 15 12 L15 5 A3 3 0 0 0 12 2 Z M19 10 L19 12 A7 7 0 0 1 5 12 L5 10 M12 19 L12 22";
pub const VOLUME: &str = "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z M16 9a5 5 0 0 1 0 6 M19.364 18.364a9 9 0 0 0 0-12.728";
pub const BATTERY: &str = "M10 10v4 M14 10v4 M22 14v-4 M6 10v4 M 4.0 6.0 H 16.0 A 2.0 2.0 0 0 1 18.0 8.0 V 16.0 A 2.0 2.0 0 0 1 16.0 18.0 H 4.0 A 2.0 2.0 0 0 1 2.0 16.0 V 8.0 A 2.0 2.0 0 0 1 4.0 6.0 Z";
pub const MOUSE: &str = "M 12.0 2.0 H 12.0 A 7.0 7.0 0 0 1 19.0 9.0 V 15.0 A 7.0 7.0 0 0 1 12.0 22.0 H 12.0 A 7.0 7.0 0 0 1 5.0 15.0 V 9.0 A 7.0 7.0 0 0 1 12.0 2.0 Z M12 6v4";
pub const KEYBOARD: &str = "M10 8h0.1 M12 12h0.1 M14 8h0.1 M16 12h0.1 M18 8h0.1 M6 8h0.1 M7 16h10 M8 12h0.1 M 4.0 4.0 H 20.0 A 2.0 2.0 0 0 1 22.0 6.0 V 18.0 A 2.0 2.0 0 0 1 20.0 20.0 H 4.0 A 2.0 2.0 0 0 1 2.0 18.0 V 6.0 A 2.0 2.0 0 0 1 4.0 4.0 Z";
pub const PRINTER: &str = "M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2 M6 9V3a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v6 M 7.0 14.0 H 17.0 A 1 1 0 0 1 18.0 15.0 V 21.0 A 1 1 0 0 1 17.0 22.0 H 7.0 A 1 1 0 0 1 6.0 21.0 V 15.0 A 1 1 0 0 1 7.0 14.0 Z";
pub const PALETTE: &str = "M12 22a1 1 0 0 1 0-20 10 9 0 0 1 10 9 5 5 0 0 1-5 5h-2.25a1.75 1.75 0 0 0-1.4 2.8l.3.4a1.75 1.75 0 0 1-1.4 2.8z M 13.0 6.5 A 0.5 0.5 0 1 1 14.0 6.5 A 0.5 0.5 0 1 1 13.0 6.5 Z M 17.0 10.5 A 0.5 0.5 0 1 1 18.0 10.5 A 0.5 0.5 0 1 1 17.0 10.5 Z M 6.0 12.5 A 0.5 0.5 0 1 1 7.0 12.5 A 0.5 0.5 0 1 1 6.0 12.5 Z M 8.0 7.5 A 0.5 0.5 0 1 1 9.0 7.5 A 0.5 0.5 0 1 1 8.0 7.5 Z";
pub const WINDOW: &str = "M 4.0 4.0 H 20.0 A 2.0 2.0 0 0 1 22.0 6.0 V 18.0 A 2.0 2.0 0 0 1 20.0 20.0 H 4.0 A 2.0 2.0 0 0 1 2.0 18.0 V 6.0 A 2.0 2.0 0 0 1 4.0 4.0 Z M10 4v4 M2 8h20 M6 4v4";
pub const LOCK: &str = "M 5.0 11.0 H 19.0 A 2.0 2.0 0 0 1 21.0 13.0 V 20.0 A 2.0 2.0 0 0 1 19.0 22.0 H 5.0 A 2.0 2.0 0 0 1 3.0 20.0 V 13.0 A 2.0 2.0 0 0 1 5.0 11.0 Z M7 11V7a5 5 0 0 1 10 0v4";
pub const BELL: &str = "M10.268 21a2 2 0 0 0 3.464 0 M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326";
pub const GRID: &str = "M 4.0 3.0 H 9.0 A 1 1 0 0 1 10.0 4.0 V 9.0 A 1 1 0 0 1 9.0 10.0 H 4.0 A 1 1 0 0 1 3.0 9.0 V 4.0 A 1 1 0 0 1 4.0 3.0 Z M 15.0 3.0 H 20.0 A 1 1 0 0 1 21.0 4.0 V 9.0 A 1 1 0 0 1 20.0 10.0 H 15.0 A 1 1 0 0 1 14.0 9.0 V 4.0 A 1 1 0 0 1 15.0 3.0 Z M 15.0 14.0 H 20.0 A 1 1 0 0 1 21.0 15.0 V 20.0 A 1 1 0 0 1 20.0 21.0 H 15.0 A 1 1 0 0 1 14.0 20.0 V 15.0 A 1 1 0 0 1 15.0 14.0 Z M 4.0 14.0 H 9.0 A 1 1 0 0 1 10.0 15.0 V 20.0 A 1 1 0 0 1 9.0 21.0 H 4.0 A 1 1 0 0 1 3.0 20.0 V 15.0 A 1 1 0 0 1 4.0 14.0 Z";
pub const PACKAGE: &str = "M11 21.73a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73z M12 22V12 M 3.29 7 L 12 12 L 20.71 7 M7.5 4.27 L16.5 9.42";
pub const POWER: &str = "M12 2v10 M18.4 6.6a9 9 0 1 1-12.77.04";
pub const DOWNLOAD: &str = "M12 15V3 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M7 10l5 5 5-5";
pub const HISTORY: &str = "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5 M12 7v5l4 2";
pub const DRIVE: &str = "M10 16h0.1 M2.212 11.577a2 2 0 0 0-.212.896V18a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-5.527a2 2 0 0 0-.212-.896L18.55 5.11A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z M21.946 12.013H2.054 M6 16h0.1";
pub const MEMORY: &str = "M12 12v-2 M12 18v-2 M16 12v-2 M16 18v-2 M2 11h1.5 M20 18v-2 M20.5 11H22 M4 18v-2 M8 12v-2 M8 18v-2 M 4.0 6.0 H 20.0 A 2.0 2.0 0 0 1 22.0 8.0 V 14.0 A 2.0 2.0 0 0 1 20.0 16.0 H 4.0 A 2.0 2.0 0 0 1 2.0 14.0 V 8.0 A 2.0 2.0 0 0 1 4.0 6.0 Z";
pub const SHIELD: &str = "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z";
pub const USERS: &str = "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2 M16 3.128a4 4 0 0 1 0 7.744 M22 21v-2a4 4 0 0 0-3-3.87 M 5.0 7.0 A 4.0 4.0 0 1 1 13.0 7.0 A 4.0 4.0 0 1 1 5.0 7.0 Z";
pub const GLOBE: &str = "M 2.0 12.0 A 10.0 10.0 0 1 1 22.0 12.0 A 10.0 10.0 0 1 1 2.0 12.0 Z M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20 M2 12h20";
// The two relative-moveto lucide nodes are absolutised including their
// implicit relative linetos (m18 19 1-7-6 1, m5 8 3-3 5.5 3-2.36 3.5):
// swapping m for M alone threw those strokes off the viewbox.
pub const A11Y: &str = "M 15.0 4.0 A 1 1 0 1 1 17.0 4.0 A 1 1 0 1 1 15.0 4.0 Z M18 19 L19 12 L13 13 M5 8 L8 5 L13.5 8 L11.14 11.5 M4.24 14.5a5 5 0 0 0 6.88 6 M13.76 17.5a5 5 0 0 0-6.88-6";
pub const INFO: &str =
    "M 2.0 12.0 A 10.0 10.0 0 1 1 22.0 12.0 A 10.0 10.0 0 1 1 2.0 12.0 Z M12 16v-4 M12 8h0.1";
pub const SEARCH: &str =
    "m21 21-4.34-4.34 M 3.0 11.0 A 8.0 8.0 0 1 1 19.0 11.0 A 8.0 8.0 0 1 1 3.0 11.0 Z";
pub const MOON: &str = "M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401";
pub const ZAP: &str = "M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z";
pub const PLANE: &str = "M17.8 19.2 16 11l3.5-3.5C21 6 21.5 4 21 3c-1-.5-3 0-4.5 1.5L13 8 4.8 6.2c-.5-.1-.9.1-1.1.5l-.3.5c-.2.5-.1 1 .3 1.3L9 12l-2 3H4l-1 1 3 2 2 3 1-1v-3l3-2 3.5 5.3c.3.4.8.5 1.3.3l.5-.2c.4-.3.6-.7.5-1.2z";

#[cfg(test)]
mod tests {
    #[test]
    fn later_nodes_keep_absolute_movetos() {
        // Lucide nodes are separate elements: a leading relative moveto in a
        // later node is origin-relative there, so in the joined path it must
        // be absolute or the strokes leave the 24x24 viewbox (BSET-135).
        assert!(
            super::commands("a11y").contains("M18 19"),
            "{}",
            super::commands("a11y")
        );
        assert!(
            super::commands("a11y").contains("M5 8"),
            "{}",
            super::commands("a11y")
        );
        assert!(
            super::commands("package").contains("M7.5 4.27 L16.5 9.42"),
            "{}",
            super::commands("package")
        );
    }

    #[test]
    fn relative_moveto_nodes_are_absolutised() {
        // accessibility nodes m18 19 1-7-6 1 and m5 8 3-3 5.5 3-2.36 3.5: the
        // implicit linetos after the moveto are relative there, so they must
        // become absolute points, not the raw small offsets.
        let a11y = super::commands("a11y");
        assert!(a11y.contains("M18 19 L19 12 L13 13"), "{a11y}");
        assert!(a11y.contains("M5 8 L8 5 L13.5 8 L11.14 11.5"), "{a11y}");
        assert!(!a11y.contains("M18 19 1-7"), "{a11y}");
        assert!(!a11y.contains("M5 8 3-3"), "{a11y}");
        // package node m7.5 4.27 9 5.15 ends at 16.5 9.42, not 9 5.15.
        let package = super::commands("package");
        assert!(!package.contains("M7.5 4.27 9 5.15"), "{package}");
    }
}
