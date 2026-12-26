# Clock

The SplashOS clock, written in Rust with GTK 4 and libadwaita. It has the
four views of GNOME Clocks; the code is new.

- **World**: the time in other cities, with how far they are ahead or behind.
  Cities come from the system's time zone database.
- **Alarms**: once or on weekdays, with a name; snooze is ten minutes.
- **Stopwatch** with laps.
- **Timer**: several at once, each with pause and restart.

An alarm or timer takes over the window and rings (through `pw-play`) until
you answer it, five minutes at most. The notification has
the same buttons. Alarms also ring when Clock is not open: a small service of
your session (`splash-clock --alarms`) starts it then. Timers keep Clock in
the background when you close the window, and end when you log out. Nothing
wakes a sleeping computer; alarms that went by in the meantime are reported
when Clock opens again.

## Widget

SplashShell draws a clock on the desktop: right-click the desktop, Add Widget.
It has seven faces (Classic, Numerals, Minimal, Digital, Flip Clock, Rings, In
Words); each of the three sizes has its own, chosen in Settings › Apps › Clock.
There you also choose whether the second hand ticks or moves smoothly.
The medium and large ones also show the next alarm and your cities. The script
that draws it also draws the live icon.

To add a face: a function, its colours in `look` and a line in `dial` in
`data/live/main.rhai`, and a choice in `data/settings/com.splashos.Clock.json`.

| File | What |
|------|------|
| `src/model.rs` | what is stored, when an alarm rings next, city search |
| `src/sound.rs` | the alarm sound (synthesized) |
| `src/{world,alarms,stopwatch,timers}.rs` | the four views |
| `src/wait.rs` | the alarm service |
| `src/widget.rs` | what the widget needs to know, written for its script |
| `data/live/main.rhai` | the script that draws the widget and the icon |
| `src/gui.rs` | the window and the ringing page |

Data: `~/.local/share/splash-clock/clocks.json`.

## Building

```sh
cargo build --release
```

Needs GTK 4.12+ and libadwaita 1.5+. On SplashOS that libadwaita is
[SplashAdwaita](https://github.com/MVDW-SplashOS/SplashAdwaita), a drop-in
replacement: the app gets the SplashOS look from it without any code of its
own. To see that look on another distribution, build against SplashShell's
`.devdeps` (see its README).

`packaging/` is the SplashBuilder recipe. `.github/workflows/package.yml`
publishes the source tarball with the vendored crates as
`v<version>`. For `configuration/upstream-sources.yml`:

```yaml
splash_clock:
  url: "https://github.com/MVDW-SplashOS/SplashClock/releases/download/v{VERSION}/splash_clock-{VERSION}.tar.xz"
  subdir: true
```

## Tests

```sh
cargo test --lib
tests/widget.sh <dir>     # a picture of every face in every size; needs splash-shell
env -u WAYLAND_DISPLAY GDK_BACKEND=x11 xvfb-run -a cargo test --test gui
```

The GUI test opens the real window; without unsetting `WAYLAND_DISPLAY` it
would open on your own desktop. `SPLASH_SHOTS=<dir>` saves pictures of it.

## License

GPL-3.0-or-later.
