//! The palette is one set of tokens naming both their values through
//! `light-dark()`, and the quiet text in it is measured rather than eyeballed.
//! This keeps the measurement: it reads the `:root` tokens out of the sheet,
//! resolves each for both schemes the way the browser does, and holds the pairs
//! that carry text or a control's edge to WCAG 2.x — 4.5:1 for text, 3:1 for a
//! non-text boundary (1.4.11) — so a token edit that drops a pair under the
//! line fails here before anyone squints at a screenshot.

use std::collections::BTreeMap;

/// The two sheets every shell links, in the order it links them: the tokens
/// live in the first, the rules that paint with them (the button) in the
/// second, so they are read as the one cascade the browser sees.
const SHEETS: [&str; 2] = ["../../web/src/theme.css", "../../web/src/styles.css"];

/// The AA floor for text (WCAG 1.4.3).
const TEXT: f64 = 4.5;
/// The floor for a non-text boundary — an input's border (WCAG 1.4.11).
const NON_TEXT: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scheme {
    Light,
    Dark,
}

const SCHEMES: [Scheme; 2] = [Scheme::Light, Scheme::Dark];

/// An sRGB colour with straight (not premultiplied) alpha, channels 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Color {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

impl Color {
    const TRANSPARENT: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };

    fn hex(text: &str) -> Option<Color> {
        let digits = text.strip_prefix('#')?;
        let channel = |i: usize| -> Option<f64> {
            match digits.len() {
                6 => u8::from_str_radix(&digits[2 * i..2 * i + 2], 16)
                    .ok()
                    .map(|v| f64::from(v) / 255.0),
                3 => u8::from_str_radix(&digits[i..i + 1], 16)
                    .ok()
                    .map(|v| f64::from(v * 17) / 255.0),
                _ => None,
            }
        };
        Some(Color {
            r: channel(0)?,
            g: channel(1)?,
            b: channel(2)?,
            a: 1.0,
        })
    }

    /// `color-mix(in srgb, self p, other 1-p)`: the sRGB interpolation is
    /// premultiplied, which is what makes mixing with `transparent` keep the
    /// colour and scale only the alpha (CSS Color 5 §2.2).
    fn mix(self, p: f64, other: Color) -> Color {
        let a = self.a * p + other.a * (1.0 - p);
        if a == 0.0 {
            return Color::TRANSPARENT;
        }
        let channel = |x: f64, y: f64| (x * self.a * p + y * other.a * (1.0 - p)) / a;
        Color {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
            a,
        }
    }

    /// Painted over an opaque backdrop: what the eye, and the ratio, get.
    fn over(self, backdrop: Color) -> Color {
        let channel = |x: f64, y: f64| x * self.a + y * (1.0 - self.a);
        Color {
            r: channel(self.r, backdrop.r),
            g: channel(self.g, backdrop.g),
            b: channel(self.b, backdrop.b),
            a: 1.0,
        }
    }

    /// `filter: brightness(k)`: every channel scaled, clamped (Filter
    /// Effects §9.1 — the shorthand functions work in sRGB).
    fn brightness(self, k: f64) -> Color {
        let channel = |x: f64| (x * k).min(1.0);
        Color {
            r: channel(self.r),
            g: channel(self.g),
            b: channel(self.b),
            a: self.a,
        }
    }

    /// WCAG 2.x relative luminance of an opaque colour.
    fn luminance(self) -> f64 {
        fn linear(c: f64) -> f64 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }
}

