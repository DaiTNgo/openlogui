//! The app-wide library of Saved Scopes (`saved_scopes.json` in the config
//! folder, next to `highlight_templates.json`): a Scope's column and text
//! conditions kept under a name, per Log Format (openspec `main-view-scope`).
//! A Saved Scope never holds the SOURCE ticks: those belong to the Log Space.
//! No nsh in here.
//!
//! [`SavedScopeStore`] is plain data with its operations (tested on its own);
//! the free functions at the end hold the one copy of the process, read at
//! first use and written atomically after every change.

use crate::files::config_file::{self, Cached, ConfigFile, Named, PerFormat};
use crate::hl_template::FormatKey;
use crate::scope::{SOURCE_COLUMN, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type ScopeId = u64;

/// One named Scope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedScope {
    pub id: ScopeId,
    pub name: String,
    /// Its conditions, without the SOURCE column.
    pub scope: Scope,
}

/// The Saved Scopes of one format and which one is ★.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatScopes {
    pub default: Option<ScopeId>,
    pub scopes: Vec<SavedScope>,
}

impl Named for SavedScope {
    fn id(&self) -> u64 {
        self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
}

impl PerFormat for FormatScopes {
    type Item = SavedScope;
    fn items(&self) -> &[SavedScope] {
        &self.scopes
    }
    fn default_slot(&mut self) -> &mut Option<u64> {
        &mut self.default
    }
    fn default_of(&self) -> Option<u64> {
        self.default
    }
}

/// Why a Saved Scope cannot be named so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    Duplicate,
}

impl std::fmt::Display for NameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NameError::Empty => f.write_str("Type a name for the Saved Scope"),
            NameError::Duplicate => f.write_str("Another Saved Scope of this format has that name"),
        }
    }
}

/// A deleted Saved Scope with where it was, to give back to [`SavedScopeStore::restore`] (Undo).
#[derive(Clone, Debug, PartialEq)]
pub struct DeletedScope {
    pub key: FormatKey,
    pub saved: SavedScope,
    pub index: usize,
    pub was_default: bool,
}

/// The Saved Scopes of every format (and Auto-detect).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedScopeStore {
    /// By [`FormatKey::as_str`].
    pub formats: BTreeMap<String, FormatScopes>,
    next_id: ScopeId,
}

/// `scope` as a Saved Scope keeps it: the active conditions, no SOURCE, turned on.
fn without_sources(scope: &Scope) -> Scope {
    Scope { columns: scope.columns.iter().filter(|c| c.is_active() && c.condition.column != SOURCE_COLUMN).cloned().collect(), patterns: scope.patterns.clone(), off: false }
}

impl SavedScopeStore {
    /// The library at `path`; empty when there is none yet or it cannot be read.
    pub fn load(path: &Path) -> Self {
        let mut s: Self = ConfigFile::at(path, "saved scopes").read_json().unwrap_or_default();
        s.fix();
        s
    }

