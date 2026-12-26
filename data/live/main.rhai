// Clock's icon and its widget on the desktop, drawn by SplashShell. How
// this works: the developer manual, adaptive-icons.md and widgets.md.
//
// The widget has several faces; each size has its own, chosen in
// Settings › Apps › Clock. src/widget.rs writes what ctx.data has: the
// faces, the cities and the alarms. Without it, all of this still works.
const API = 1;
const FACE = "face.svg";
const WIDGET_SIZES = ["small", "medium", "large"];

// ---- the time ------------------------------------------------------------

// Does the second hand glide, or tick? Chosen in Settings, for the widget only.
fn smooth(ctx) { ctx.size != "" && ctx.data != () && ctx.data.smooth == true }

// Frames a second: many only for a face on which something glides. At 20 a hand
// moves half a pixel at a time; more is not seen, and costs a computer without
// a graphics card a lot.
fn fps(ctx) {
    if !smooth(ctx) { return 1; }
    switch face(ctx) { "flip" | "words" => 1, "digital" => 10, _ => 20 }
}

fn time(ctx) {
    let now = ctx.now;
    // a hand that ticks: whole seconds
    let s = if smooth(ctx) { now.second } else { now.second.floor() };
    let h24 = ctx.data == () || ctx.data.h24 != false;
    #{ h: now.hour, m: now.minute, s: s, h24: h24,
       // the larger ones have the date next to the face
       date: if ctx.size == "small" { now.format("%a %-d %b") } else { "" },
       hour: (now.hour % 12) * 30 + now.minute / 2.0, minute: now.minute * 6 + s / 10.0, second: s * 6 }
}

fn two(n) { if n < 10 { `0${n}` } else { `${n}` } }

fn hour(h, h24) {
    if h24 { two(h) } else if h % 12 == 0 { "12" } else { `${h % 12}` }
}

fn half(h) { if h < 12 { "AM" } else { "PM" } }

fn clock(h, m, h24) {
    let t = `${hour(h, h24)}:${two(m)}`;
    if h24 { t } else { `${t} ${half(h)}` }
}

// ---- parts ---------------------------------------------------------------

fn hand(c, x, y, degrees, length, tail, width) {
    c.save();
    c.translate(x, y);
    c.rotate(degrees);
    c.line(0, tail, 0, -length, width);
    c.restore();
}

// `count` marks around the middle of a face
fn marks(c, count, from, to, width) {
    c.save();
    c.translate(80, 80);
    for i in 0..count {
        c.line(0, -from, 0, -to, width);
        c.rotate(360.0 / count);
    }
    c.restore();
}

// ---- the faces: each in 160 by 160 ---------------------------------------

fn classic(c, t, look) {
    c.color("white");
    c.fill_circle(80, 80, 66);
    c.color("#9aa5b8");
    marks(c, 12, 56, 59, 2.5);
    c.color("#16233f");
    marks(c, 4, 53, 59, 4);
    hand(c, 80, 80, t.hour, 33, 0, 8);
    hand(c, 80, 80, t.minute, 49, 0, 6);
    c.color(look.accent);
    hand(c, 80, 80, t.second, 53, 12, 2.4);
    c.fill_circle(80, 80, 5);
}

fn numerals(c, t, look) {
    c.color(look.fg);
    for i in 1..13 {
        let a = i * PI() / 6.0;
        c.text(`${i}`, 80 + sin(a) * 60, 80 - cos(a) * 60, 17);
    }
    hand(c, 80, 80, t.hour, 28, 0, 6);
    hand(c, 80, 80, t.minute, 45, 0, 4);
    c.color(look.accent);
    hand(c, 80, 80, t.second, 48, 12, 1.8);
    c.fill_circle(80, 80, 4);
}

fn minimal(c, t, look) {
    c.color(look.fg, 0.3);
    marks(c, 12, 62, 62, 3);
    c.color(look.fg);
    marks(c, 4, 57, 63, 3);
    hand(c, 80, 80, t.hour, 32, 0, 4);
    hand(c, 80, 80, t.minute, 50, 0, 3);
    // the second goes around the edge
    c.color(look.accent);
    hand(c, 80, 80, t.second, 70, -70, 6);
    c.fill_circle(80, 80, 4);
}