/// WCAG 2.x contrast ratio between two colours painted over `backdrop`.
fn contrast(fore: Color, back: Color, backdrop: Color) -> f64 {
    let (l1, l2) = (
        fore.over(backdrop).luminance(),
        back.over(backdrop).luminance(),
    );
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// The `:root` block's custom properties, raw, in declaration order.
struct Tokens(BTreeMap<String, String>);

impl Tokens {
    fn parse(css: &str) -> Tokens {
        let start = css
            .find(":root {")
            .expect("the sheet opens its palette with `:root {`");
        let block = &css[start + ":root {".len()..];
        let block = &block[..block.find("\n}").expect("the :root block closes")];
        let block = strip_comments(block);
        let mut tokens = BTreeMap::new();
        for declaration in block.split(';') {
            let Some((name, value)) = declaration.split_once(':') else {
                continue;
            };
            let name = name.trim();
            if name.starts_with("--") {
                tokens.insert(
                    name.to_string(),
                    value.split_whitespace().collect::<Vec<_>>().join(" "),
                );
            }
        }
        Tokens(tokens)
    }

    /// A token's value under one scheme, every reference followed.
    fn resolve(&self, name: &str, scheme: Scheme) -> Color {
        let value = self
            .0
            .get(name)
            .unwrap_or_else(|| panic!("the sheet declares {name}"));
        self.eval(value, scheme)
    }

    fn eval(&self, value: &str, scheme: Scheme) -> Color {
        let value = value.trim();
        if value == "transparent" {
            return Color::TRANSPARENT;
        }
        if let Some(color) = Color::hex(value) {
            return color;
        }
        let (function, args) =
            call(value).unwrap_or_else(|| panic!("a colour this test can read, not {value:?}"));
        match function {
            "var" => self.resolve(args[0], scheme),
            "light-dark" => match scheme {
                Scheme::Light => self.eval(args[0], scheme),
                Scheme::Dark => self.eval(args[1], scheme),
            },
            "color-mix" => {
                assert_eq!(
                    args[0], "in srgb",
                    "the sheet mixes in sRGB, the space this test interpolates in: {value}"
                );
                let (first, p) = weighted(args[1]);
                let (second, q) = weighted(args[2]);
                // One weight given: the other is its complement (§2.2).
                let p = match (p, q) {
                    (Some(p), _) => p,
                    (None, Some(q)) => 1.0 - q,
                    (None, None) => 0.5,
                };
                self.eval(first, scheme).mix(p, self.eval(second, scheme))
            }
            other => panic!("a colour function this test can read, not {other}() in {value:?}"),
        }
    }
}

/// `name(a, b, c)` → the name and its top-level arguments.
fn call(value: &str) -> Option<(&str, Vec<&str>)> {
    let open = value.find('(')?;
    let inner = value[open + 1..].strip_suffix(')')?;
    let mut args = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(inner[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim());
    Some((&value[..open], args))
}

/// A `color-mix` component: the colour and its percentage, if it names one.
fn weighted(arg: &str) -> (&str, Option<f64>) {
    match arg.rsplit_once(' ') {
        Some((color, percent)) if percent.ends_with('%') => {
            let p: f64 = percent.trim_end_matches('%').parse().expect("a percentage");
            (color, Some(p / 100.0))
        }
        _ => (arg, None),
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::new();
    let mut rest = css;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        let close = rest[open..].find("*/").expect("a comment closes") + open + 2;
        rest = &rest[close..];
    }
    out.push_str(rest);
    out
}

/// One property's value from the rule `selector { … }` — a rule that begins
/// a line, so `button {` is not found inside `.theme-switch button {`.
fn declared(css: &str, selector: &str, property: &str) -> String {
    let head = format!("\n{selector} {{");
    let start = css
        .find(&head)
        .unwrap_or_else(|| panic!("the sheet has a rule for `{selector}`"))
        + head.len();
    let block = &css[start..];
    let block = strip_comments(&block[..block.find('}').expect("the rule closes")]);
    block
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(name, _)| name.trim() == property)
        .map(|(_, value)| value.trim().to_string())
        .unwrap_or_else(|| panic!("`{selector}` declares {property}"))
}

struct Sheet {
    css: String,
    tokens: Tokens,
}

impl Sheet {
    fn read() -> Sheet {
        let css: String = SHEETS
            .iter()
            .map(|sheet| {
                let path = format!("{}/{sheet}", env!("CARGO_MANIFEST_DIR"));
                std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("{sheet} is readable: {e}"))
            })
            .collect::<Vec<_>>()
            .join("\n");
        let tokens = Tokens::parse(&css);
        Sheet { css, tokens }
    }

    fn token(&self, name: &str, scheme: Scheme) -> Color {
        self.tokens.resolve(name, scheme)
    }

    /// The ratio of a token painted on another, both over the page.
    fn ratio(&self, fore: &str, back: &str, scheme: Scheme) -> f64 {
        let page = self.token("--bg", scheme);
        contrast(self.token(fore, scheme), self.token(back, scheme), page)
    }
}

