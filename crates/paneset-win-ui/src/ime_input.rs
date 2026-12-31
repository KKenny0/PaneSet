#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositionState {
    pub text: String,
    pub cursor_chars: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKey {
    Backspace,
    Enter,
    Escape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchAction {
    Noop,
    Changed,
    SwallowedByIme,
    Submit,
    Dismiss,
}

/// Pure single-line IME-safe search buffer.
/// While `composition` is `Some`, `Enter` and `Escape` belong to the OS IME so Chinese
/// Pinyin confirmation never submits or closes the HUD prematurely.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchInputState {
    committed: String,
    composition: Option<CompositionState>,
    ime_session: bool,
}

impl SearchInputState {
    pub fn committed(&self) -> &str {
        &self.committed
    }

    pub fn composition(&self) -> Option<&CompositionState> {
        self.composition.as_ref()
    }

    pub fn is_composing(&self) -> bool {
        self.ime_session || self.composition.is_some()
    }

    pub fn display_text(&self) -> String {
        match &self.composition {
            Some(comp) => format!("{}{}", self.committed, comp.text),
            None => self.committed.clone(),
        }
    }

    pub fn filter_query(&self) -> &str {
        &self.committed
    }

    pub fn is_empty(&self) -> bool {
        self.committed.is_empty() && self.composition.is_none()
    }

    pub fn start_composition(&mut self) {
        self.ime_session = true;
        self.composition = Some(CompositionState {
            text: String::new(),
            cursor_chars: 0,
        });
    }

    pub fn update_composition(&mut self, text: String, cursor_chars: usize) {
        if text.is_empty() {
            self.composition = None;
            return;
        }
        let len = text.chars().count();
        self.composition = Some(CompositionState {
            text,
            cursor_chars: cursor_chars.min(len),
        });
    }

    pub fn commit_composition(&mut self, result: &str) -> bool {
        let filtered: String = result.chars().filter(|c| !c.is_control()).collect();
        self.composition = None;
        if filtered.is_empty() {
            return false;
        }
        self.committed.push_str(&filtered);
        true
    }

    pub fn end_composition(&mut self) {
        self.ime_session = false;
        self.composition = None;
    }

    pub fn on_char(&mut self, ch: char) -> bool {
        if self.is_composing() {
            return false;
        }
        if ch == '\x08' {
            return self.committed.pop().is_some();
        }
        if ch.is_control() {
            return false;
        }
        self.committed.push(ch);
        true
    }

    pub fn on_key(&mut self, key: SearchKey) -> SearchAction {
        if self.is_composing() {
            return SearchAction::SwallowedByIme;
        }
        match key {
            SearchKey::Backspace => {
                if self.committed.pop().is_some() {
                    SearchAction::Changed
                } else {
                    SearchAction::Noop
                }
            }
            SearchKey::Enter => SearchAction::Submit,
            SearchKey::Escape => SearchAction::Dismiss,
        }
    }

    pub fn clear(&mut self) -> bool {
        let had = !self.is_empty();
        self.committed.clear();
        self.end_composition();
        had
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ime_composition_blocks_premature_enter_and_escape_then_commits_chinese() {
        let mut input = SearchInputState::default();
        assert!(input.on_char('W'));
        assert_eq!(input.committed(), "W");

        input.start_composition();
        input.update_composition("wei'xin".into(), 7);
        assert!(input.is_composing());
        assert_eq!(input.display_text(), "Wwei'xin");
        assert_eq!(input.filter_query(), "W");

        assert_eq!(input.on_key(SearchKey::Enter), SearchAction::SwallowedByIme);
        assert_eq!(
            input.on_key(SearchKey::Escape),
            SearchAction::SwallowedByIme
        );
        assert!(!input.on_char('x'));

        assert!(input.commit_composition("微信"));
        assert!(input.is_composing());
        input.end_composition();
        assert!(!input.is_composing());
        assert_eq!(input.committed(), "W微信");
        assert_eq!(input.filter_query(), "W微信");

        assert_eq!(input.on_key(SearchKey::Enter), SearchAction::Submit);
        assert_eq!(input.on_key(SearchKey::Backspace), SearchAction::Changed);
        assert_eq!(input.committed(), "W微");
        assert_eq!(input.on_key(SearchKey::Escape), SearchAction::Dismiss);
    }

    #[test]
    fn empty_ime_update_waits_for_composition_end_before_shortcuts() {
        let mut input = SearchInputState::default();
        input.start_composition();
        input.update_composition("ni".into(), 2);
        assert!(input.is_composing());

        assert!(input.commit_composition("你"));
        input.update_composition(String::new(), 0);
        assert!(input.is_composing());
        assert_eq!(input.on_key(SearchKey::Enter), SearchAction::SwallowedByIme);
        input.end_composition();
        assert!(!input.is_composing());
        assert_eq!(input.committed(), "你");
        assert_eq!(input.on_key(SearchKey::Escape), SearchAction::Dismiss);
        assert_eq!(input.on_key(SearchKey::Enter), SearchAction::Submit);
    }
}
