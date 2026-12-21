//! The themes on offer: nsh theme files, and the Catalog that reads them (ticket 14, "Final design").
//!
//! A theme is a **family** (log_nsh, One, Ayu, Gruvbox...) in one file in nsh's own theme format
//! (`{ "name", "cssVars": { "theme", "light", "dark" } }`, read by `nsh_base::Theme::from_json_lenient`):
//! the 31 shadcn names and every token of the app, in a `light` and a `dark` half. The built-in files are
//! `assets/themes/<family>.json`, `include_str!`ed; see the `README.md` there for the file format and how to
//! add a family. The file also keeps what the app adds to nsh's format (nsh ignores these keys):
//!
//! - `"appearances"`: `"light"` or `"dark"` for a family with one appearance only (both halves hold its
//!   colors); absent: both.
//! - `"names"`: the names of the default variant of each side (`{ "light": "One Light", "dark": "One Dark" }`;
//!   absent: `"<family> Light"` / `"<family> Dark"`).
//! - `"variants"`: extra choices under the family (Gruvbox Dark Hard): `{ "name", "appearance", "cssVars" }`,
//!   the `cssVars` holding the half of its appearance.
//!
//! The user's themes are the `.json` files of the themes folder (`theme_ui::user_dir`), read again each
//! time the list opens, in BOTH formats: an nsh file as it is, a Zed theme file converted in memory by
//! `log_core::zed_theme::import` (the one thing that is left of Zed themes at run time).
//!
//! What a file leaves out falls back to nsh's default theme (`from_json_lenient`); what nsh cannot read in it
//! is logged (`log::warn!`) and kept in [`Catalog::ignored`]. A file that is no theme at all is in
//! [`Catalog::errors`] and Settings says so.

use crate::kit::tokens;
use log_core::zed_theme::import;
pub use log_core::zed_theme::DEFAULT_THEME;
use nsh_base::Theme;
use nsh_core::prelude::*;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The built-in families, in the order the list shows them ("log_nsh" first of all).
pub const BUILT_IN: [(&str, &str); 4] = [
    ("log_nsh.json", include_str!("../../assets/themes/log_nsh.json")),
    ("one.json", include_str!("../../assets/themes/one.json")),
    ("ayu.json", include_str!("../../assets/themes/ayu.json")),
    ("gruvbox.json", include_str!("../../assets/themes/gruvbox.json")),
];

/// Where a theme comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeSource {
    BuiltIn,
    File(PathBuf),
}

/// Which sides of a [`Family`] exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearances {
    Both,
    LightOnly,
    DarkOnly,
}

/// One theme of a [`Family`]: its name and its Tokens. A default variant holds the whole file (both
/// halves); an extra one holds its own half, on the side it is `dark` for.
#[derive(Debug, Clone)]
pub struct Variant {
    pub name: String,
    pub dark: bool,
    pub source: ThemeSource,
    tokens: Arc<Tokens>,
}

impl PartialEq for Variant {
    fn eq(&self, o: &Self) -> bool {
        self.name == o.name && self.dark == o.dark && self.source == o.source && Arc::ptr_eq(&self.tokens, &o.tokens)
    }
}

impl Variant {
    /// The Tokens of this variant (the half of its appearance is the one that counts).
    pub fn tokens(&self) -> &Tokens {
        &self.tokens
    }
}

/// A theme family (One, Ayu, Gruvbox...): its light and its dark variants. The first variant of a side
/// is its default; the others (Gruvbox Hard and Soft, Ayu Mirage) are extra choices under the family. At
/// least one side is not empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Family {
    pub name: String,
    pub light: Vec<Variant>,
    pub dark: Vec<Variant>,
}

impl Family {
    /// Which sides have a variant.
    pub fn appearances(&self) -> Appearances {
        match (self.light.is_empty(), self.dark.is_empty()) {
            (false, true) => Appearances::LightOnly,
            (true, false) => Appearances::DarkOnly,
            _ => Appearances::Both,
        }
    }

    /// The default variant of the asked side; the other side's default when that side is empty.
    pub fn pick(&self, dark: bool) -> &Variant {
        let (side, other) = if dark { (&self.dark, &self.light) } else { (&self.light, &self.dark) };
        side.first().or_else(|| other.first()).expect("a family has a variant")
    }

    /// The variants of the asked side (empty when that side does not exist).
    pub fn variants(&self, dark: bool) -> &[Variant] {
        if dark { &self.dark } else { &self.light }
    }

    /// The Tokens that show `light` in the light appearance and `dark` in the dark one: what
    /// `tokens::apply` sets. The default variants are the family's file as it is, so `set_tokens` of
    /// it is exactly what `Theme::into_tokens` of the file gives.
    pub fn tokens(&self, light: &Variant, dark: &Variant) -> Tokens {
        if Arc::ptr_eq(&light.tokens, &dark.tokens) {
            return (*light.tokens).clone();
        }
        let mut t = (*light.tokens).clone();
        for n in tokens::all_names() {
            if let (Some(l), Some(d)) = (light.tokens.color(&n), dark.tokens.color(&n)) {
                t.set_color(&n, AdaptiveColor::new(l.light, d.dark));
            }
        }
        t
    }

