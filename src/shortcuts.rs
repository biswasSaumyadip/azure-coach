use std::fs;
use std::path::{Path, PathBuf};

use eframe::egui::{Key, Modifiers};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Back,
    Forward,
    Learn,
    Quiz,
    Notes,
    Glossary,
    References,
    LeftoverScan,
    ShortcutSettings,
    LessonPrimary,
    ToggleHint,
    CopyCommand,
    PrevStep,
    NextStep,
    QuizChoice1,
    QuizChoice2,
    QuizChoice3,
    QuizChoice4,
    QuizConfirm,
    StartPractice,
}

impl Action {
    pub const ALL: [Action; 20] = [
        Action::Back,
        Action::Forward,
        Action::Learn,
        Action::Quiz,
        Action::Notes,
        Action::Glossary,
        Action::References,
        Action::LeftoverScan,
        Action::ShortcutSettings,
        Action::LessonPrimary,
        Action::ToggleHint,
        Action::CopyCommand,
        Action::PrevStep,
        Action::NextStep,
        Action::QuizChoice1,
        Action::QuizChoice2,
        Action::QuizChoice3,
        Action::QuizChoice4,
        Action::QuizConfirm,
        Action::StartPractice,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::Back => "Back",
            Action::Forward => "Forward",
            Action::Learn => "Open Learn",
            Action::Quiz => "Open Quiz",
            Action::Notes => "Open Notes",
            Action::Glossary => "Open Glossary",
            Action::References => "Open References",
            Action::LeftoverScan => "Open leftover scan",
            Action::ShortcutSettings => "Open keyboard shortcuts",
            Action::LessonPrimary => "Lesson: check, Next, or Finish",
            Action::ToggleHint => "Show or hide Hint",
            Action::CopyCommand => "Copy the current command",
            Action::PrevStep => "Previous step",
            Action::NextStep => "Next step, if Next is allowed",
            Action::QuizChoice1 => "Quiz: choose 1",
            Action::QuizChoice2 => "Quiz: choose 2",
            Action::QuizChoice3 => "Quiz: choose 3",
            Action::QuizChoice4 => "Quiz: choose 4",
            Action::QuizConfirm => "Quiz: check answer or continue",
            Action::StartPractice => "Start practice quiz",
        }
    }

    pub fn group(self) -> &'static str {
        match self {
            Action::Back
            | Action::Forward
            | Action::Learn
            | Action::Quiz
            | Action::Notes
            | Action::Glossary
            | Action::References
            | Action::LeftoverScan
            | Action::ShortcutSettings => "Move around",
            Action::LessonPrimary
            | Action::ToggleHint
            | Action::CopyCommand
            | Action::PrevStep
            | Action::NextStep => "Lesson",
            _ => "Quiz",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    pub key: String,
}