fn assert_at_least(what: &str, scheme: Scheme, ratio: f64, floor: f64) {
    println!("{scheme:?}: {what} {ratio:.2}:1 (floor {floor}:1)");
    assert!(
        ratio >= floor,
        "{scheme:?}: {what} measures {ratio:.2}:1, under {floor}:1"
    );
}

/// Every call to action is text on `--accent`; it has to read in both
/// schemes, and still read while the hover filter brightens the whole
/// button, text included.
#[test]
fn button_text_reads_on_the_accent_in_both_schemes() {
    let sheet = Sheet::read();
    let text = declared(&sheet.css, "button", "color");
    let hover = declared(&sheet.css, "button:hover", "filter");
    let (function, args) = call(&hover).expect("the hover is a filter function");
    assert_eq!(
        function, "brightness",
        "the hover filter is brightness(): {hover}"
    );
    let k: f64 = args[0].parse().expect("a brightness factor");
    for scheme in SCHEMES {
        let page = sheet.token("--bg", scheme);
        let text = sheet.tokens.eval(&text, scheme);
        let accent = sheet.token("--accent", scheme);
        assert_at_least(
            "button text on --accent",
            scheme,
            contrast(text, accent, page),
            TEXT,
        );
        assert_at_least(
            "button text on --accent, hovered",
            scheme,
            contrast(text.brightness(k), accent.brightness(k), page),
            TEXT,
        );
    }
}

/// Error and warning lines are text on the page.
#[test]
fn error_text_reads_on_the_page_in_both_schemes() {
    let sheet = Sheet::read();
    for scheme in SCHEMES {
        assert_at_least(
            "--error on --bg",
            scheme,
            sheet.ratio("--error", "--bg", scheme),
            TEXT,
        );
    }
}

/// The border is where an input, a select and the invite-link box end: a
/// non-text boundary that has to be findable (WCAG 1.4.11).
#[test]
fn the_border_marks_an_edge_on_the_page_in_both_schemes() {
    let sheet = Sheet::read();
    for scheme in SCHEMES {
        assert_at_least(
            "--border on --bg",
            scheme,
            sheet.ratio("--border", "--bg", scheme),
            NON_TEXT,
        );
    }
}

/// The quiet text — the header row, the notice, every secondary line — is
/// still text, and small text at that.
#[test]
fn quiet_text_reads_on_the_page_in_both_schemes() {
    let sheet = Sheet::read();
    for scheme in SCHEMES {
        assert_at_least(
            "--quiet on --bg",
            scheme,
            sheet.ratio("--quiet", "--bg", scheme),
            TEXT,
        );
    }
}

/// The arithmetic against the published reference points: white on black
/// is 21:1, a colour on itself 1:1, and the mix with transparent is what
/// the sheet's comment on `--quiet` measured by hand.
#[test]
fn the_ratio_matches_the_reference_points() {
    let white = Color::hex("#fff").unwrap();
    let black = Color::hex("#000").unwrap();
    assert!((contrast(white, black, white) - 21.0).abs() < 1e-9);
    assert!((contrast(white, white, white) - 1.0).abs() < 1e-9);
    // WCAG's own worked example: #777 on white is 4.48:1.
    let grey = Color::hex("#777").unwrap();
    assert!((contrast(grey, white, white) - 4.48).abs() < 0.01);
    // A 70% mix with transparent over white is 70% of the way to the colour.
    let mixed = black.mix(0.7, Color::TRANSPARENT).over(white);
    assert!((mixed.r - 0.3).abs() < 1e-9, "{mixed:?}");
}