    /// The Tokens of the default variants of both sides.
    pub fn default_tokens(&self) -> Tokens {
        self.tokens(self.pick(false), self.pick(true))
    }
}

/// The built-in log_nsh Theme's Tokens (both halves), parsed once. The app's own tokens (`syn-key`, `ghost`, ...) are
/// not in nsh's default theme, and `set_tokens` lands after the window's first build: an app token the Tokens in use
/// do not set reads this value (`AppTheme`, `Palette`), so a read never fails and nothing has to check first.
pub fn builtin_tokens() -> &'static Tokens {
    static TOKENS: std::sync::OnceLock<Tokens> = std::sync::OnceLock::new();
    TOKENS.get_or_init(|| {
        let (file, json) = BUILT_IN[0];
        match parse_nsh(json, &ThemeSource::BuiltIn, None) {
            Ok((family, _)) => family.default_tokens(),
            Err(why) => panic!("built-in theme file {file}: {why}"),
        }
    })
}

/// Every theme on offer, with what went wrong reading the user's files.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    /// `(file name, why)` of each user file that could not be read.
    pub errors: Vec<(String, String)>,
    /// `(theme name, file name)` of each user theme a built-in one of the same name hides.
    pub shadowed: Vec<(String, String)>,
    /// `(file name, what)` nsh left out of a file (a typo, a newer nsh's key): the file still applies.
    pub ignored: Vec<(String, String)>,
    families: Vec<Family>,
}

impl Catalog {
    /// The built-in families, and the `.json` files of `user_dir` (when given).
    pub fn load(user_dir: Option<&Path>) -> Catalog {
        let mut c = Catalog::default();
        for (file, json) in BUILT_IN {
            match parse_nsh(json, &ThemeSource::BuiltIn, c.families.first().map(Family::default_tokens).as_ref()) {
                Ok((f, ignored)) => {
                    c.ignored.extend(ignored.into_iter().map(|w| (file.to_string(), w)));
                    c.families.push(f);
                }
                Err(why) => panic!("built-in theme file {file}: {why}"),
            }
        }
        let Some(dir) = user_dir else { return c };
        let Ok(read) = std::fs::read_dir(dir) else { return c };
        let mut files: Vec<PathBuf> =
            read.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
        files.sort();
        let builtin = c.families.len();
        let base = c.families[0].default_tokens();
        for path in files {
            let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let source = ThemeSource::File(path.clone());
            let read = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|s| read_user_file(&s, &source, &base));
            match read {
                Err(why) => c.errors.push((file, why)),
                Ok((families, ignored)) => {
                    for w in ignored {
                        log::warn!("theme {file}: {w}, ignored");
                        c.ignored.push((file.clone(), w));
                    }
                    for f in families {
                        c.add_user_family(f, builtin, &file);
                    }
                }
            }
        }
        c
    }

    /// Adds `f` (of a user file) to the families: a variant whose name is taken is left out (and said
    /// when a built-in theme takes it); a family left with no variant is not added.
    fn add_user_family(&mut self, mut f: Family, builtin: usize, file: &str) {
        let taken = |c: &Catalog, n: &str| c.find(n).is_some() || c.families.iter().any(|x| x.name == n);
        let builtin_has = |c: &Catalog, n: &str| {
            c.families[..builtin].iter().any(|x| x.name == n || x.light.iter().chain(&x.dark).any(|v| v.name == n))
        };
        let drop_hidden = |c: &mut Catalog, side: &mut Vec<Variant>| {
            side.retain(|v| {
                if !taken(c, &v.name) {
                    return true;
                }
                if builtin_has(c, &v.name) {
                    c.shadowed.push((v.name.clone(), file.to_string()));
                }
                false
            });
        };
        let family_taken = self.families.iter().any(|x| x.name == f.name);
        if family_taken {
            if self.families[..builtin].iter().any(|x| x.name == f.name) {
                self.shadowed.push((f.name.clone(), file.to_string()));
            }
            return;
        }
        let (mut l, mut d) = (std::mem::take(&mut f.light), std::mem::take(&mut f.dark));
        drop_hidden(self, &mut l);
        drop_hidden(self, &mut d);
        f.light = l;
        f.dark = d;
        if !f.light.is_empty() || !f.dark.is_empty() {
            self.families.push(f);
        }
    }

    /// The variant named `name` (of any family).
    pub fn find(&self, name: &str) -> Option<&Variant> {
        self.families.iter().flat_map(|f| f.light.iter().chain(&f.dark)).find(|v| v.name == name)
    }

    /// The theme families, built-in first ("log_nsh" first of all), then the user's by file name. A user
    /// theme hidden by a built-in one of the same name (see `shadowed`) is not in them either.
    pub fn families(&self) -> &[Family] {
        &self.families
    }

    pub fn family(&self, name: &str) -> Option<&Family> {
        self.families.iter().find(|f| f.name == name)
    }
}