impl Chord {
    pub fn new(ctrl: bool, shift: bool, alt: bool, key: Key) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            key: key_name(key).to_string(),
        }
    }

    pub fn display(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        parts.push(pretty_key(&self.key).to_string());
        parts.join("+")
    }

    fn matches(&self, key: Key, modifiers: Modifiers) -> bool {
        self.key == key_name(key)
            && self.ctrl == (modifiers.ctrl || modifiers.command)
            && self.shift == modifiers.shift
            && self.alt == modifiers.alt
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Binding {
    action: Action,
    chord: Chord,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    bindings: Vec<Binding>,
}

#[derive(Clone, Debug)]
pub struct Keymap {
    chords: Vec<(Action, Chord)>,
}

impl Default for Keymap {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Keymap {
    pub fn defaults() -> Self {
        Self {
            chords: Action::ALL
                .into_iter()
                .map(|action| (action, default_chord(action)))
                .collect(),
        }
    }

    pub fn chord(&self, action: Action) -> &Chord {
        self.chords
            .iter()
            .find(|(item, _)| *item == action)
            .map(|(_, chord)| chord)
            .expect("every action has a binding")
    }

    pub fn display(&self, action: Action) -> String {
        self.chord(action).display()
    }

    pub fn action_for(&self, key: Key, modifiers: Modifiers) -> Option<Action> {
        self.chords
            .iter()
            .find(|(_, chord)| chord.matches(key, modifiers))
            .map(|(action, _)| *action)
    }

    pub fn set(&mut self, action: Action, chord: Chord) -> Result<(), String> {
        if chord.key.is_empty() {
            return Err("That key cannot be used.".into());
        }
        if let Some((other, _)) = self
            .chords
            .iter()
            .find(|(item, existing)| *item != action && existing == &chord)
        {
            return Err(format!(
                "{} is already used by {}.",
                chord.display(),
                other.label()
            ));
        }
        if let Some((_, existing)) = self.chords.iter_mut().find(|(item, _)| *item == action) {
            *existing = chord;
        } else {
            self.chords.push((action, chord));
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        *self = Self::defaults();
    }
}

pub fn shortcuts_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("AzureCoach").join("shortcuts.json")
}

pub fn load_from(path: &Path) -> Keymap {
    let mut map = Keymap::defaults();
    let Ok(text) = fs::read_to_string(path) else {
        return map;
    };
    let Ok(file) = serde_json::from_str::<File>(&text) else {
        return map;
    };
    for binding in file.bindings {
        let _ = map.set(binding.action, binding.chord);
    }
    map
}

pub fn save_to(path: &Path, map: &Keymap) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file = File {
        bindings: map
            .chords
            .iter()
            .map(|(action, chord)| Binding {
                action: *action,
                chord: chord.clone(),
            })
            .collect(),
    };
    let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

pub fn chord_from_event(key: Key, modifiers: Modifiers) -> Option<Chord> {
    if key == Key::Escape {
        return None;
    }
    Some(Chord::new(
        modifiers.ctrl || modifiers.command,
        modifiers.shift,
        modifiers.alt,
        key,
    ))
}

fn default_chord(action: Action) -> Chord {
    match action {
        Action::Back => Chord::new(false, false, true, Key::ArrowLeft),
        Action::Forward => Chord::new(false, false, true, Key::ArrowRight),
        Action::Learn => Chord::new(true, false, false, Key::Num1),
        Action::Quiz => Chord::new(true, false, false, Key::Num2),
        Action::Notes => Chord::new(true, false, false, Key::Num3),
        Action::Glossary => Chord::new(true, false, false, Key::Num4),
        Action::References => Chord::new(true, false, false, Key::Num5),
        Action::LeftoverScan => Chord::new(true, false, false, Key::Num6),
        Action::ShortcutSettings => Chord::new(true, false, false, Key::Comma),
        Action::LessonPrimary => Chord::new(true, false, false, Key::Enter),
        Action::ToggleHint => Chord::new(true, false, false, Key::H),
        Action::CopyCommand => Chord::new(true, true, false, Key::C),
        Action::PrevStep => Chord::new(true, false, false, Key::OpenBracket),
        Action::NextStep => Chord::new(true, false, false, Key::CloseBracket),
        Action::QuizChoice1 => Chord::new(false, false, false, Key::Num1),
        Action::QuizChoice2 => Chord::new(false, false, false, Key::Num2),
        Action::QuizChoice3 => Chord::new(false, false, false, Key::Num3),
        Action::QuizChoice4 => Chord::new(false, false, false, Key::Num4),
        Action::QuizConfirm => Chord::new(false, false, false, Key::Enter),
        Action::StartPractice => Chord::new(false, false, false, Key::P),
    }
}

fn key_name(key: Key) -> &'static str {
    match key {
        Key::ArrowLeft => "ArrowLeft",
        Key::Enter => "Enter",
        Key::Comma => "Comma",
        Key::OpenBracket => "OpenBracket",
        Key::CloseBracket => "CloseBracket",
        Key::Num1 => "Num1",
        Key::Num2 => "Num2",
        Key::Num3 => "Num3",
        Key::Num4 => "Num4",
        Key::Num5 => "Num5",
        Key::Num6 => "Num6",
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        other => other.name(),
    }
}

fn pretty_key(key: &str) -> &str {
    match key {
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Comma" => ",",
        "OpenBracket" => "[",
        "CloseBracket" => "]",
        "Num1" => "1",
        "Num2" => "2",
        "Num3" => "3",
        "Num4" => "4",
        "Num5" => "5",
        "Num6" => "6",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_unique() {
        let map = Keymap::defaults();
        let mut seen = Vec::new();
        for action in Action::ALL {
            let chord = map.chord(action).clone();
            assert!(
                !seen.contains(&chord),
                "duplicate default for {}",
                action.label()
            );
            seen.push(chord);
        }
    }

    #[test]
    fn rejects_a_duplicate_binding() {
        let mut map = Keymap::defaults();
        let err = map
            .set(Action::Learn, map.chord(Action::Quiz).clone())
            .unwrap_err();
        assert!(err.contains("Open Quiz"));
    }

    #[test]
    fn round_trip_keeps_a_custom_binding() {
        let dir = std::env::temp_dir().join(format!("azure-coach-shortcuts-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("shortcuts.json");
        let mut map = Keymap::defaults();
        map.set(Action::Learn, Chord::new(true, true, false, Key::L))
            .unwrap();
        save_to(&path, &map).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded.display(Action::Learn), "Ctrl+Shift+L");
        let _ = fs::remove_dir_all(&dir);
    }
}
