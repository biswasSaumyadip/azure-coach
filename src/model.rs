use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub struct CourseFile {
    pub title: String,
    pub phases: Vec<PhaseMeta>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PhaseMeta {
    pub id: u8,
    pub title: String,
    pub goal: String,
    pub why: String,
    pub hours: String,
    pub badge: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Lesson {
    pub id: String,
    pub phase: u8,
    pub title: String,
    /// Ties the file to the roadmap. Only tests/coverage.rs reads it.
    #[allow(dead_code)]
    pub roadmap_heading: String,
    #[serde(default = "default_true")]
    pub must_do: bool,
    #[serde(default)]
    pub optional: bool,
    #[serde(default = "default_xp")]
    pub xp: u32,
    #[serde(default)]
    pub steps: Vec<Step>,
}

fn default_true() -> bool {
    true
}

fn is_false(value: &bool) -> bool {
    !*value
}
fn default_xp() -> u32 {
    40
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Step {
    pub kind: StepKind,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub help: Vec<CommandHelp>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hint: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub look_for: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub check: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub fail_hint: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub explain: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub depth: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub stack: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub question: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pass2_body: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub pass3_body: String,
    /// True when the command is supposed to fail. The error is the lesson.
    #[serde(default, skip_serializing_if = "is_false")]
    pub intentional_fail: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CommandHelp {
    pub cmd: String,
    pub what: String,
    pub why: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    Mission,
    Lab,
    Break,
    Look,
    Explain,
    Check,
    Question,
    Notes,
    Teardown,
    Read,
}

impl StepKind {
    pub fn label(self) -> &'static str {
        match self {
            StepKind::Mission => "Mission",
            StepKind::Lab => "Lab",
            StepKind::Break => "Break it",
            StepKind::Look => "Look",
            StepKind::Explain => "What just happened",
            StepKind::Check => "Check",
            StepKind::Question => "After the break",
            StepKind::Notes => "Your words",
            StepKind::Teardown => "Tear down",
            StepKind::Read => "Read after",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Mcq {
    pub lesson: String,
    pub difficulty: u8,
    pub prompt: String,
    pub choices: Vec<String>,
    pub answer: usize,
    pub explain: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct McqFile {
    #[serde(default)]
    pub questions: Vec<Mcq>,
}

#[derive(Clone, Debug)]
pub struct Course {
    pub title: String,
    pub phases: Vec<PhaseMeta>,
    pub lessons: Vec<Lesson>,
    pub mcqs: Vec<Mcq>,
}

impl Course {
    pub fn lesson_index(&self, id: &str) -> Option<usize> {
        self.lessons.iter().position(|l| l.id == id)
    }

    pub fn phase_meta(&self, id: u8) -> Option<&PhaseMeta> {
        self.phases.iter().find(|p| p.id == id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Progress {
    pub pass: u8,
    pub current_lesson: String,
    pub current_step: usize,
    pub completed: Vec<String>,
    pub xp: u32,
    pub streak: u32,
    pub last_study: String,
    pub notes: Vec<Note>,
    pub hints_used: u32,
    pub badges: Vec<String>,
    #[serde(default)]
    pub mcq_streak: u32,
    #[serde(default)]
    pub mcq_best_streak: u32,
    #[serde(default)]
    pub mcq_correct: u32,
    #[serde(default)]
    pub mcq_answered: u32,
    #[serde(default)]
    pub cursors: Vec<Cursor>,
    #[serde(default)]
    pub recalls: Vec<Note>,
    #[serde(default)]
    pub reviews: Vec<Review>,
}

/// A missed question waiting to come back. `due` is a UTC Unix day number.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Review {
    pub prompt: String,
    pub stage: u8,
    pub due: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cursor {
    pub key: String,
    pub step: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Note {
    pub key: String,
    pub text: String,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            pass: 1,
            current_lesson: "0.1".into(),
            current_step: 0,
            completed: Vec::new(),
            xp: 0,
            streak: 0,
            last_study: String::new(),
            notes: Vec::new(),
            hints_used: 0,
            badges: Vec::new(),
            mcq_streak: 0,
            mcq_best_streak: 0,
            mcq_correct: 0,
            mcq_answered: 0,
            cursors: Vec::new(),
            recalls: Vec::new(),
            reviews: Vec::new(),
        }
    }
}

impl Progress {
    pub fn done_key(pass: u8, lesson_id: &str) -> String {
        format!("{pass}:{lesson_id}")
    }

    pub fn is_done(&self, pass: u8, lesson_id: &str) -> bool {
        let key = Self::done_key(pass, lesson_id);
        self.completed.iter().any(|k| k == &key)
    }

    pub fn note(&self, key: &str) -> &str {
        self.notes
            .iter()
            .find(|n| n.key == key)
            .map(|n| n.text.as_str())
            .unwrap_or("")
    }

    pub fn set_note(&mut self, key: String, text: String) {
        set_entry(&mut self.notes, key, text);
    }

    pub fn cursor_key(pass: u8, lesson_id: &str) -> String {
        format!("{pass}:{lesson_id}")
    }

    pub fn saved_step(&self, pass: u8, lesson_id: &str) -> usize {
        let key = Self::cursor_key(pass, lesson_id);
        self.cursors
            .iter()
            .find(|c| c.key == key)
            .map(|c| c.step)
            .unwrap_or(0)
    }

    pub fn set_saved_step(&mut self, pass: u8, lesson_id: &str, step: usize) {
        let key = Self::cursor_key(pass, lesson_id);
        if let Some(c) = self.cursors.iter_mut().find(|c| c.key == key) {
            c.step = step;
        } else {
            self.cursors.push(Cursor { key, step });
        }
    }

    pub fn recall(&self, key: &str) -> &str {
        self.recalls
            .iter()
            .find(|n| n.key == key)
            .map(|n| n.text.as_str())
            .unwrap_or("")
    }

    pub fn set_recall(&mut self, key: String, text: String) {
        set_entry(&mut self.recalls, key, text);
    }
}

fn set_entry(entries: &mut Vec<Note>, key: String, text: String) {
    if let Some(n) = entries.iter_mut().find(|n| n.key == key) {
        n.text = text;
    } else {
        entries.push(Note { key, text });
    }
}

pub fn pass_name(pass: u8) -> &'static str {
    match pass {
        1 => "Comfort",
        2 => "Fluency",
        3 => "Depth",
        _ => "Comfort",
    }
}