    /// A failure is logged.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        ConfigFile::at(path, "saved scopes").save_json(self)
    }

    /// Counters past every id in use, a ★ that exists.
    fn fix(&mut self) {
        let max = self.formats.values().flat_map(|f| f.scopes.iter().map(|s| s.id)).max().unwrap_or(0);
        self.next_id = self.next_id.max(max);
        config_file::fix_defaults(&mut self.formats);
    }

    pub fn scopes(&self, key: &FormatKey) -> &[SavedScope] {
        config_file::items_of(&self.formats, key.as_str())
    }

    pub fn default_id(&self, key: &FormatKey) -> Option<ScopeId> {
        config_file::default_id(&self.formats, key.as_str())
    }

    /// The ★ Saved Scope of `key`.
    pub fn default_scope(&self, key: &FormatKey) -> Option<&SavedScope> {
        let id = self.default_id(key)?;
        self.scopes(key).iter().find(|s| s.id == id)
    }

    pub fn get(&self, id: ScopeId) -> Option<&SavedScope> {
        self.formats.values().flat_map(|f| f.scopes.iter()).find(|s| s.id == id)
    }

    fn key_of(&self, id: ScopeId) -> Option<String> {
        config_file::key_of(&self.formats, id).map(str::to_string)
    }

    pub fn name_is_free(&self, key: &FormatKey, name: &str, except: Option<ScopeId>) -> bool {
        config_file::name_is_free(&self.formats, key.as_str(), name, except)
    }

    /// The saved one whose conditions `scope` has now (sources aside), for the ✓ in the list.
    pub fn matching(&self, key: &FormatKey, scope: &Scope) -> Option<ScopeId> {
        let now = without_sources(scope);
        self.scopes(key).iter().find(|s| s.scope == now).map(|s| s.id)
    }

    /// Saves `scope` under `name` for `key`; the first one of a format is not made ★ by itself.
    pub fn create(&mut self, key: &FormatKey, name: &str, scope: &Scope) -> Result<ScopeId, NameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        if !self.name_is_free(key, name, None) {
            return Err(NameError::Duplicate);
        }
        self.next_id += 1;
        let id = self.next_id;
        self.formats.entry(key.as_str().to_string()).or_default().scopes.push(SavedScope { id, name: name.to_string(), scope: without_sources(scope) });
        Ok(id)
    }

    /// Overwrite: the conditions of `id` become `scope`'s; returns the ones it had (for Undo).
    pub fn overwrite(&mut self, id: ScopeId, scope: &Scope) -> Option<Scope> {
        let k = self.key_of(id)?;
        let s = self.formats.get_mut(&k)?.scopes.iter_mut().find(|s| s.id == id)?;
        Some(std::mem::replace(&mut s.scope, without_sources(scope)))
    }

    /// Renames `id`; returns the old name.
    pub fn rename(&mut self, id: ScopeId, name: &str) -> Result<String, NameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(NameError::Empty);
        }
        let k = self.key_of(id).ok_or(NameError::Empty)?;
        let key = FormatKey::from(k.clone());
        if !self.name_is_free(&key, name, Some(id)) {
            return Err(NameError::Duplicate);
        }
        let s = self.formats.get_mut(&k).and_then(|f| f.scopes.iter_mut().find(|s| s.id == id)).ok_or(NameError::Empty)?;
        Ok(std::mem::replace(&mut s.name, name.to_string()))
    }

    /// Makes `id` the ★ of its format (the one before loses it); returns the ★ it replaced.
    pub fn set_default(&mut self, id: ScopeId) -> Option<Option<ScopeId>> {
        let k = self.key_of(id)?;
        let f = self.formats.get_mut(&k)?;
        Some(f.default.replace(id))
    }

    /// Takes the ★ of `key` away; whether there was one.
    pub fn clear_default(&mut self, key: &FormatKey) -> bool {
        self.formats.get_mut(key.as_str()).is_some_and(|f| f.default.take().is_some())
    }

    pub fn delete(&mut self, id: ScopeId) -> Option<DeletedScope> {
        let k = self.key_of(id)?;
        let f = self.formats.get_mut(&k)?;
        let index = f.scopes.iter().position(|s| s.id == id)?;
        let saved = f.scopes.remove(index);
        let was_default = f.default == Some(id);
        if was_default {
            f.default = None;
        }
        Some(DeletedScope { key: FormatKey::from(k), saved, index, was_default })
    }

    pub fn restore(&mut self, d: DeletedScope) {
        let f = self.formats.entry(d.key.as_str().to_string()).or_default();
        let at = d.index.min(f.scopes.len());
        if d.was_default {
            f.default = Some(d.saved.id);
        }
        f.scopes.insert(at, d.saved);
    }
}

// ─── The library of the process ──────────────────────────────────────────────

pub fn store_path() -> PathBuf {
    config_file::path("saved_scopes.json")
}

static STORE: Cached<SavedScopeStore> = Cached::new();

pub fn with<R>(f: impl FnOnce(&SavedScopeStore) -> R) -> R {
    STORE.with(store_path(), SavedScopeStore::load, |_, s| f(s))
}

/// The Scope a new Log Space reading with `key` starts on: the ★ Saved Scope of the format, else none.
pub fn starting(key: &FormatKey) -> Scope {
    with(|s| s.default_scope(key).map(|d| d.scope.clone())).unwrap_or_default()
}