fn digital(c, t, look) {
    c.color(look.fg);
    c.text(`${hour(t.h, t.h24)}:${two(t.m)}`, 80, 70, 46, "Cantarell Heavy");
    c.color(look.fg, 0.25);
    c.fill_rect(24, 99, 112, 5, 2.5);
    c.color(look.accent);
    c.fill_rect(24, 99, 5 + 107 * min(t.s / 59.0, 1.0), 5, 2.5);
    c.color(look.fg, 0.8);
    let below = if t.h24 { t.date } else { `${half(t.h)}  ${t.date}` };
    c.text(below, 80, 122, 13);
}

fn card(c, text, x, look) {
    c.gradient(0, 36, 0, 124, "#43474f", "#33363d");
    c.fill_rect(x, 36, 62, 88, 10);
    c.color(look.fg);
    c.text(text, x + 31, 80, 42, "Cantarell Heavy");
    // where it folds
    c.color("#1b1d21");
    c.fill_rect(x, 79, 62, 2, 0);
}

fn flip(c, t, look) {
    card(c, hour(t.h, t.h24), 15, look);
    card(c, two(t.m), 83, look);
    if !t.h24 {
        c.color(look.accent);
        c.text(half(t.h), 80, 140, 12);
    }
}

fn ring(c, radius, part, color) {
    c.color(color, 0.2);
    c.arc(80, 80, radius, 0, 360, 10);
    c.color(color);
    c.arc(80, 80, radius, 0, part * 360, 10);
}

fn rings(c, t, look) {
    ring(c, 64, t.s / 60.0, "#ff5d4f");
    ring(c, 51, t.minute / 360.0, "#ffc247");
    ring(c, 38, t.hour / 360.0, "#3ecf8e");
    c.color(look.fg);
    c.text(`${hour(t.h, t.h24)}:${two(t.m)}`, 80, 80, 17);
}

// "it's / twenty-five / past / three", to the nearest five minutes
fn words(c, t, look) {
    let names = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];
    let parts = ["", "five", "ten", "quarter", "twenty", "twenty-five", "half"];
    let five = (t.h * 60 + t.m + 2) / 5;
    let m = five % 12;
    let h = five / 12;
    let lines = if m == 0 {
        ["it’s", names[h % 12], "o’clock"]
    } else if m <= 6 {
        ["it’s", parts[m], "past", names[h % 12]]
    } else {
        ["it’s", parts[12 - m], "to", names[(h + 1) % 12]]
    };
    let y = 80 - (lines.len() - 1) * 14;
    for (line, i) in lines {
        // the small words step back
        let small = line == "it’s" || line == "past" || line == "to" || line == "o’clock";
        if small { c.color(look.fg, 0.5); } else { c.color(look.accent); }
        c.label(line, 20, y + i * 28, 136, 24, "Cantarell Bold");
    }
}

// The colours of a face; one that is not known is classic.
fn look(face) {
    switch face {
        "numerals" => #{ from: "#ffffff", to: "#eceef2", fg: "#1c1e22", accent: "#f26b1d" },
        "minimal" => #{ from: "#17181b", to: "#0c0d0f", fg: "#ffffff", accent: "#ffb238" },
        "digital" => #{ from: "#14857b", to: "#0c4a50", fg: "#ffffff", accent: "#ffd166" },
        "flip" => #{ from: "#24262b", to: "#17181c", fg: "#f2f2f0", accent: "#ffb238" },
        "rings" => #{ from: "#14161d", to: "#090a0e", fg: "#ffffff", accent: "#3ecf8e" },
        "words" => #{ from: "#fbf5e9", to: "#f1e6d2", fg: "#3d2f23", accent: "#b8420f" },
        _ => #{ from: "#22304f", to: "#0d1424", fg: "#ffffff", accent: "#ff5d4f" },
    }
}

fn dial(c, face, t, look) {
    switch face {
        "numerals" => numerals(c, t, look),
        "minimal" => minimal(c, t, look),
        "digital" => digital(c, t, look),
        "flip" => flip(c, t, look),
        "rings" => rings(c, t, look),
        "words" => words(c, t, look),
        _ => classic(c, t, look),
    }
}

