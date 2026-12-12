# splash-clock - SplashOS Clock. Needs gtk4, splash_adwaita.
# Crates are vendored in the release tarball: offline build.
# Runtime tools: PipeWire (pw-play).
export CARGO_HOME="$PWD/.cargo-home"
cargo build --release --offline

install -v -D -m755 target/release/splash-clock /usr/bin/splash-clock
install -v -D -m644 data/com.splashos.Clock.desktop /usr/share/applications/com.splashos.Clock.desktop
install -v -D -m644 data/com.splashos.Clock.svg /usr/share/icons/hicolor/scalable/apps/com.splashos.Clock.svg
install -v -D -m644 data/com.splashos.Clock-face.svg /usr/share/icons/hicolor/scalable/apps/com.splashos.Clock-face.svg

# an older cache would hide the icon
gtk4-update-icon-cache -qtf /usr/share/icons/hicolor