/// The families of a user file: an nsh theme file (has `cssVars`) is one, a Zed theme file
/// (`themes: [..]`) is converted in memory, one family per name in it.
fn read_user_file(json: &str, source: &ThemeSource, base: &Tokens) -> Result<(Vec<Family>, Vec<String>), String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not valid JSON: {e}"))?;
    if v.get("cssVars").is_some() {
        return parse_nsh(json, source, Some(base)).map(|(f, ignored)| (vec![f], ignored));
    }
    let mut families: Vec<Family> = Vec::new();
    for t in import(json)? {
        let tokens = Arc::new(tokens::to_tokens(&t.tokens, &t.tokens));
        let at = match families.iter().position(|f| f.name == t.family) {
            Some(i) => i,
            None => {
                families.push(Family { name: t.family.clone(), light: Vec::new(), dark: Vec::new() });
                families.len() - 1
            }
        };
        let f = &mut families[at];
        let side = if t.dark { &mut f.dark } else { &mut f.light };
        side.push(Variant { name: t.name, dark: t.dark, source: source.clone(), tokens });
    }
    Ok((families, Vec::new()))
}

/// Fills what a file leaves out from `base` (the built-in log_nsh family's Tokens): nsh falls back only for
/// the shadcn names, and an app token no file sets would panic at its first read. Per name: set in neither
/// half, it is `base`'s same half; set in one half only, the other half has the same value. `sides` are the
/// halves `css` is read for (a variant holds only its own side's).
fn fill(t: &mut Tokens, css: &Value, sides: &[bool], base: &Tokens) {
    for n in tokens::all_names() {
        let has = |dark: bool| css.get(if dark { "dark" } else { "light" }).and_then(|h| h.get(&n)).is_some();
        let Some(b) = base.color(&n) else { continue };
        if let [side] = sides {
            if !has(*side) {
                let h = if *side { b.dark } else { b.light };
                t.set_color(&n, AdaptiveColor::new(h, h));
            }
            continue;
        }
        match (has(false), has(true)) {
            (false, false) => t.set_color(&n, b),
            (false, true) => {
                if let Some(c) = t.color(&n) {
                    t.set_color(&n, AdaptiveColor::new(c.dark, c.dark));
                }
            }
            _ => {}
        }
    }
}

/// The family of one nsh theme file, and what nsh left out of it. With a `base`, a name the file leaves
/// out is the base's (see `fill`); the built-in log_nsh file is complete and has none.
pub fn parse_nsh(json: &str, source: &ThemeSource, base: Option<&Tokens>) -> Result<(Family, Vec<String>), String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("not valid JSON: {e}"))?;
    let name = v.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).ok_or("no \"name\"")?.to_string();
    if !v.get("cssVars").is_some_and(Value::is_object) {
        return Err("no \"cssVars\" object (an nsh theme file has `{ \"name\", \"cssVars\": { \"light\": {..}, \"dark\": {..} } }`)".into());
    }
    let appearances = match v.get("appearances").and_then(Value::as_str) {
        Some("light") => Appearances::LightOnly,
        Some("dark") => Appearances::DarkOnly,
        _ => Appearances::Both,
    };
    let default_name = |side: &str, dark: bool| {
        v.get("names").and_then(|n| n.get(side)).and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("{name} {}", if dark { "Dark" } else { "Light" }))
    };
    let (theme, mut ignored) = Theme::from_json_lenient(json).map_err(|e| e.0)?;
    let mut whole = theme.into_tokens();
    if let Some(b) = base {
        fill(&mut whole, &v["cssVars"], &[false, true], b);
    }
    let whole = Arc::new(whole);
    let mut f = Family { name: name.clone(), light: Vec::new(), dark: Vec::new() };
    if appearances != Appearances::DarkOnly {
        f.light.push(Variant { name: default_name("light", false), dark: false, source: source.clone(), tokens: whole.clone() });
    }
    if appearances != Appearances::LightOnly {
        f.dark.push(Variant { name: default_name("dark", true), dark: true, source: source.clone(), tokens: whole.clone() });
    }
    for (i, x) in v.get("variants").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let vname = x.get("name").and_then(Value::as_str).ok_or(format!("variant {} has no \"name\"", i + 1))?.to_string();
        let dark = match x.get("appearance").and_then(Value::as_str) {
            Some("dark") => true,
            Some("light") => false,
            _ => return Err(format!("variant \"{vname}\": \"appearance\" is not \"light\" or \"dark\"")),
        };
        let doc = serde_json::json!({ "name": vname, "cssVars": x.get("cssVars").cloned().unwrap_or(Value::Null) });
        let (t, ign) = Theme::from_json_lenient(&doc.to_string()).map_err(|e| format!("variant \"{vname}\": {}", e.0))?;
        ignored.extend(ign.into_iter().map(|w| format!("variant \"{vname}\": {w}")));
        let side = if dark { &mut f.dark } else { &mut f.light };
        let mut vt = t.into_tokens();
        if let Some(b) = base {
            fill(&mut vt, &x["cssVars"], &[dark], b);
        }
        side.push(Variant { name: vname, dark, source: source.clone(), tokens: Arc::new(vt) });
    }
    if f.light.is_empty() && f.dark.is_empty() {
        return Err("no variant".into());
    }
    Ok((f, ignored))
}