// ---- next to the face ----------------------------------------------------

// The next alarm of the coming day, then the cities: at most `most`.
fn entries(ctx, t, most) {
    let out = [];
    if ctx.data == () { return out; }
    let unix = ctx.now.unix;
    if ctx.data.alarms != () {
        for a in ctx.data.alarms {
            if a.at > unix && a.at <= unix + 86400 {
                out.push(#{ time: a.time, name: a.name, note: "", alarm: true });
                break;
            }
        }
    }
    if ctx.data.worlds != () {
        for w in ctx.data.worlds {
            if out.len() >= most { break; }
            // the clocks there may change: [from when, seconds from UTC]
            let offset = 0;
            for o in w.offsets {
                if o[0] <= unix { offset = o[1]; }
            }
            let there = unix + offset;
            // 1970 began on a Thursday
            let days = ((there / 86400 + 3) % 7 + 8 - ctx.now.weekday) % 7;
            let note = switch days { 1 => " +1", 6 => " −1", _ => "" };
            out.push(#{ time: clock(there / 3600 % 24, there / 60 % 60, t.h24), name: w.name, note: note, alarm: false });
        }
    }
    out
}

fn entry(c, e, x, y, width, t, look) {
    let time = if t.h24 { 46 } else { 68 };
    c.color(if e.alarm { look.accent } else { look.fg });
    c.label(e.time, x, y, time, 15, "Cantarell Bold");
    c.color(look.fg, 0.7);
    // a long name must not push the other day off
    let name = e.name;
    let most = (width - time) / 8 - 3;
    if e.note != "" && name.len() > most {
        name = name.sub_string(0, most) + "…";
    }
    c.label(name + e.note, x + time, y, width - time, 14);
}

fn face(ctx) {
    let face = if ctx.data != () && ctx.data.faces != () { ctx.data.faces[ctx.size] } else { () };
    if face != () { return face; }
    // as the defaults in Settings
    switch ctx.size { "medium" => "digital", "large" => "numerals", _ => "classic" }
}

fn widget(c, ctx) {
    let t = time(ctx);
    let face = face(ctx);
    let look = look(face);
    c.gradient(0, 0, 0, ctx.height, look.from, look.to);
    c.fill_rect(0, 0, ctx.width, ctx.height, 0);

    if ctx.size == "small" {
        dial(c, face, t, look);
    } else if ctx.size == "medium" {
        c.save();
        c.translate(4, 0);
        dial(c, face, t, look);
        c.restore();
        let list = entries(ctx, t, 4);
        if list.is_empty() {
            c.color(look.accent);
            c.text(ctx.now.format("%A"), 246, 42, 17);
            c.color(look.fg);
            c.text(`${ctx.now.day}`, 246, 82, 48, "Cantarell Heavy");
            c.color(look.fg, 0.7);
            c.text(ctx.now.format("%B"), 246, 120, 15);
        } else {
            let y = 80 - list.len() * 13;
            c.color(look.accent);
            c.label(ctx.now.format("%A %-d"), 176, y, 146, 15, "Cantarell Bold");
            for (e, i) in list {
                entry(c, e, 176, y + 28 + i * 25, 146, t, look);
            }
        }
    } else {
        let list = entries(ctx, t, 4);
        c.save();
        c.translate(168 - 80 * 1.45, 6);
        c.scale(1.45);
        dial(c, face, t, look);
        c.restore();
        c.color(look.accent);
        c.text(ctx.now.format("%A, %-d %B"), 168, if list.is_empty() { 280 } else { 254 }, 17);
        for (e, i) in list {
            let x = if i % 2 == 0 { 20 } else { 174 };
            entry(c, e, x, 284 + i / 2 * 25, 146, t, look);
        }
    }
}

// ---- the icon, on the face without hands ---------------------------------

fn icon(c, ctx) {
    let t = time(ctx);
    c.color("#16233f");
    hand(c, 64, 64, t.hour, 24, 0, 7);
    hand(c, 64, 64, t.minute, 34, 0, 5.5);
    c.color("#ff5d4f");
    hand(c, 64, 64, t.second, 37, 10, 2.2);
    c.fill_circle(64, 64, 4.2);
}