/// Changes the library with `f`, then writes it when it changed (a failure is logged as a warning).
pub fn update<R>(f: impl FnOnce(&mut SavedScopeStore) -> R) -> R {
    STORE.with(store_path(), SavedScopeStore::load, |path, store| {
        let before = store.clone();
        let out = f(store);
        if *store != before {
            let _ = store.save_to(path);
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::ValueState;

    fn logcat() -> FormatKey {
        FormatKey::Format("builtin-logcat".to_string())
    }

    fn json_lines() -> FormatKey {
        FormatKey::Format("builtin-json".to_string())
    }

    fn quiet() -> Scope {
        let mut s = Scope::default();
        s.set_value("tag", "chatty", ValueState::Hide);
        s.set_value("tag", "BufferQueue", ValueState::Hide);
        s.set_value(SOURCE_COLUMN, "worker.log", ValueState::Hide);
        s
    }

    #[test]
    fn a_saved_scope_keeps_the_conditions_but_not_the_source_ticks() {
        let mut st = SavedScopeStore::default();
        let id = st.create(&logcat(), "Quiet system", &quiet()).unwrap();
        let saved = st.get(id).unwrap();
        assert_eq!(saved.scope.value_state("tag", "chatty"), ValueState::Hide);
        assert_eq!(saved.scope.value_state(SOURCE_COLUMN, "worker.log"), ValueState::Off);
        // It is of its format only.
        assert_eq!(st.scopes(&logcat()).len(), 1);
        assert!(st.scopes(&json_lines()).is_empty());
    }

    /// Noise like a heartbeat is the same in every log of a format: a Saved Scope carries the hidden patterns,
    /// and a library read from disk gives them back (change `line-patterns`).
    #[test]
    fn a_saved_scope_carries_its_hidden_patterns() {
        let mut scope = quiet();
        let template = crate::pattern::template::Template::from_text("heartbeat ok seq=∅");
        scope.hide_pattern(template.clone());
        let mut st = SavedScopeStore::default();
        let id = st.create(&logcat(), "Quiet system", &scope).unwrap();
        assert_eq!(st.get(id).unwrap().scope.patterns, vec![template.clone()]);
        let again: SavedScopeStore = serde_json::from_str(&serde_json::to_string(&st).unwrap()).unwrap();
        assert_eq!(again.get(id).unwrap().scope.patterns, vec![template]);
        // Applied to another view it brings the pattern, and leaves the sources alone.
        let mut view = Scope::default();
        view.replace_but_sources(&again.get(id).unwrap().scope, |_| true);
        assert_eq!(view.patterns.len(), 1);
    }

    #[test]
    fn names_are_unique_within_a_format_and_not_blank() {
        let mut st = SavedScopeStore::default();
        let id = st.create(&logcat(), "Quiet", &quiet()).unwrap();
        assert_eq!(st.create(&logcat(), "  quiet ", &quiet()), Err(NameError::Duplicate));
        assert_eq!(st.create(&logcat(), "   ", &quiet()), Err(NameError::Empty));
        assert!(st.create(&json_lines(), "Quiet", &quiet()).is_ok(), "another format may reuse it");
        let other = st.create(&logcat(), "Loud", &Scope::default()).unwrap();
        assert_eq!(st.rename(other, "QUIET"), Err(NameError::Duplicate));
        assert_eq!(st.rename(id, "Quiet"), Ok("Quiet".to_string()), "its own name is fine");
        assert_eq!(st.rename(other, "Mid"), Ok("Loud".to_string()));
    }

    #[test]
    fn one_default_per_format_and_deleting_it_and_undoing_puts_it_back() {
        let mut st = SavedScopeStore::default();
        let a = st.create(&logcat(), "A", &quiet()).unwrap();
        let b = st.create(&logcat(), "B", &Scope::default()).unwrap();
        assert_eq!(st.default_id(&logcat()), None, "the first one is not ★ by itself");
        assert_eq!(st.set_default(a), Some(None));
        assert_eq!(st.set_default(b), Some(Some(a)));
        assert_eq!(st.default_scope(&logcat()).unwrap().name, "B");
        let gone = st.delete(b).unwrap();
        assert!(gone.was_default && st.default_id(&logcat()).is_none());
        st.restore(gone);
        assert_eq!(st.default_id(&logcat()), Some(b));
        assert_eq!(st.scopes(&logcat()).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert!(st.clear_default(&logcat()) && !st.clear_default(&logcat()));
    }

    #[test]
    fn overwrite_gives_back_the_old_conditions_and_matching_ignores_sources() {
        let mut st = SavedScopeStore::default();
        let id = st.create(&logcat(), "Quiet", &quiet()).unwrap();
        assert_eq!(st.matching(&logcat(), &quiet()), Some(id));
        let mut more = quiet();
        more.set_value("tag", "Other", ValueState::Hide);
        assert_eq!(st.matching(&logcat(), &more), None);
        let before = st.overwrite(id, &more).unwrap();
        assert_eq!(before.value_state("tag", "Other"), ValueState::Off);
        assert_eq!(st.matching(&logcat(), &more), Some(id));
    }

    #[test]
    fn a_saved_scope_keeps_the_conditions_it_can_read() {
        let dir = std::env::temp_dir().join(format!("log_nsh_saved_scope_tokens_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("saved_scopes.json");
        let mut st = SavedScopeStore::default();
        let mut scope = Scope::default();
        scope.hide_pattern(crate::pattern::template::Template::from_text("heartbeat ok seq=∅"));
        let id = st.create(&logcat(), "Quiet", &scope).unwrap();
        // As saved today, plus a condition with a token this version does not know.
        let mut json = serde_json::to_value(&st).unwrap();
        let formats = json["formats"].as_object_mut().unwrap();
        let patterns = formats.values_mut().next().unwrap()["scopes"][0]["scope"]["patterns"].as_array_mut().unwrap();
        patterns.push(serde_json::json!([{ "Later": "x" }]));
        std::fs::write(&path, json.to_string()).unwrap();
        let back = SavedScopeStore::load(&path);
        assert_eq!(back.get(id).unwrap().scope, scope);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_library_is_written_and_read_again_with_its_ids_past_the_ones_in_use() {
        let dir = std::env::temp_dir().join(format!("log_nsh_saved_scopes_{}", std::process::id()));
        let path = dir.join("saved_scopes.json");
        let mut st = SavedScopeStore::default();
        let a = st.create(&logcat(), "Quiet", &quiet()).unwrap();
        st.set_default(a);
        st.save_to(&path).unwrap();
        let mut back = SavedScopeStore::load(&path);
        assert_eq!(back, st);
        let b = back.create(&logcat(), "Next", &Scope::default()).unwrap();
        assert!(b > a);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
