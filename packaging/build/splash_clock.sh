# splash-clock - SplashOS Clock. Needs gtk4, splash_adwaita.
# Crates are vendored in the release tarball: offline build.
# Runtime tools: PipeWire (pw-play).
export CARGO_HOME="$PWD/.cargo-home"
cargo build --release --offline

install -v -D -m755 target/release/splash-clock /usr/bin/splash-clock
install -v -D -m644 data/com.splashos.Clock.desktop /usr/share/applications/com.splashos.Clock.desktop
install -v -D -m644 data/com.splashos.Clock.svg /usr/share/icons/hicolor/scalable/apps/com.splashos.Clock.svg
install -v -D -m644 data/com.splashos.Clock-face.svg /usr/share/icons/hicolor/scalable/apps/com.splashos.Clock-face.svg

# the live icon and the widget, drawn by SplashShell, and its faces in Settings
install -v -D -m644 data/live/main.rhai /usr/share/splashos/live/com.splashos.Clock/main.rhai
install -v -D -m644 data/com.splashos.Clock-face.svg /usr/share/splashos/live/com.splashos.Clock/face.svg
install -v -D -m644 data/settings/com.splashos.Clock.json /usr/share/splashos/settings/com.splashos.Clock.json

# the service that rings when Clock is not running, for every user
install -v -D -m644 data/splash-clock-alarms.service /usr/lib/systemd/user/splash-clock-alarms.service
install -v -d /usr/lib/systemd/user/default.target.wants
ln -svf ../splash-clock-alarms.service /usr/lib/systemd/user/default.target.wants/

# an older cache would hide the icon
gtk4-update-icon-cache -qtf /usr/share/icons/hicolor
