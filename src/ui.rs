use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;

use eframe::egui::{
    self, Align, CollapsingHeader, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Ui,
};

use crate::check::{self, CheckResult};
use crate::coach;
use crate::content;
use crate::glossary;
use crate::mcq;
use crate::glossary::Term;
use crate::model::{pass_name, Course, Lesson, Mcq, Progress, Step, StepKind};
use crate::progress::{self, Loaded};
use crate::shortcuts::{self, Action, Keymap};
use crate::theme::{self, Palette, RADIUS};
use crate::vars;
use crate::widgets::{self as w, Answer, LessonMark, Tone};

const TEAM_QUESTIONS: &[&str] = &[
    "How do our pods get secrets: Key Vault CSI driver, Spring Cloud Azure Key Vault starter, or pipeline variables?",
    "Do our services use Workload Identity / Managed Identity, or connection strings and client secrets?",
    "Which ingress do we use in AKS, and is there an API Management in front of Spring Cloud Gateway?",
    "Is MySQL reached over private networking or public access with firewall rules?",
    "How do pipelines authenticate to Azure, and where are the pipeline YAML templates?",
    "Do we deploy with raw manifests, Helm, or Kustomize? Is there GitOps?",
    "Where do logs and traces go?",
    "How many environments are there, and how are they separated?",
    "Is infrastructure created by scripts or by hand in the portal?",
];

const REFERENCE_LINKS: &[(&str, &str)] = &[
    (
        "Azure CLI reference",
        "https://learn.microsoft.com/cli/azure/reference-index",
    ),
    (
        "kubectl on AKS",
        "https://learn.microsoft.com/azure/aks/learn/quick-kubernetes-deploy-cli",
    ),
    (
        "Azure built-in roles",
        "https://learn.microsoft.com/azure/role-based-access-control/built-in-roles",
    ),
    (
        "Spring Cloud Azure properties",
        "https://learn.microsoft.com/azure/developer/java/spring-framework/configuration-properties-all",
    ),
    (
        "Azure DevOps YAML schema",
        "https://learn.microsoft.com/azure/devops/pipelines/yaml-schema/",
    ),
];

/// Shortest answer accepted for an "after the break" question.
const MIN_ANSWER: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Learn,
    Lesson,
    Quiz,
    Cost,
    Journal,
    Refs,
    Glossary,
    Shortcuts,
}

struct QuizSession {
    lesson_id: String,
    questions: Vec<Mcq>,
    index: usize,
    selected: Option<usize>,
    revealed: bool,
    choices: Vec<String>,
    answer: usize,
    finish_lesson: bool,
}

struct Notice {
    tone: Tone,
    text: String,
    /// Stays until dismissed. Other notices go away on the next screen change.
    sticky: bool,
}

/// The place the current drafts were written for.
#[derive(Clone)]
struct DraftPlace {
    pass: u8,
    lesson: String,
    step: usize,
}

impl DraftPlace {
    fn note_key(&self) -> String {
        format!("{}:{}", self.pass, self.lesson)
    }

    fn recall_key(&self) -> String {
        format!("{}:{}:{}", self.pass, self.lesson, self.step)
    }
}

/// The one thing the learner can do next on a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum NextAction {
    RunCheck,
    Checking,
    Answer,
    Continue,
}

pub struct CoachApp {
    course: Option<Arc<Course>>,
    load_error: Option<String>,
    progress: Progress,
    /// None keeps everything in memory.
    save_path: Option<PathBuf>,
    screen: Screen,
    nav_stack: Vec<Screen>,
    nav_forward: Vec<Screen>,
    open_phase: Option<u8>,
    hint_open: bool,
    check: Option<CheckResult>,
    check_arrived: bool,
    check_rx: Option<Receiver<CheckResult>>,
    leftovers: Option<CheckResult>,
    leftover_rx: Option<Receiver<CheckResult>>,
    tools: Option<CheckResult>,
    tools_rx: Option<Receiver<CheckResult>>,
    draft_place: Option<DraftPlace>,
    note_draft: String,
    recall_draft: String,
    paste_draft: String,
    coach_notes: Vec<String>,
    glossary_query: String,
    glossary: Vec<Term>,
    notice: Option<Notice>,
    quiz: Option<QuizSession>,
    pending_jump: Option<u8>,
    shortcuts: Keymap,
    shortcut_path: Option<PathBuf>,
    rebinding: Option<Action>,
    admin_mode: bool,
    admin_ask: bool,
    lesson_edit: Option<Lesson>,
    glossary_alias_drafts: Vec<String>,
}

// State and actions.
impl CoachApp {
    pub fn new() -> Self {
        let path = progress::progress_path();
        let Loaded {
            progress,
            notice,
            can_save,
        } = progress::load_from(&path);
        let mut app = Self::with(content::load_course(), progress, can_save.then_some(path));
        app.shortcuts = shortcuts::load_from(&shortcuts::shortcuts_path());
        app.shortcut_path = can_save.then(shortcuts::shortcuts_path);
        app.notice = notice.map(|text| Notice {
            tone: Tone::Warn,
            text,
            sticky: true,
        });
        app
    }

    fn with(course: Result<Course, String>, progress: Progress, save_path: Option<PathBuf>) -> Self {
        let (course, load_error) = match course {
            Ok(c) => (Some(Arc::new(c)), None),
            Err(e) => (None, Some(e)),
        };
        let mut app = Self {
            course,
            load_error,
            progress,
            save_path,
            screen: Screen::Learn,
            nav_stack: Vec::new(),
            nav_forward: Vec::new(),
            open_phase: None,
            hint_open: false,
            check: None,
            check_arrived: false,
            check_rx: None,
            leftovers: None,
            leftover_rx: None,
            tools: None,
            tools_rx: None,
            draft_place: None,
            note_draft: String::new(),
            recall_draft: String::new(),
            paste_draft: String::new(),
            coach_notes: Vec::new(),
            glossary_query: String::new(),
            glossary: content::load_glossary().unwrap_or_default(),
            notice: None,
            quiz: None,
            pending_jump: None,
            shortcuts: Keymap::defaults(),
            shortcut_path: None,
            rebinding: None,
            admin_mode: false,
            admin_ask: false,
            lesson_edit: None,
            glossary_alias_drafts: Vec::new(),
        };
        app.open_phase = app.lesson().map(|l| l.phase);
        app.sync_reviews();
        app.load_drafts();
        app
    }

    fn sync_reviews(&mut self) {
        let Some(course) = &self.course else {
            return;
        };
        if mcq::prune_reviews(&mut self.progress.reviews, &course.mcqs) {
            self.persist();
        }
    }

    fn due_count(&self) -> usize {
        mcq::due_count(&self.progress.reviews, progress::unix_day())
    }

    fn poll_jobs(&mut self, ctx: &egui::Context) {
        if let Some(result) = poll(ctx, &mut self.check_rx, "Check stopped") {
            self.check = Some(result);
            self.check_arrived = true;
        }
        if let Some(result) = poll(ctx, &mut self.tools_rx, "Tool scan stopped") {
            self.tools = Some(result);
        }
        if let Some(result) = poll(ctx, &mut self.leftover_rx, "Scan stopped") {
            self.leftovers = Some(result);
        }
    }

    fn start_check(&mut self, check: String) {
        if self.check_rx.is_none() {
            self.check = None;
            self.check_rx = Some(run_in_background(move || check::run_check(&check)));
        }
    }

    fn say(&mut self, tone: Tone, text: impl Into<String>) {
        // Do not hide a save or recovery problem behind a routine message.
        if !self.notice.as_ref().is_some_and(|n| n.sticky) {
            self.notice = Some(Notice {
                tone,
                text: text.into(),
                sticky: false,
            });
        }
    }

    fn persist(&mut self) {
        if !self.progress.current_lesson.is_empty() {
            self.progress.set_saved_step(
                self.progress.pass,
                &self.progress.current_lesson.clone(),
                self.progress.current_step,
            );
        }
        let Some(path) = &self.save_path else {
            return;
        };
        if let Err(e) = progress::save_to(path, &self.progress) {
            self.notice = Some(Notice {
                tone: Tone::Bad,
                text: format!("Could not save progress: {e}"),
                sticky: true,
            });
        }
    }

    /// Copy the open drafts into progress, under the place they were written for.
    /// Returns true if anything changed.
    fn stash_drafts(&mut self) -> bool {
        let Some(place) = self.draft_place.clone() else {
            return false;
        };
        let changed = |saved: &str, draft: &str| {
            saved != draft && !(saved.is_empty() && draft.trim().is_empty())
        };
        let mut any = false;
        let key = place.note_key();
        if changed(self.progress.note(&key), &self.note_draft) {
            self.progress.set_note(key, self.note_draft.clone());
            any = true;
        }
        let key = place.recall_key();
        if changed(self.progress.recall(&key), &self.recall_draft) {
            self.progress.set_recall(key, self.recall_draft.clone());
            any = true;
        }
        any
    }

    fn save_drafts(&mut self) {
        if self.stash_drafts() {
            self.persist();
        }
    }

    fn load_drafts(&mut self) {
        let place = DraftPlace {
            pass: self.progress.pass,
            lesson: self.progress.current_lesson.clone(),
            step: self.progress.current_step,
        };
        self.note_draft = self.progress.note(&place.note_key()).to_string();
        self.recall_draft = self.progress.recall(&place.recall_key()).to_string();
        self.draft_place = Some(place);
    }

    /// The only way to change pass, lesson or step. Saves drafts first, and drops
    /// a running check so its result cannot land on another step.
    fn move_to(&mut self, pass: u8, lesson: &str, step: usize) {
        self.stash_drafts();
        let here = (self.progress.pass, self.progress.current_lesson.as_str(), self.progress.current_step);
        if here != (pass, lesson, step) {
            self.progress.pass = pass;
            self.progress.current_lesson = lesson.to_string();
            self.progress.current_step = step;
            self.reset_step();
            self.open_phase = self.lesson().map(|l| l.phase);
        }
        self.load_drafts();
        self.persist();
    }

    fn reset_step(&mut self) {
        self.hint_open = false;
        self.check = None;
        self.check_arrived = false;
        self.check_rx = None;
        self.coach_notes.clear();
        self.paste_draft.clear();
    }

    fn open_lesson(&mut self, id: &str) {
        let pass = self.progress.pass;
        self.move_to(pass, id, self.progress.saved_step(pass, id));
        self.go_to(Screen::Lesson);
    }

    fn go_to(&mut self, screen: Screen) {
        self.save_drafts();
        if self.screen == screen {
            return;
        }
        self.clear_passing_notice();
        self.nav_forward.clear();
        Self::push_nav(&mut self.nav_stack, self.screen);
        self.screen = screen;
    }

    fn push_nav(stack: &mut Vec<Screen>, screen: Screen) {
        stack.push(screen);
        if stack.len() > 24 {
            stack.remove(0);
        }
    }

    fn drop_finished_quiz(stack: &mut Vec<Screen>, quiz_open: bool) {
        if !quiz_open {
            stack.retain(|s| *s != Screen::Quiz);
        }
    }

    fn go_back(&mut self) {
        self.save_drafts();
        Self::drop_finished_quiz(&mut self.nav_stack, self.quiz.is_some());
        Self::drop_finished_quiz(&mut self.nav_forward, self.quiz.is_some());
        if let Some(prev) = self.nav_stack.pop() {
            self.clear_passing_notice();
            Self::push_nav(&mut self.nav_forward, self.screen);
            self.screen = prev;
        }
    }

    fn go_forward(&mut self) {
        self.save_drafts();
        Self::drop_finished_quiz(&mut self.nav_forward, self.quiz.is_some());
        if let Some(next) = self.nav_forward.pop() {
            self.clear_passing_notice();
            Self::push_nav(&mut self.nav_stack, self.screen);
            self.screen = next;
        }
    }

    fn clear_passing_notice(&mut self) {
        if self.notice.as_ref().is_some_and(|n| !n.sticky) {
            self.notice = None;
        }
    }

    fn lesson(&self) -> Option<&Lesson> {
        let course = self.course.as_ref()?;
        course
            .lessons
            .iter()
            .find(|l| l.id == self.progress.current_lesson)
            .or_else(|| course.lessons.first())
    }

    fn start_from_phase(&mut self, phase: u8) {
        self.pending_jump = None;
        let Some(course) = self.course.clone() else {
            return;
        };
        let Some(first) = course.lessons.iter().find(|lesson| lesson.phase == phase) else {
            return;
        };
        for lesson in course.lessons.iter().filter(|lesson| lesson.phase < phase) {
            let key = Progress::done_key(self.progress.pass, &lesson.id);
            if !self.progress.completed.contains(&key) {
                self.progress.completed.push(key);
                self.progress.xp = self.progress.xp.saturating_add(lesson.xp);
            }
            self.award_phase_badge(lesson.phase);
        }
        self.move_to(self.progress.pass, &first.id, 0);
        self.go_to(Screen::Lesson);
        self.say(
            Tone::Info,
            format!("Started at Phase {phase}. Earlier lessons are marked done for this pass."),
        );
    }

    fn pass_complete(&self, pass: u8) -> bool {
        self.course.as_ref().is_some_and(|course| {
            course
                .lessons
                .iter()
                .filter(|l| l.must_do && !l.optional)
                .all(|l| self.progress.is_done(pass, &l.id))
        })
    }

    fn is_phase_checkpoint(&self, lesson: &Lesson) -> bool {
        self.course.as_ref().is_some_and(|course| {
            course
                .lessons
                .iter()
                .rfind(|l| l.phase == lesson.phase)
                .is_some_and(|l| l.id == lesson.id)
        })
    }

    /// Every lesson in the phases finished on this pass.
    fn practice_lessons(&self) -> Vec<String> {
        let Some(course) = &self.course else {
            return Vec::new();
        };
        let finished: Vec<u8> = course
            .lessons
            .iter()
            .filter(|l| self.is_phase_checkpoint(l) && self.progress.is_done(self.progress.pass, &l.id))
            .map(|l| l.phase)
            .collect();
        course
            .lessons
            .iter()
            .filter(|l| finished.contains(&l.phase))
            .map(|l| l.id.clone())
            .collect()
    }

    fn pick_questions(&self, lesson_ids: &[String], count: usize) -> Vec<Mcq> {
        let Some(course) = &self.course else {
            return Vec::new();
        };
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        // The answer count moves on with every question, so the next quiz differs.
        let seed = mcq::seed_for(
            &format!("{}:{}", self.progress.pass, lesson_ids.join(",")),
            self.progress.mcq_answered,
        );
        mcq::pick_review(&course.mcqs, lesson_ids, level, count, seed)
    }

    fn start_phase_quiz(&mut self, lesson: &Lesson) {
        let phase_ids: Vec<String> = self
            .course
            .iter()
            .flat_map(|c| &c.lessons)
            .filter(|l| l.phase == lesson.phase)
            .map(|l| l.id.clone())
            .collect();
        let questions = self.pick_questions(&phase_ids, 5);
        if questions.is_empty() {
            self.finish_lesson(lesson);
            return;
        }
        self.quiz = Some(Self::session(lesson.id.clone(), questions, true, self.progress.mcq_streak));
        self.go_to(Screen::Quiz);
    }

    fn open_quiz_tab(&mut self) {
        // Return to a quiz that is already open instead of replacing it.
        if self.quiz.is_some() {
            self.go_to(Screen::Quiz);
            return;
        }
        self.sync_reviews();
        self.go_to(Screen::Quiz);
    }

    fn start_practice(&mut self) {
        self.sync_reviews();
        let lessons = self.practice_lessons();
        let today = progress::unix_day();
        if mcq::due_count(&self.progress.reviews, today) == 0 && lessons.is_empty() {
            self.say(Tone::Info, "Finish a phase first. The quiz covers what you have built.");
            return;
        }
        let Some(course) = &self.course else {
            return;
        };
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        let seed = mcq::seed_for(
            &format!("{}:{}", self.progress.pass, lessons.join(",")),
            self.progress.mcq_answered,
        );
        let questions = mcq::pick_practice(
            &course.mcqs,
            &self.progress.reviews,
            &lessons,
            level,
            5,
            seed,
            today,
        );
        if questions.is_empty() {
            self.say(Tone::Warn, "No quiz questions loaded.");
            return;
        }
        self.quiz = Some(Self::session(String::new(), questions, false, self.progress.mcq_streak));
    }

    fn session(lesson_id: String, questions: Vec<Mcq>, finish_lesson: bool, streak: u32) -> QuizSession {
        let first = &questions[0];
        let (choices, answer) = mcq::shuffled(first, mcq::seed_for(&first.prompt, streak));
        QuizSession {
            lesson_id,
            questions,
            index: 0,
            selected: None,
            revealed: false,
            choices,
            answer,
            finish_lesson,
        }
    }

    fn reveal_answer(&mut self) {
        let Some(quiz) = self.quiz.as_mut() else {
            return;
        };
        let Some(selected) = quiz.selected else {
            return;
        };
        if quiz.revealed {
            return;
        }
        quiz.revealed = true;
        let prompt = quiz.questions[quiz.index].prompt.clone();
        let correct = selected == quiz.answer;
        let progress = &mut self.progress;
        progress.mcq_answered = progress.mcq_answered.saturating_add(1);
        if correct {
            progress.mcq_correct = progress.mcq_correct.saturating_add(1);
            progress.mcq_streak = progress.mcq_streak.saturating_add(1);
            progress.mcq_best_streak = progress.mcq_best_streak.max(progress.mcq_streak);
            progress.xp = progress.xp.saturating_add(5);
        } else {
            progress.mcq_streak = 0;
        }
        mcq::apply_answer(&mut progress.reviews, &prompt, correct, progress::unix_day());
        self.persist();
    }

    fn advance_quiz(&mut self) {
        let Some(quiz) = self.quiz.as_mut() else {
            return;
        };
        if quiz.index + 1 < quiz.questions.len() {
            quiz.index += 1;
            quiz.selected = None;
            quiz.revealed = false;
            let next = &quiz.questions[quiz.index];
            let seed = mcq::seed_for(&next.prompt, self.progress.mcq_streak);
            (quiz.choices, quiz.answer) = mcq::shuffled(next, seed);
            return;
        }
        let finished = quiz.finish_lesson.then(|| quiz.lesson_id.clone());
        self.quiz = None;
        let lesson = finished.and_then(|id| {
            let course = self.course.as_ref()?;
            course.lessons.iter().find(|l| l.id == id).cloned()
        });
        match lesson {
            Some(lesson) => self.finish_lesson(&lesson),
            None => {}
        }
    }

    fn finish_lesson(&mut self, lesson: &Lesson) {
        let pass = self.progress.pass;
        let key = Progress::done_key(pass, &lesson.id);
        if !self.progress.completed.contains(&key) {
            self.progress.completed.push(key);
            let mut gained = lesson.xp;
            if pass == 3 && self.hint_open {
                gained = gained.saturating_sub(5);
            }
            self.progress.xp = self.progress.xp.saturating_add(gained);
        }
        progress::bump_streak(&mut self.progress);
        self.award_phase_badge(lesson.phase);
        let next = self.course.as_ref().and_then(|course| {
            let index = course.lesson_index(&lesson.id)?;
            course.lessons.get(index + 1).map(|l| l.id.clone())
        });
        match next {
            Some(id) => self.move_to(pass, &id, self.progress.saved_step(pass, &id)),
            None => {
                self.stash_drafts();
                self.reset_step();
                self.persist();
            }
        }
        self.go_to(Screen::Learn);
        if self.pass_complete(pass) && pass < 3 {
            self.say(
                Tone::Good,
                format!(
                    "Pass {pass} complete. Pass {} is unlocked when you are ready to go deeper.",
                    pass + 1
                ),
            );
        } else {
            self.say(Tone::Good, format!("Lesson {} finished.", lesson.id));
        }
    }

    fn award_phase_badge(&mut self, phase: u8) {
        let Some(course) = &self.course else {
            return;
        };
        let done = course
            .lessons
            .iter()
            .filter(|l| l.phase == phase && l.must_do && !l.optional)
            .all(|l| self.progress.is_done(self.progress.pass, &l.id));
        if !done {
            return;
        }
        if let Some(meta) = course.phase_meta(phase) {
            let badge = format!("P{} {}", self.progress.pass, meta.badge);
            if !self.progress.badges.contains(&badge) {
                self.progress.badges.push(badge);
            }
        }
    }

    fn next_action(&self, step: &Step) -> NextAction {
        if self.check_rx.is_some() {
            NextAction::Checking
        } else if has_live_check(step) && !self.check.as_ref().is_some_and(|c| c.ok) {
            NextAction::RunCheck
        } else if needs_answer(step) && self.recall_draft.trim().chars().count() < MIN_ANSWER {
            NextAction::Answer
        } else {
            NextAction::Continue
        }
    }
}

impl eframe::App for CoachApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_drafts();
    }
}

// Window chrome.
impl CoachApp {
    fn draw(&mut self, ctx: &egui::Context) {
        self.poll_jobs(ctx);
        if !ctx.input(|i| i.focused) {
            // The learner went to PowerShell. Keep what they typed.
            self.save_drafts();
        }
        self.handle_mouse_nav(ctx);
        self.handle_shortcuts(ctx);
        let p = theme::palette();
        egui::TopBottomPanel::top("top")
            .frame(Frame::new().fill(p.page).inner_margin(Margin::symmetric(20, 10)))
            .show(ctx, |ui| self.top_bar(ui, p));
        self.notice_bar(ctx, p);

        if self.screen == Screen::Lesson {
            egui::SidePanel::left("nav")
                .resizable(true)
                .default_width(284.0)
                .width_range(240.0..=360.0)
                .frame(Frame::new().fill(p.side).inner_margin(Margin {
                    left: 10,
                    right: 4,
                    top: 12,
                    bottom: 0,
                }))
                .show(ctx, |ui| self.nav(ui, p));
            egui::TopBottomPanel::bottom("step-actions")
                .frame(Frame::new().fill(p.page).inner_margin(Margin::symmetric(32, 12)))
                .show(ctx, |ui| self.step_actions(ui, p));
        }

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.page))
            .show(ctx, |ui| match self.screen {
                Screen::Learn => w::wide_page(ui, "learn", |ui| self.learn(ui, p)),
                Screen::Lesson => {
                    let at = &self.progress;
                    let id = (at.pass, at.current_lesson.clone(), at.current_step);
                    w::page(ui, id, |ui| self.lesson_view(ui, p));
                }
                Screen::Quiz => w::page(ui, "quiz", |ui| self.quiz_view(ui, p)),
                Screen::Cost => w::page(ui, "cost", |ui| self.cost(ui, p)),
                Screen::Journal => w::page(ui, "journal", |ui| self.journal(ui, p)),
                Screen::Refs => w::page(ui, "refs", |ui| refs(ui, p)),
                Screen::Glossary => w::wide_page(ui, "glossary", |ui| self.glossary_view(ui, p)),
                Screen::Shortcuts => w::page(ui, "shortcuts", |ui| self.shortcuts_view(ui, p)),
            });
        self.jump_confirm(ctx, p);
        self.admin_confirm(ctx, p);
    }

    fn top_bar(&mut self, ui: &mut Ui, p: Palette) {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.set_min_height(32.0);
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.label(w::heavy("Azure Coach", theme::SECTION));
            ui.add_space(8.0);
            let can_back = !self.nav_stack.is_empty();
            let can_forward = !self.nav_forward.is_empty();
            if w::circle_nav_button(
                ui,
                p,
                true,
                can_back,
                &format!(
                    "Back. {} or the mouse Back button.",
                    self.shortcuts.display(Action::Back)
                ),
            )
            .clicked()
            {
                self.go_back();
            }
            if w::circle_nav_button(
                ui,
                p,
                false,
                can_forward,
                &format!(
                    "Forward. {} or the mouse Forward button.",
                    self.shortcuts.display(Action::Forward)
                ),
            )
            .clicked()
            {
                self.go_forward();
            }
            ui.add_space(8.0);
            let learn_on = matches!(self.screen, Screen::Learn | Screen::Lesson);
            if w::tab(ui, p, learn_on, "Learn") {
                self.go_to(Screen::Learn);
            }
            if w::tab(ui, p, self.screen == Screen::Quiz, "Quiz") {
                self.open_quiz_tab();
            }
            if w::tab(ui, p, self.screen == Screen::Journal, "Notes") {
                self.go_to(Screen::Journal);
            }
            if w::tab(ui, p, self.screen == Screen::Glossary, "Glossary") {
                self.go_to(Screen::Glossary);
            }
            self.more_menu(ui, p);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.pass_menu(ui, p);
            });
        });
    }

    fn more_menu(&mut self, ui: &mut Ui, p: Palette) {
        let selected = matches!(self.screen, Screen::Refs | Screen::Cost | Screen::Shortcuts);
        // Keep the same face in both states so the button width does not jump.
        let title = if selected {
            RichText::new("More").color(p.accent).family(theme::semibold())
        } else {
            RichText::new("More").family(theme::semibold())
        };
        ui.menu_button(title, |ui| {
            ui.set_min_width(160.0);
            if ui.button("References").clicked() {
                self.go_to(Screen::Refs);
                ui.close_menu();
            }
            if ui.button("Leftover scan").clicked() {
                self.go_to(Screen::Cost);
                ui.close_menu();
            }
            if ui.button("Keyboard shortcuts").clicked() {
                self.go_to(Screen::Shortcuts);
                ui.close_menu();
            }
            ui.separator();
            let admin_label = if self.admin_mode {
                "Turn admin mode off"
            } else {
                "Admin: edit course text"
            };
            if ui.button(admin_label).clicked() {
                if self.admin_mode {
                    self.admin_mode = false;
                    self.lesson_edit = None;
                    self.glossary_alias_drafts.clear();
                    self.say(Tone::Info, "Admin mode is off. Lesson text is read-only again.");
                } else {
                    self.admin_ask = true;
                }
                ui.close_menu();
            }
        });
    }

    fn pass_menu(&mut self, ui: &mut Ui, p: Palette) {
        let current = self.progress.pass;
        ui.menu_button(format!("Pass {current}"), |ui| {
            ui.set_min_width(280.0);
            for pass in 1..=3 {
                let enabled = pass == 1 || current >= pass || self.pass_complete(pass - 1);
                let about = match pass {
                    1 => "Commands are shown. Learn the platform.",
                    2 => "Mission first. Open the hint if you stall.",
                    _ => "Mission only. Write the commands yourself.",
                };
                let label = format!("Pass {pass}  ·  {}", pass_name(pass));
                let button = egui::Button::new(label)
                    .selected(current == pass)
                    .corner_radius(CornerRadius::same(RADIUS));
                let response = ui.add_enabled(enabled, button);
                ui.label(w::small(p, about));
                if !enabled {
                    ui.label(w::small(p, format!("Finish Pass {} to unlock.", pass - 1)));
                }
                ui.add_space(4.0);
                if response.clicked() && pass != current {
                    let lesson = self.progress.current_lesson.clone();
                    self.move_to(pass, &lesson, 0);
                    ui.close_menu();
                }
            }
        });
    }

    fn notice_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(notice) = &self.notice else {
            return;
        };
        let mut dismiss = false;
        egui::TopBottomPanel::top("notice")
            .show_separator_line(false)
            .frame(Frame::new().fill(p.page).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 10,
                bottom: 10,
            }))
            .show(ctx, |ui| {
                w::message(ui, p, notice.tone, "", |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            dismiss = w::quiet_button(ui, p, "Dismiss").clicked();
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(egui::Label::new(&notice.text).wrap());
                            });
                        });
                    });
                });
            });
        if dismiss {
            self.notice = None;
        }
    }

    fn nav(&mut self, ui: &mut Ui, p: Palette) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.set_max_width(ui.available_width() - 6.0);
        if w::side_link(ui, p, "< All phases") {
            self.go_to(Screen::Learn);
        }
        let Some(course) = self.course.clone() else {
            ui.label(RichText::new("Course failed to load").color(p.danger));
            return;
        };
        let Some(lesson) = self.lesson().cloned() else {
            return;
        };
        let Some(phase) = course.phase_meta(lesson.phase) else {
            return;
        };
        let lessons = || course.lessons.iter().filter(|l| l.phase == phase.id);
        let done = lessons()
            .filter(|l| self.progress.is_done(self.progress.pass, &l.id))
            .count();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(w::heavy(&format!("{}. {}", phase.id, phase.title), 14.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(w::small(p, format!("{done}/{}", lessons().count())));
            });
        });
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("lessons")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 6.0);
                for item in lessons() {
                    if w::lesson_row(
                        ui,
                        p,
                        self.progress.current_lesson == item.id,
                        lesson_mark(&course, &self.progress, item),
                        &item.id,
                        &item.title,
                    ) {
                        self.open_lesson(&item.id);
                    }
                }
                ui.add_space(12.0);
            });
    }
}

// Lesson.
impl CoachApp {
    fn lesson_view(&mut self, ui: &mut Ui, p: Palette) {
        let Some(course) = self.course.clone() else {
            ui.label("No lesson loaded.");
            return;
        };
        let Some(lesson) = self.lesson().cloned() else {
            ui.label("No lesson loaded.");
            return;
        };
        if lesson.steps.is_empty() {
            ui.label("This lesson has no steps.");
            return;
        }
        let step_i = self.progress.current_step.min(lesson.steps.len() - 1);
        let step = &lesson.steps[step_i];
        let last = step_i + 1 == lesson.steps.len();
        let pass = self.progress.pass;

        let phase = course.phase_meta(lesson.phase).map_or("", |m| m.title.as_str());
        let optional = if lesson.optional { "  \u{00B7}  Optional" } else { "" };
        ui.label(w::small(p, format!("Lesson {}  \u{00B7}  {phase}{optional}", lesson.id)));
        w::title(ui, &lesson.title);
        ui.add_space(6.0);
        w::step_bar(ui, p, step_i, lesson.steps.len());
        ui.label(w::small(
            p,
            format!("Step {} of {}  \u{00B7}  {}", step_i + 1, lesson.steps.len(), step.kind.label()),
        ));

        if self.admin_mode {
            self.admin_banner(ui, p);
            self.admin_lesson_editor(ui, p, &lesson, step_i);
        }

        w::section(ui, &step.title);
        w::prose(ui, &step_body(step, pass));
        if !step.explain.is_empty() {
            ui.add_space(5.0);
            w::prose(ui, &step.explain);
        }
        if !step.stack.is_empty() && matches!(step.kind, StepKind::Explain | StepKind::Mission) {
            w::part(ui, "In your stack");
            ui.label(&step.stack);
        }
        if pass >= 2 && step.kind == StepKind::Explain {
            let depth = if step.depth.is_empty() {
                course.phase_meta(lesson.phase).map_or("", |m| m.why.as_str())
            } else {
                &step.depth
            };
            if !depth.is_empty() {
                w::part(ui, "Go deeper");
                ui.label(depth);
            }
        }
        if pass >= 3 && last && self.is_phase_checkpoint(&lesson) {
            w::part(ui, "Questions to ask your team");
            for question in TEAM_QUESTIONS {
                w::bullet(ui, question);
            }
        }
        if step.kind == StepKind::Teardown {
            ui.add_space(8.0);
            w::message(ui, p, Tone::Warn, "", |ui| {
                ui.label("You run the delete. Azure Coach will not delete resources for you.");
            });
        }
        if step.intentional_fail {
            ui.add_space(8.0);
            w::message(ui, p, Tone::Warn, "Intentional failure", |ui| {
                ui.label("This command is supposed to fail or be denied. The error is the lesson. Do not repair it on this step.");
            });
        }

        self.command_part(ui, p, step);

        if !step.look_for.is_empty() {
            w::part(ui, "Look for");
            for item in &step.look_for {
                w::bullet(ui, item);
            }
        }
        if step.kind == StepKind::Read {
            ui.add_space(8.0);
            for link in &step.links {
                ui.hyperlink_to(&link.label, &link.url);
            }
        }
        if needs_answer(step) {
            w::part(ui, &step.question);
            ui.label(w::small(p, "Answer in your own words before you continue."));
            let edit = text_box(&mut self.recall_draft, 3);
            if ui.add(edit).lost_focus() {
                self.save_drafts();
            }
        }
        self.notes_part(ui, p, &lesson, step, last);
        self.folded_parts(ui, p, &course, &lesson, step);
        self.check_part(ui, p, step);
    }

    fn command_part(&mut self, ui: &mut Ui, p: Palette, step: &Step) {
        if step.command.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let pass = self.progress.pass;
        if pass == 1 || self.hint_open {
            if pass >= 2 && !step.hint.is_empty() {
                ui.label(w::small(p, &step.hint));
            }
            w::command_block(ui, p, command_label(&step.command), &step.command);
            self.command_help(ui, p, step);
            return;
        }
        ui.label(w::small(p, "Try it from the mission first. The hint is there if you stall."));
        if ui.button("Show the command").clicked() {
            self.hint_open = true;
            if pass == 3 {
                self.progress.xp = self.progress.xp.saturating_sub(2);
            }
            self.progress.hints_used = self.progress.hints_used.saturating_add(1);
            self.persist();
        }
    }

    fn command_help(&self, ui: &mut Ui, p: Palette, step: &Step) {
        if step.help.is_empty() {
            return;
        }
        w::part(ui, "What each line does");
        for item in &step.help {
            ui.add_space(6.0);
            ui.label(RichText::new(item.cmd.trim()).monospace());
            ui.label(w::small(p, format!("What: {}", item.what)));
            ui.label(format!("Why: {}", item.why));
        }
    }

    fn notes_part(&mut self, ui: &mut Ui, p: Palette, lesson: &Lesson, step: &Step, last: bool) {
        let has_notes_step = lesson.steps.iter().any(|s| s.kind == StepKind::Notes);
        if step.kind != StepKind::Notes && (!last || has_notes_step) {
            return;
        }
        w::part(ui, "Your notes");
        if self.progress.pass >= 2 {
            let earlier = format!("{}:{}", self.progress.pass - 1, lesson.id);
            let earlier = self.progress.note(&earlier);
            if !earlier.trim().is_empty() {
                ui.label(w::small(p, "From your previous pass"));
                ui.label(earlier);
                ui.add_space(6.0);
            }
        }
        let drawing = step.kind == StepKind::Notes
            && (step.title.to_ascii_lowercase().contains("draw")
                || step.body.to_ascii_lowercase().contains("draw"));
        ui.label(w::small(
            p,
            if drawing {
                "Type the boxes and arrows here, or draw on paper."
            } else {
                "What did you create, what broke, and what surprised you?"
            },
        ));
        let mut edit = text_box(&mut self.note_draft, if drawing { 9 } else { 5 });
        if drawing {
            edit = edit.font(egui::TextStyle::Monospace);
        }
        if ui.add(edit).lost_focus() {
            self.save_drafts();
        }
    }

    /// Useful extras that should not compete with the step itself.
    fn folded_parts(&mut self, ui: &mut Ui, p: Palette, course: &Course, lesson: &Lesson, step: &Step) {
        let hands_on = is_hands_on(step);
        let commands: Vec<&str> = lesson
            .steps
            .iter()
            .map(|s| s.command.as_str())
            .filter(|c| !c.is_empty())
            .collect();
        let show_commands = step.kind == StepKind::Mission && self.progress.pass == 1 && !commands.is_empty();
        let vars = vars::vars_for_lesson(lesson);
        let place = (self.progress.pass, &lesson.id, self.progress.current_step);
        ui.add_space(14.0);

        if hands_on {
            fold(ui, ("paste", place), "Get feedback on what you ran", |ui| {
                ui.label(w::small(
                    p,
                    "Paste the command and the PowerShell output. Azure Coach points out known traps. It does not watch the terminal.",
                ));
                ui.add(text_box(&mut self.paste_draft, 4).font(egui::TextStyle::Monospace));
                if ui.button("Check this paste").clicked() {
                    self.coach_notes =
                        coach::coach_paste(&self.paste_draft, &step.command, &step.fail_hint);
                }
                if !self.coach_notes.is_empty() {
                    w::message(ui, p, Tone::Info, "", |ui| {
                        for note in &self.coach_notes {
                            ui.label(note);
                        }
                    });
                }
            });
        }
        if show_commands {
            let label = format!("All commands in this lesson ({})", commands.len());
            fold(ui, ("commands", place), &label, |ui| {
                for command in commands {
                    w::command_block(ui, p, command_label(command), command);
                }
            });
        }
        if !vars.is_empty() {
            let label = format!("Lab variables ({})", vars.len());
            let script = vars::restore_script(course, &lesson.id, self.progress.current_step);
            fold(ui, ("vars", place), &label, |ui| {
                ui.label(w::small(p, "Set these once and keep the same PowerShell window open."));
                if !script.is_empty() {
                    ui.label(w::small(
                        p,
                        "Closed PowerShell? Copy this script and run it. It only reads.",
                    ));
                    w::command_block(ui, p, "PowerShell", &script);
                }
                for var in &vars {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(140.0);
                            ui.label(RichText::new(format!("${}", var.name)).monospace());
                        });
                        ui.vertical(|ui| {
                            ui.label(w::small(p, var.meaning));
                            if var.name == "MYIP" {
                                ui.label(w::small(
                                    p,
                                    "If this IP changed, update the NSG or firewall rule that used the old one.",
                                ));
                            }
                        });
                    });
                }
            });
        }

        let text = format!(
            "{} {} {} {}",
            step.title,
            step_body(step, self.progress.pass),
            step.command,
            step.hint
        );
        let words: Vec<(String, String)> = glossary::terms_in(&self.glossary, &text)
            .into_iter()
            .take(10)
            .map(|term| (term.name.clone(), term.hover()))
            .collect();
        if !words.is_empty() {
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(w::small(p, "Words on this step:"));
                for (name, hover) in words {
                    let link = ui
                        .link(RichText::new(&name).size(theme::SMALL))
                        .on_hover_text(hover);
                    if link.clicked() {
                        self.glossary_query = name;
                        self.go_to(Screen::Glossary);
                    }
                }
            });
        }
    }

    fn check_part(&mut self, ui: &mut Ui, p: Palette, step: &Step) {
        let Some(result) = &self.check else {
            return;
        };
        ui.add_space(14.0);
        let tone = if result.ok { Tone::Good } else { Tone::Bad };
        let response = w::message(ui, p, tone, &result.title, |ui| {
            ui.label(&result.detail);
            if !result.ok && !step.fail_hint.is_empty() {
                ui.add_space(4.0);
                ui.label(&step.fail_hint);
            }
        });
        if std::mem::take(&mut self.check_arrived) {
            // A little air between the result and the bottom bar.
            ui.scroll_to_rect(response.rect.expand(20.0), Some(Align::Max));
        }
    }

    /// Bottom bar: go back a step on the left, the one next action on the right.
    fn step_actions(&mut self, ui: &mut Ui, p: Palette) {
        let Some(lesson) = self.lesson().cloned() else {
            return;
        };
        if lesson.steps.is_empty() {
            return;
        }
        let step_i = self.progress.current_step.min(lesson.steps.len() - 1);
        let step = &lesson.steps[step_i];
        let last = step_i + 1 == lesson.steps.len();
        let phase_check = last && self.is_phase_checkpoint(&lesson);
        let action = self.next_action(step);
        let pass = self.progress.pass;

        ui.horizontal(|ui| {
            let previous = egui::Button::new("Previous");
            if ui.add_enabled(step_i > 0, previous).clicked() {
                self.move_to(pass, &lesson.id, step_i - 1);
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (label, enabled, note) = match action {
                    NextAction::RunCheck => (
                        if self.check.is_some() { "Check again" } else { "I ran it - check" },
                        true,
                        "The check only reads from Azure.",
                    ),
                    NextAction::Checking => ("Checking", false, "Asking Azure. This can take a few seconds."),
                    NextAction::Answer | NextAction::Continue => (
                        if phase_check {
                            "Phase check"
                        } else if last {
                            "Finish lesson"
                        } else {
                            "Next"
                        },
                        action == NextAction::Continue,
                        if action == NextAction::Answer {
                            "Write a short answer above to continue."
                        } else if is_hands_on(step) && !has_live_check(step) {
                            "No automatic check here. Confirm what you saw first."
                        } else {
                            ""
                        },
                    ),
                };
                let clicked = w::primary_button(ui, p, enabled, label).clicked();
                ui.add_space(6.0);
                if action == NextAction::Checking {
                    ui.spinner();
                }
                ui.add(egui::Label::new(w::small(p, note)).truncate());
                if !clicked {
                    return;
                }
                match action {
                    NextAction::RunCheck => self.start_check(step.check.clone()),
                    NextAction::Continue if phase_check => self.start_phase_quiz(&lesson),
                    NextAction::Continue if last => self.finish_lesson(&lesson),
                    NextAction::Continue => self.move_to(pass, &lesson.id, step_i + 1),
                    NextAction::Checking | NextAction::Answer => {}
                }
            });
        });
    }
}

// Other screens.
impl CoachApp {
    fn learn(&mut self, ui: &mut Ui, p: Palette) {
        if let Some(err) = &self.load_error {
            w::message(ui, p, Tone::Bad, "The course could not be loaded", |ui| {
                ui.label(err);
            });
            return;
        }
        let Some(course) = self.course.clone() else {
            return;
        };
        let pass = self.progress.pass;
        let total = course.lessons.len();
        let done = course
            .lessons
            .iter()
            .filter(|l| self.progress.is_done(pass, &l.id))
            .count();

        w::title(ui, &course.title);
        w::subtitle(ui, p, "You type every az command in PowerShell. The coach checks read-only, then explains.");

        if let Some(lesson) = self.lesson().cloned() {
            let step = self.progress.saved_step(pass, &lesson.id).min(lesson.steps.len().saturating_sub(1));
            Frame::new()
                .fill(p.accent_soft)
                .corner_radius(CornerRadius::same(RADIUS + 2))
                .inner_margin(Margin::symmetric(22, 18))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let phase = course.phase_meta(lesson.phase).map_or("", |m| m.title.as_str());
                    ui.label(w::small(p, format!("Lesson {}  \u{00B7}  {phase}", lesson.id)));
                    ui.label(w::heavy(&lesson.title, 20.0));
                    ui.label(w::small(p, format!("Step {} of {}", step + 1, lesson.steps.len())));
                    ui.add_space(8.0);
                    let label = if step == 0 { "Start lesson" } else { "Continue" };
                    if w::primary_button(ui, p, true, label).clicked() {
                        self.open_lesson(&lesson.id);
                    }
                });
        }
        ui.add_space(12.0);
        ui.label(w::small(p, format!("{done} of {total} lessons done in Pass {pass}")));
        w::progress_bar(ui, p, ui.available_width(), done as f32 / total.max(1) as f32);

        w::section(ui, "Phases");
        if self.open_phase.is_none() {
            self.open_phase = self.lesson().map(|l| l.phase);
        }
        for phase in &course.phases {
            let lessons = || course.lessons.iter().filter(|l| l.phase == phase.id);
            let count = lessons().count();
            let finished = lessons()
                .filter(|l| self.progress.is_done(pass, &l.id))
                .count();
            let open = self.open_phase == Some(phase.id);
            let title = format!("{}. {}", phase.id, phase.title);
            let tally = if finished == count {
                format!("Done  {finished}/{count}")
            } else {
                format!("{finished}/{count}  \u{00B7}  {}", phase.hours)
            };
            if w::phase_header(ui, p, open, &title, &tally) {
                self.open_phase = (!open).then_some(phase.id);
            }
            ui.label(w::small(p, &phase.goal));
            if open {
                ui.add_space(4.0);
                for lesson in lessons() {
                    let current = self.progress.current_lesson == lesson.id;
                    if w::lesson_row(
                        ui,
                        p,
                        current,
                        lesson_mark(&course, &self.progress, lesson),
                        &lesson.id,
                        &lesson.title,
                    ) {
                        self.open_lesson(&lesson.id);
                    }
                }
            }
            ui.add_space(8.0);
            ui.separator();
        }

        w::section(ui, "Your record");
        ui.label(format!(
            "{}-day streak  \u{00B7}  {} XP",
            self.progress.streak, self.progress.xp
        ));
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        let due = self.due_count();
        if due > 0 {
            ui.label(format!(
                "{due} question{} due for review.",
                if due == 1 { "" } else { "s" }
            ));
        }
        ui.label(if self.progress.mcq_answered == 0 {
            "No quiz answers yet. Each phase ends with five questions.".to_string()
        } else {
            format!(
                "Quiz: {} of {} correct, streak {}. Next questions: {}.",
                self.progress.mcq_correct,
                self.progress.mcq_answered,
                self.progress.mcq_streak,
                mcq::difficulty_name(level)
            )
        });
        if self.progress.badges.is_empty() {
            ui.label(w::small(p, "Finish a phase to earn a badge."));
        } else {
            ui.horizontal_wrapped(|ui| {
                for badge in &self.progress.badges {
                    w::chip(ui, p, badge);
                }
            });
        }

        ui.add_space(18.0);
        fold(ui, "setup", "Setup", |ui| self.setup(ui, p, &course));
    }

    fn setup(&mut self, ui: &mut Ui, p: Palette, course: &Course) {
        w::part(ui, "Lab tools");
        ui.label(w::small(
            p,
            "Looks for az, Docker, kubectl, Helm and the MySQL client on PATH. It does not install anything.",
        ));
        ui.horizontal(|ui| {
            let idle = self.tools_rx.is_none();
            if ui.add_enabled(idle, egui::Button::new("Check tools")).clicked() {
                self.tools = None;
                self.tools_rx = Some(run_in_background(check::scan_tools));
            }
            if !idle {
                ui.spinner();
            }
        });
        if let Some(result) = &self.tools {
            let tone = if result.ok { Tone::Good } else { Tone::Warn };
            w::message(ui, p, tone, &result.title, |ui| {
                ui.label(&result.detail);
            });
        }

        w::part(ui, "Already finished earlier phases?");
        ui.label(w::small(
            p,
            "Start at a later phase. Lessons before it are marked done for this pass, so use this only if you did those labs.",
        ));
        ui.horizontal_wrapped(|ui| {
            for phase in course.phases.iter().filter(|phase| phase.id > 0) {
                if ui.button(format!("Phase {}", phase.id)).clicked() {
                    self.pending_jump = Some(phase.id);
                }
            }
        });

        w::part(ui, "How a lesson works");
        ui.label("Read the mission, run the lab in PowerShell, break it, look, then read a short explanation. Tear down when the phase says so. Each phase ends with five questions.");
    }

    fn quiz_view(&mut self, ui: &mut Ui, p: Palette) {
        if self.quiz.is_none() {
            self.quiz_start(ui, p);
            return;
        }
        let Some(quiz) = &self.quiz else {
            return;
        };
        let question = &quiz.questions[quiz.index];
        let total = quiz.questions.len();
        if quiz.finish_lesson {
            w::title(ui, "Phase check");
        } else {
            w::title(ui, "Practice quiz");
        }
        w::subtitle(
            ui,
            p,
            &format!(
                "Question {} of {total}  \u{00B7}  {}  \u{00B7}  Lesson {}  \u{00B7}  Quiz streak {}",
                quiz.index + 1,
                mcq::difficulty_name(question.difficulty),
                question.lesson,
                self.progress.mcq_streak
            ),
        );
        ui.label(w::heavy(&question.prompt, theme::SECTION));
        ui.add_space(8.0);

        let mut picked = None;
        for (i, choice) in quiz.choices.iter().enumerate() {
            let state = match (quiz.revealed, quiz.selected == Some(i)) {
                (false, true) => Answer::Selected,
                (false, false) => Answer::Idle,
                (true, _) if i == quiz.answer => Answer::Right,
                (true, true) => Answer::Wrong,
                (true, false) => Answer::Dimmed,
            };
            let letter = char::from(b'A' + i as u8);
            if w::answer_row(ui, p, state, letter, choice) {
                picked = Some(i);
            }
            ui.add_space(2.0);
        }

        ui.add_space(8.0);
        let revealed = quiz.revealed;
        if revealed {
            let right = quiz.selected == Some(quiz.answer);
            let (tone, heading) = if right {
                (Tone::Good, "Correct")
            } else {
                (Tone::Bad, "Not this time")
            };
            w::message(ui, p, tone, heading, |ui| {
                ui.label(&question.explain);
            });
            ui.add_space(8.0);
        }
        let label = match (revealed, quiz.index + 1 == total, quiz.finish_lesson) {
            (false, ..) => "Check answer",
            (true, false, _) => "Next question",
            (true, true, true) => "Finish lesson",
            (true, true, false) => "Done",
        };
        let go = w::primary_button(ui, p, revealed || quiz.selected.is_some(), label).clicked();
        if let (Some(i), Some(quiz)) = (picked, self.quiz.as_mut()) {
            quiz.selected = Some(i);
        }
        if go && revealed {
            self.advance_quiz();
        } else if go {
            self.reveal_answer();
        }
    }

    fn quiz_start(&mut self, ui: &mut Ui, p: Palette) {
        w::title(ui, "Quiz");
        let due = self.due_count();
        let lessons = self.practice_lessons();
        let due_line = format!(
            "{due} question{} due for review.",
            if due == 1 { "" } else { "s" }
        );
        if due > 0 {
            w::subtitle(
                ui,
                p,
                &format!("{due_line} Practice asks those first, then fills up to five."),
            );
        } else if lessons.is_empty() {
            w::subtitle(
                ui,
                p,
                &format!("{due_line} Finish a phase to unlock practice."),
            );
        } else {
            w::subtitle(
                ui,
                p,
                &format!("{due_line} Practice asks five questions from the phases you have finished."),
            );
        }
        let can_start = due > 0 || !lessons.is_empty();
        if w::primary_button(ui, p, can_start, "Start").clicked() {
            self.start_practice();
        }
    }

    fn cost(&mut self, ui: &mut Ui, p: Palette) {
        w::title(ui, "Leftover scan");
        w::subtitle(
            ui,
            p,
            "Lists what is still in your subscription, and points out AKS, MySQL, VMs and private endpoints. It only reads.",
        );
        ui.horizontal(|ui| {
            let idle = self.leftover_rx.is_none();
            if w::primary_button(ui, p, idle, "Scan subscription").clicked() {
                self.leftovers = None;
                self.leftover_rx = Some(run_in_background(check::scan_leftovers));
            }
            if !idle {
                ui.spinner();
                ui.label(w::small(p, "Asking Azure. This can take a few seconds."));
            }
        });
        if let Some(result) = &self.leftovers {
            ui.add_space(10.0);
            let tone = if result.ok { Tone::Info } else { Tone::Bad };
            w::message(ui, p, tone, &result.title, |ui| {
                ui.label(&result.detail);
            });
        }
    }

    fn journal(&mut self, ui: &mut Ui, p: Palette) {
        w::title(ui, "Notes");
        w::subtitle(ui, p, "What you wrote in your own words, from every pass.");
        let written = |notes: &[crate::model::Note]| -> Vec<(String, String)> {
            notes
                .iter()
                .filter(|n| !n.text.trim().is_empty())
                .map(|n| (note_heading(self.course.as_deref(), &n.key), n.text.clone()))
                .collect()
        };
        let notes = written(&self.progress.notes);
        let answers = written(&self.progress.recalls);
        if notes.is_empty() && answers.is_empty() {
            ui.label("No notes yet. Finish a lesson and write what you saw.");
            return;
        }
        for (heading, entries) in [("Lesson notes", notes), ("Answers after a break", answers)] {
            if entries.is_empty() {
                continue;
            }
            w::section(ui, heading);
            for (place, text) in entries {
                ui.add_space(4.0);
                ui.label(w::small(p, place));
                w::prose(ui, &text);
                ui.add_space(4.0);
                ui.separator();
            }
        }
    }

    fn glossary_view(&mut self, ui: &mut Ui, p: Palette) {
        w::title(ui, "Glossary");
        w::subtitle(
            ui,
            p,
            "Full names and plain meanings for the short words the labs keep using.",
        );
        if self.admin_mode {
            self.admin_banner(ui, p);
            self.admin_glossary_editor(ui, p);
            ui.add_space(12.0);
        }
        ui.horizontal(|ui| {
            let search_w = ui.available_width().min(440.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.glossary_query)
                    .desired_width(search_w)
                    .margin(Margin::symmetric(10, 6))
                    .hint_text("Search: VNet, NSG, network security group"),
            );
            if !self.glossary_query.is_empty() && w::quiet_button(ui, p, "Show all").clicked() {
                self.glossary_query.clear();
            }
        });
        ui.add_space(16.0);
        let terms = glossary::search(&self.glossary, &self.glossary_query);
        if terms.is_empty() {
            ui.label("No matching words.");
            return;
        }
        let gap = 36.0;
        let mut i = 0;
        while i < terms.len() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let col_w = ((ui.available_width() - gap) / 2.0).floor();
                ui.vertical(|ui| {
                    ui.set_width(col_w);
                    glossary_entry(ui, p, terms[i]);
                });
                if let Some(term) = terms.get(i + 1) {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        glossary_entry(ui, p, term);
                    });
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(10.0);
            i += 2;
        }
    }

    fn shortcuts_view(&mut self, ui: &mut Ui, p: Palette) {
        w::title(ui, "Keyboard shortcuts");
        w::subtitle(
            ui,
            p,
            "Click a row, then press the new keys. Esc cancels. A chord already used by another action is rejected. Shortcuts stay off while you type in a box.",
        );
        if w::quiet_button(ui, p, "Reset to defaults").clicked() {
            self.shortcuts.reset();
            self.rebinding = None;
            self.persist_shortcuts();
            self.say(Tone::Info, "Shortcuts restored to the defaults.");
        }
        ui.add_space(10.0);
        let mut current_group = "";
        for action in Action::ALL {
            if action.group() != current_group {
                current_group = action.group();
                w::section(ui, current_group);
            }
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                ui.label(action.label());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let waiting = self.rebinding == Some(action);
                    let label = if waiting {
                        "Press keys…".to_string()
                    } else {
                        self.shortcuts.display(action)
                    };
                    if ui
                        .add(egui::Button::new(label).selected(waiting).min_size(egui::vec2(140.0, 0.0)))
                        .clicked()
                    {
                        self.rebinding = Some(action);
                    }
                });
            });
            ui.separator();
        }
    }

    fn persist_shortcuts(&mut self) {
        let Some(path) = &self.shortcut_path else {
            return;
        };
        if let Err(e) = shortcuts::save_to(path, &self.shortcuts) {
            self.say(Tone::Warn, format!("Could not save shortcuts: {e}"));
        }
    }

    fn handle_mouse_nav(&mut self, ctx: &egui::Context) {
        let (back, forward) = ctx.input(|i| {
            let mut back = false;
            let mut forward = false;
            for event in &i.events {
                if let egui::Event::PointerButton {
                    button,
                    pressed: true,
                    ..
                } = event
                {
                    match button {
                        egui::PointerButton::Extra1 => back = true,
                        egui::PointerButton::Extra2 => forward = true,
                        _ => {}
                    }
                }
            }
            (back, forward)
        });
        if back {
            self.run_shortcut(Action::Back, ctx);
        } else if forward {
            self.run_shortcut(Action::Forward, ctx);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let pressed = ctx.input(|i| {
            i.events.iter().find_map(|event| match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
        });
        let Some((key, modifiers)) = pressed else {
            return;
        };
        if let Some(action) = self.rebinding {
            ctx.input_mut(|i| {
                i.consume_key(modifiers, key);
            });
            if key == egui::Key::Escape {
                self.rebinding = None;
                return;
            }
            let Some(chord) = shortcuts::chord_from_event(key, modifiers) else {
                return;
            };
            match self.shortcuts.set(action, chord) {
                Ok(()) => {
                    self.rebinding = None;
                    self.persist_shortcuts();
                    self.say(
                        Tone::Good,
                        format!("{} is now {}.", action.label(), self.shortcuts.display(action)),
                    );
                }
                Err(err) => self.say(Tone::Warn, err),
            }
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let Some(action) = self.shortcuts.action_for(key, modifiers) else {
            return;
        };
        if self.run_shortcut(action, ctx) {
            ctx.input_mut(|i| {
                i.consume_key(modifiers, key);
            });
        }
    }

    fn run_shortcut(&mut self, action: Action, ctx: &egui::Context) -> bool {
        match action {
            Action::Back => {
                if self.nav_stack.is_empty() {
                    return false;
                }
                self.go_back();
                true
            }
            Action::Forward => {
                if self.nav_forward.is_empty() {
                    return false;
                }
                self.go_forward();
                true
            }
            Action::Learn => {
                self.go_to(Screen::Learn);
                true
            }
            Action::Quiz => {
                self.open_quiz_tab();
                true
            }
            Action::Notes => {
                self.go_to(Screen::Journal);
                true
            }
            Action::Glossary => {
                self.go_to(Screen::Glossary);
                true
            }
            Action::References => {
                self.go_to(Screen::Refs);
                true
            }
            Action::LeftoverScan => {
                self.go_to(Screen::Cost);
                true
            }
            Action::ShortcutSettings => {
                self.go_to(Screen::Shortcuts);
                true
            }
            Action::LessonPrimary => self.lesson_primary(),
            Action::ToggleHint => self.toggle_hint(),
            Action::CopyCommand => self.copy_current_command(ctx),
            Action::PrevStep => self.step_delta(-1),
            Action::NextStep => self.step_delta(1),
            Action::QuizChoice1 => self.quiz_choose(0),
            Action::QuizChoice2 => self.quiz_choose(1),
            Action::QuizChoice3 => self.quiz_choose(2),
            Action::QuizChoice4 => self.quiz_choose(3),
            Action::QuizConfirm => self.quiz_confirm(),
            Action::StartPractice => {
                if self.screen != Screen::Quiz || self.quiz.is_some() {
                    return false;
                }
                self.start_practice();
                true
            }
        }
    }

    fn current_step(&self) -> Option<(Lesson, usize, Step)> {
        let lesson = self.lesson()?.clone();
        if lesson.steps.is_empty() {
            return None;
        }
        let step_i = self.progress.current_step.min(lesson.steps.len() - 1);
        let step = lesson.steps[step_i].clone();
        Some((lesson, step_i, step))
    }

    fn lesson_primary(&mut self) -> bool {
        if self.screen != Screen::Lesson {
            return false;
        }
        let Some((lesson, step_i, step)) = self.current_step() else {
            return false;
        };
        let last = step_i + 1 == lesson.steps.len();
        let phase_check = last && self.is_phase_checkpoint(&lesson);
        match self.next_action(&step) {
            NextAction::RunCheck => {
                self.start_check(step.check.clone());
                true
            }
            NextAction::Continue if phase_check => {
                self.start_phase_quiz(&lesson);
                true
            }
            NextAction::Continue if last => {
                self.finish_lesson(&lesson);
                true
            }
            NextAction::Continue => {
                self.move_to(self.progress.pass, &lesson.id, step_i + 1);
                true
            }
            NextAction::Checking | NextAction::Answer => false,
        }
    }

    fn toggle_hint(&mut self) -> bool {
        if self.screen != Screen::Lesson {
            return false;
        }
        let Some((_, _, step)) = self.current_step() else {
            return false;
        };
        if self.progress.pass < 2 || step.command.is_empty() {
            return false;
        }
        if self.hint_open {
            self.hint_open = false;
        } else {
            self.hint_open = true;
            if self.progress.pass == 3 {
                self.progress.xp = self.progress.xp.saturating_sub(2);
            }
            self.progress.hints_used = self.progress.hints_used.saturating_add(1);
            self.persist();
        }
        true
    }

    fn copy_current_command(&mut self, ctx: &egui::Context) -> bool {
        if self.screen != Screen::Lesson {
            return false;
        }
        let Some((_, _, step)) = self.current_step() else {
            return false;
        };
        if step.command.is_empty() {
            return false;
        }
        if self.progress.pass >= 2 && !self.hint_open {
            return false;
        }
        ctx.copy_text(step.command);
        self.say(Tone::Info, "Command copied.");
        true
    }

    fn step_delta(&mut self, delta: i32) -> bool {
        if self.screen != Screen::Lesson {
            return false;
        }
        let Some((lesson, step_i, step)) = self.current_step() else {
            return false;
        };
        if delta < 0 {
            if step_i == 0 {
                return false;
            }
            self.move_to(self.progress.pass, &lesson.id, step_i - 1);
            return true;
        }
        let last = step_i + 1 == lesson.steps.len();
        if last || self.next_action(&step) != NextAction::Continue {
            return false;
        }
        self.move_to(self.progress.pass, &lesson.id, step_i + 1);
        true
    }

    fn quiz_choose(&mut self, index: usize) -> bool {
        if self.screen != Screen::Quiz {
            return false;
        }
        let Some(quiz) = self.quiz.as_mut() else {
            return false;
        };
        if quiz.revealed || index >= quiz.choices.len() {
            return false;
        }
        quiz.selected = Some(index);
        true
    }

    fn quiz_confirm(&mut self) -> bool {
        if self.screen != Screen::Quiz {
            return false;
        }
        let Some(quiz) = &self.quiz else {
            return false;
        };
        if quiz.revealed {
            self.advance_quiz();
            true
        } else if quiz.selected.is_some() {
            self.reveal_answer();
            true
        } else {
            false
        }
    }

    fn admin_banner(&self, ui: &mut Ui, p: Palette) {
        ui.add_space(6.0);
        w::message(ui, p, Tone::Warn, "Admin mode", |ui| {
            ui.label("Edits write the lesson and glossary files. Learning mode stays read-only.");
        });
        ui.add_space(8.0);
    }

    fn reload_course_files(&mut self) {
        match content::load_course() {
            Ok(course) => {
                self.course = Some(Arc::new(course));
                self.load_error = None;
            }
            Err(e) => self.load_error = Some(e),
        }
        match content::load_glossary() {
            Ok(terms) => {
                self.glossary = terms;
                self.glossary_alias_drafts = self
                    .glossary
                    .iter()
                    .map(|term| term.aliases.join(", "))
                    .collect();
            }
            Err(e) => self.say(Tone::Bad, e),
        }
    }

    fn admin_lesson_editor(&mut self, ui: &mut Ui, p: Palette, lesson: &Lesson, step_i: usize) {
        if self.lesson_edit.as_ref().map(|l| l.id.as_str()) != Some(lesson.id.as_str()) {
            self.lesson_edit = Some(lesson.clone());
        }
        let Some(edit) = self.lesson_edit.as_mut() else {
            return;
        };
        if step_i >= edit.steps.len() {
            return;
        }
        fold(ui, ("admin-lesson", lesson.id.as_str(), step_i), "Edit this step", |ui| {
            ui.label(w::small(p, "Lesson title"));
            ui.add(text_box(&mut edit.title, 1));
            let step = &mut edit.steps[step_i];
            ui.label(w::small(p, "Step title"));
            ui.add(text_box(&mut step.title, 1));
            ui.label(w::small(p, "Body"));
            ui.add(text_box(&mut step.body, 6));
            ui.label(w::small(p, "Pass 2 body"));
            ui.add(text_box(&mut step.pass2_body, 4));
            ui.label(w::small(p, "Pass 3 body"));
            ui.add(text_box(&mut step.pass3_body, 3));
            ui.label(w::small(p, "Command"));
            ui.add(text_box(&mut step.command, 5).font(egui::TextStyle::Monospace));
            ui.checkbox(
                &mut step.intentional_fail,
                "This command is supposed to fail",
            );
            ui.label(w::small(p, "Hint"));
            ui.add(text_box(&mut step.hint, 2));
            ui.label(w::small(p, "Fail hint"));
            ui.add(text_box(&mut step.fail_hint, 2));
            ui.label(w::small(p, "Question"));
            ui.add(text_box(&mut step.question, 3));
            ui.label(w::small(p, "Explain"));
            ui.add(text_box(&mut step.explain, 3));
            ui.label(w::small(p, "Depth"));
            ui.add(text_box(&mut step.depth, 3));
            ui.label(w::small(p, "Stack"));
            ui.add(text_box(&mut step.stack, 2));
            ui.label(w::small(p, "Look for (one item per line)"));
            let mut look = step.look_for.join("\n");
            if ui.add(text_box(&mut look, 3)).changed() {
                step.look_for = look
                    .lines()
                    .map(|line| line.trim().to_string())
                    .filter(|line| !line.is_empty())
                    .collect();
            }
            for (i, help) in step.help.iter_mut().enumerate() {
                ui.add_space(6.0);
                ui.label(w::small(p, format!("Help line {}", i + 1)));
                ui.add(text_box(&mut help.cmd, 2).font(egui::TextStyle::Monospace));
                ui.add(text_box(&mut help.what, 2));
                ui.add(text_box(&mut help.why, 2));
            }
        });
        ui.horizontal(|ui| {
            if w::primary_button(ui, p, true, "Save lesson files").clicked() {
                if let Some(edited) = self.lesson_edit.clone() {
                    match content::save_lesson(&edited) {
                        Ok(()) => {
                            self.reload_course_files();
                            self.say(Tone::Good, format!("Saved lesson {}.", edited.id));
                        }
                        Err(e) => self.say(Tone::Bad, e),
                    }
                }
            }
            if ui.button("Discard lesson edits").clicked() {
                self.lesson_edit = Some(lesson.clone());
            }
        });
        ui.add_space(8.0);
    }

    fn apply_glossary_alias_drafts(&mut self) {
        for (term, draft) in self.glossary.iter_mut().zip(self.glossary_alias_drafts.iter()) {
            term.aliases = draft
                .split(',')
                .map(|alias| alias.trim().to_string())
                .filter(|alias| !alias.is_empty())
                .collect();
        }
    }

    fn admin_glossary_editor(&mut self, ui: &mut Ui, p: Palette) {
        if self.glossary_alias_drafts.len() != self.glossary.len() {
            self.glossary_alias_drafts = self
                .glossary
                .iter()
                .map(|term| term.aliases.join(", "))
                .collect();
        }
        fold(ui, "admin-glossary", "Edit glossary", |ui| {
            let mut remove = None;
            for i in 0..self.glossary.len() {
                ui.add_space(6.0);
                ui.label(w::small(p, format!("Term {}", i + 1)));
                ui.horizontal(|ui| {
                    ui.label("Short name");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.glossary[i].name).desired_width(140.0),
                    );
                    ui.label("Full form");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.glossary[i].full_form)
                            .desired_width(260.0),
                    );
                });
                ui.label("Aliases, comma separated");
                ui.add(
                    egui::TextEdit::singleline(&mut self.glossary_alias_drafts[i])
                        .desired_width(f32::INFINITY),
                );
                ui.label("Meaning");
                ui.add(text_box(&mut self.glossary[i].meaning, 3));
                ui.horizontal(|ui| {
                    ui.label("First lesson");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.glossary[i].first_lesson)
                            .desired_width(60.0),
                    );
                    if ui.button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
                ui.separator();
            }
            if let Some(i) = remove {
                self.glossary.remove(i);
                if i < self.glossary_alias_drafts.len() {
                    self.glossary_alias_drafts.remove(i);
                }
            }
            if ui.button("Add term").clicked() {
                self.glossary.push(Term {
                    name: String::new(),
                    full_form: String::new(),
                    aliases: Vec::new(),
                    meaning: String::new(),
                    first_lesson: String::new(),
                });
                self.glossary_alias_drafts.push(String::new());
            }
        });
        if w::primary_button(ui, p, true, "Save glossary file").clicked() {
            self.apply_glossary_alias_drafts();
            match content::save_glossary(&self.glossary) {
                Ok(()) => {
                    self.reload_course_files();
                    self.say(Tone::Good, "Saved glossary.toml.");
                }
                Err(e) => self.say(Tone::Bad, e),
            }
        }
        ui.add_space(8.0);
    }

    fn admin_confirm(&mut self, ctx: &egui::Context, p: Palette) {
        if !self.admin_ask {
            return;
        }
        let mut start = false;
        let mut cancel = false;
        let frame = Frame::popup(&ctx.style()).inner_margin(Margin::same(22));
        let modal = egui::Modal::new(egui::Id::new("admin")).frame(frame).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(w::heavy("Turn on admin mode?", theme::SECTION));
            ui.label("You can edit glossary entries, lesson explanations, and commands. Save writes the course files. Leave this off while you study.");
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                start = w::primary_button(ui, p, true, "Turn on admin mode").clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if start {
            self.admin_mode = true;
            self.admin_ask = false;
            self.say(Tone::Info, "Admin mode is on. Open a lesson or the glossary to edit.");
        } else if cancel || modal.should_close() {
            self.admin_ask = false;
        }
    }

    fn jump_confirm(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(phase) = self.pending_jump else {
            return;
        };
        let title = self
            .course
            .as_ref()
            .and_then(|course| course.phase_meta(phase))
            .map(|meta| format!("Phase {phase}: {}", meta.title))
            .unwrap_or_else(|| format!("Phase {phase}"));
        let mut start = false;
        let mut cancel = false;
        let frame = Frame::popup(&ctx.style()).inner_margin(Margin::same(22));
        let modal = egui::Modal::new(egui::Id::new("jump")).frame(frame).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.label(w::heavy(&format!("Start at {title}?"), theme::SECTION));
            ui.label("Every lesson before that phase will be marked done for this pass.");
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                start = w::primary_button(ui, p, true, &format!("Start Phase {phase}")).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if start {
            self.start_from_phase(phase);
        } else if cancel || modal.should_close() {
            self.pending_jump = None;
        }
    }
}

fn refs(ui: &mut Ui, p: Palette) {
    w::title(ui, "References");
    w::subtitle(ui, p, "Pages worth keeping open. Read them after the lab, not before.");
    for (label, url) in REFERENCE_LINKS {
        ui.hyperlink_to(*label, *url);
        ui.add_space(4.0);
    }
}

fn glossary_entry(ui: &mut Ui, p: Palette, term: &Term) {
    ui.horizontal(|ui| {
        ui.label(w::heavy(&term.name, theme::BODY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(w::small(p, format!("First used in {}", term.first_lesson)));
        });
    });
    if !term.full_form.is_empty() && !term.full_form.eq_ignore_ascii_case(&term.name) {
        ui.label(w::small(p, &term.full_form));
    }
    ui.add_space(3.0);
    ui.label(&term.meaning);
}

fn run_in_background(job: impl FnOnce() -> CheckResult + Send + 'static) -> Receiver<CheckResult> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(job());
    });
    rx
}

/// Take the result if the job is done, and keep repainting while it runs.
fn poll(
    ctx: &egui::Context,
    slot: &mut Option<Receiver<CheckResult>>,
    stopped: &str,
) -> Option<CheckResult> {
    let result = match slot.as_ref()?.try_recv() {
        Ok(result) => result,
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return None;
        }
        Err(TryRecvError::Disconnected) => CheckResult {
            ok: false,
            title: stopped.into(),
            detail: "It ended before returning a result. Try again.".into(),
        },
    };
    *slot = None;
    Some(result)
}

fn text_box(text: &mut String, rows: usize) -> egui::TextEdit<'_> {
    egui::TextEdit::multiline(text)
        .desired_width(f32::INFINITY)
        .desired_rows(rows)
        .margin(Margin::symmetric(10, 8))
}

fn fold(ui: &mut Ui, id: impl std::hash::Hash, label: &str, add: impl FnOnce(&mut Ui)) {
    CollapsingHeader::new(RichText::new(label).size(14.0))
        .id_salt(id)
        .show(ui, |ui| {
            add(ui);
            ui.add_space(8.0);
        });
}

fn is_hands_on(step: &Step) -> bool {
    matches!(
        step.kind,
        StepKind::Lab | StepKind::Break | StepKind::Look | StepKind::Check | StepKind::Teardown
    )
}

/// True when the step has a check that asks Azure, not a self-check.
fn has_live_check(step: &Step) -> bool {
    is_hands_on(step) && !matches!(step.check.trim(), "" | "self" | "self_attest")
}

fn needs_answer(step: &Step) -> bool {
    !step.question.is_empty() && matches!(step.kind, StepKind::Question | StepKind::Break)
}

/// "1:0.3" becomes "Pass 1, Lesson 0.3: title". Answers also carry a step number.
fn note_heading(course: Option<&Course>, key: &str) -> String {
    let mut parts = key.split(':');
    let (Some(pass), Some(id)) = (parts.next(), parts.next()) else {
        return key.to_string();
    };
    let mut heading = format!("Pass {pass}, Lesson {id}");
    if let Some(step) = parts.next().and_then(|s| s.parse::<usize>().ok()) {
        heading.push_str(&format!(", step {}", step + 1));
    }
    let lesson = course.and_then(|c| c.lessons.iter().find(|l| l.id == id));
    if let Some(lesson) = lesson {
        heading.push_str(": ");
        heading.push_str(&lesson.title);
    }
    heading
}

fn lesson_mark(course: &Course, progress: &Progress, lesson: &Lesson) -> LessonMark {
    if progress.is_done(progress.pass, &lesson.id) {
        LessonMark::Done
    } else if lesson_is_unlocked(course, progress, lesson) {
        LessonMark::Open
    } else {
        LessonMark::Locked
    }
}

fn lesson_is_unlocked(course: &Course, progress: &Progress, lesson: &Lesson) -> bool {
    if progress.pass > 1 {
        let prev_pass_done = course
            .lessons
            .iter()
            .filter(|item| item.must_do && !item.optional)
            .all(|item| progress.is_done(progress.pass - 1, &item.id));
        if !prev_pass_done {
            return false;
        }
    }
    let Some(idx) = course.lesson_index(&lesson.id) else {
        return false;
    };
    for prev in course.lessons[..idx].iter().rev() {
        if prev.optional {
            continue;
        }
        return progress.is_done(progress.pass, &prev.id);
    }
    true
}

fn step_body(step: &Step, pass: u8) -> String {
    if pass >= 3 && !step.pass3_body.is_empty() {
        step.pass3_body.clone()
    } else if pass >= 2 && !step.pass2_body.is_empty() {
        step.pass2_body.clone()
    } else if pass >= 3 && step.kind == StepKind::Mission {
        format!(
            "{}. Write the commands yourself. Hint is there if you stall.",
            step.title
        )
    } else if pass >= 2 && step.kind == StepKind::Mission {
        if step.body.is_empty() {
            format!(
                "{}. Try it from the goal first. Hint is there if you stall.",
                step.title
            )
        } else {
            format!(
                "{} Try the flags yourself before you open Hint.",
                step.body
            )
        }
    } else {
        step.body.clone()
    }
}

fn command_label(command: &str) -> &'static str {
    let text = command.trim_start();
    if text.starts_with("apiVersion")
        || text.starts_with("spring:")
        || text.starts_with("spring.")
        || text.starts_with("trigger:")
        || text.starts_with("- stage:")
    {
        "YAML"
    } else if text.starts_with("FROM ") || text.starts_with("COPY ") {
        "Dockerfile"
    } else if text.starts_with("SELECT")
        || text.starts_with("SET ")
        || text.starts_with("CREATE ")
        || text.starts_with("INSERT ")
    {
        "SQL"
    } else if text.starts_with("requests")
        || text.starts_with("dependencies")
        || text.starts_with("ContainerLogV2")
    {
        "KQL"
    } else if text.contains("\nSELECT ") || text.contains("mysql ") {
        "MySQL"
    } else {
        "PowerShell"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn course() -> Course {
        content::load_course_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load content")
    }

    /// An app that never touches the disk.
    fn app(progress: Progress) -> CoachApp {
        CoachApp::with(Ok(course()), progress, None)
    }

    fn at(lesson: &str, step: usize) -> Progress {
        Progress {
            current_lesson: lesson.into(),
            current_step: step,
            ..Progress::default()
        }
    }

    fn step_of(app: &CoachApp) -> Step {
        app.lesson().unwrap().steps[app.progress.current_step].clone()
    }

    #[test]
    fn optional_lesson_does_not_block_the_next_required_lesson() {
        let course = course();
        let mut progress = Progress::default();
        progress.completed.push(Progress::done_key(1, "1.5"));
        let tear_down = course
            .lessons
            .iter()
            .find(|lesson| lesson.id == "1.7")
            .expect("1.7");
        assert!(lesson_is_unlocked(&course, &progress, tear_down));
    }

    #[test]
    fn phase_two_stays_locked_until_phase_one_required_lessons_are_done() {
        let course = course();
        let progress = Progress::default();
        let first = course
            .lessons
            .iter()
            .find(|lesson| lesson.id == "2.1")
            .expect("2.1");
        assert!(!lesson_is_unlocked(&course, &progress, first));
    }

    #[test]
    fn drafts_survive_the_glossary_and_back() {
        let mut app = app(at("2.1", 1));
        app.open_lesson("2.1");
        app.note_draft = "my drawing".into();
        app.go_to(Screen::Glossary);
        app.go_back();
        assert_eq!(app.screen, Screen::Lesson);
        assert_eq!(app.note_draft, "my drawing");
        assert_eq!(app.progress.note("1:2.1"), "my drawing");
    }

    #[test]
    fn drafts_stay_with_the_step_lesson_and_pass_they_were_written_for() {
        let mut app = app(at("2.2", 1));
        app.note_draft = "note".into();
        app.recall_draft = "answer on step two".into();
        app.move_to(1, "2.2", 0);
        assert_eq!(app.note_draft, "note");
        assert_eq!(app.recall_draft, "");
        app.move_to(1, "2.3", 0);
        assert_eq!(app.note_draft, "");
        app.move_to(2, "2.2", 0);
        assert_eq!(app.note_draft, "");
        app.move_to(1, "2.2", 1);
        assert_eq!(app.note_draft, "note");
        assert_eq!(app.recall_draft, "answer on step two");
    }

    #[test]
    fn opening_the_app_does_not_wipe_saved_notes() {
        let mut progress = at("2.1", 1);
        progress.set_note("1:2.1".into(), "from yesterday".into());
        let mut app = app(progress);
        app.open_lesson("2.1");
        app.go_to(Screen::Learn);
        assert_eq!(app.progress.note("1:2.1"), "from yesterday");
    }

    #[test]
    fn a_cleared_note_is_saved_but_blank_drafts_add_nothing() {
        let mut progress = at("2.1", 1);
        progress.set_note("1:2.1".into(), "old".into());
        let mut app = app(progress);
        app.note_draft.clear();
        app.recall_draft = "  ".into();
        assert!(app.stash_drafts());
        assert_eq!(app.progress.note("1:2.1"), "");
        assert!(app.progress.recalls.is_empty());
        assert!(!app.stash_drafts());
    }

    #[test]
    fn saving_drafts_writes_them_to_disk() {
        let dir = std::env::temp_dir().join(format!("azure-coach-ui-{}", std::process::id()));
        let path = dir.join("progress.json");
        let mut app = CoachApp::with(Ok(course()), at("2.1", 1), Some(path.clone()));
        app.note_draft = "kept on exit".into();
        eframe::App::on_exit(&mut app, None);
        let saved = progress::load_from(&path).progress;
        assert_eq!(saved.note("1:2.1"), "kept on exit");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_running_check_cannot_land_on_another_step() {
        let mut app = app(at("2.2", 2));
        let (tx, rx) = mpsc::channel();
        app.check_rx = Some(rx);
        assert_eq!(app.next_action(&step_of(&app)), NextAction::Checking);
        app.move_to(1, "2.2", 1);
        let _ = tx.send(CheckResult {
            ok: true,
            title: "late".into(),
            detail: String::new(),
        });
        app.poll_jobs(&egui::Context::default());
        assert!(app.check.is_none());
        assert_eq!(app.next_action(&step_of(&app)), NextAction::RunCheck);
    }

    #[test]
    fn next_waits_for_the_check_then_the_answer() {
        let look = course()
            .lessons
            .iter()
            .find(|lesson| lesson.id == "2.2")
            .unwrap()
            .steps
            .iter()
            .position(|step| step.check.starts_with("nsg_locked:") && step.kind == StepKind::Look)
            .unwrap();
        let mut app = app(at("2.2", look));
        let mut step = step_of(&app);
        assert_eq!(step.kind, StepKind::Look);
        assert!(step.check.starts_with("nsg_locked:"));
        assert_eq!(app.next_action(&step), NextAction::RunCheck);

        step.kind = StepKind::Break;
        step.question = "Why did it fail?".into();
        app.check = Some(CheckResult {
            ok: true,
            title: String::new(),
            detail: String::new(),
        });
        assert_eq!(app.next_action(&step), NextAction::Answer);
        app.recall_draft = "Because the subnet had no rule".into();
        assert_eq!(app.next_action(&step), NextAction::Continue);

        step.check = "self".into();
        app.check = None;
        assert_eq!(app.next_action(&step), NextAction::Continue);
    }

    #[test]
    fn practice_covers_every_lesson_in_finished_phases_only() {
        let mut progress = at("2.1", 0);
        for id in ["0.12", "1.7", "2.1"] {
            progress.completed.push(Progress::done_key(1, id));
        }
        let app = app(progress);
        let lessons = app.practice_lessons();
        assert!(lessons.contains(&"0.1".to_string()));
        assert!(lessons.contains(&"1.4".to_string()));
        assert!(!lessons.iter().any(|id| id.starts_with("2.")));
        assert_eq!(app.pick_questions(&lessons, 5).len(), 5);
    }

    #[test]
    fn quiz_tab_keeps_an_open_phase_check() {
        let mut progress = at("0.12", 0);
        progress.completed.push(Progress::done_key(1, "0.12"));
        let mut app = app(progress);
        let lesson = app.lesson().unwrap().clone();
        app.start_phase_quiz(&lesson);
        assert_eq!(app.quiz.as_ref().unwrap().questions.len(), 5);
        app.go_to(Screen::Learn);
        app.open_quiz_tab();
        assert!(app.quiz.as_ref().unwrap().finish_lesson);
        assert_eq!(app.screen, Screen::Quiz);
    }

    #[test]
    fn practice_on_pass_two_can_ask_due_questions_with_no_finished_phase() {
        let course = course();
        let prompt = course.mcqs[0].prompt.clone();
        let mut progress = at("0.1", 0);
        progress.pass = 2;
        progress.reviews.push(crate::model::Review {
            prompt: prompt.clone(),
            stage: 0,
            due: 0,
        });
        let mut app = app(progress);
        app.start_practice();
        let quiz = app.quiz.as_ref().expect("practice started");
        assert!(!quiz.finish_lesson);
        assert_eq!(quiz.questions[0].prompt, prompt);
        assert!(quiz.questions.len() <= 5);
    }

    #[test]
    fn finishing_practice_returns_to_the_quiz_start_page() {
        let mut progress = at("2.1", 0);
        for id in ["0.12", "1.7"] {
            progress.completed.push(Progress::done_key(1, id));
        }
        let mut app = app(progress);
        app.open_quiz_tab();
        app.start_practice();
        assert_eq!(app.quiz.as_ref().unwrap().questions.len(), 5);
        loop {
            let quiz = app.quiz.as_mut().unwrap();
            quiz.selected = Some(quiz.answer);
            app.reveal_answer();
            let last = app.quiz.as_ref().unwrap().index + 1 == app.quiz.as_ref().unwrap().questions.len();
            app.advance_quiz();
            if last {
                break;
            }
        }
        assert!(app.quiz.is_none());
        assert_eq!(app.screen, Screen::Quiz);
    }

    #[test]
    fn top_tabs_keep_their_place_when_back_appears() {
        use crate::snapshot::Stage;
        let mut app = app(at("2.1", 1));
        let mut stage = Stage::new(1180, 780);
        stage.settle(|ctx| app.draw(ctx));
        let learn_x = stage.find("Learn").expect("Learn tab").x;
        let quiz_x = stage.find("Quiz").expect("Quiz tab").x;
        let notes_x = stage.find("Notes").expect("Notes tab").x;
        let glossary_x = stage.find("Glossary").expect("Glossary tab").x;
        let more_x = stage.find("More").expect("More menu").x;
        app.go_to(Screen::Glossary);
        stage.settle(|ctx| app.draw(ctx));
        assert!(stage.find("Back to Learn").is_none());
        assert!((stage.find("Learn").expect("Learn tab").x - learn_x).abs() < 0.5);
        assert!((stage.find("Quiz").expect("Quiz tab").x - quiz_x).abs() < 0.5);
        assert!((stage.find("Notes").expect("Notes tab").x - notes_x).abs() < 0.5);
        assert!((stage.find("Glossary").expect("Glossary tab").x - glossary_x).abs() < 0.5);
        assert!((stage.find("More").expect("More menu").x - more_x).abs() < 0.5);
        app.go_to(Screen::Cost);
        stage.settle(|ctx| app.draw(ctx));
        assert!(stage.find("Back to glossary").is_none());
        assert!((stage.find("Learn").expect("Learn tab").x - learn_x).abs() < 0.5);
        assert!((stage.find("More").expect("More menu").x - more_x).abs() < 0.5);
    }

    #[test]
    fn back_and_forward_follow_the_screen_history() {
        let mut app = app(at("2.1", 1));
        assert!(app.nav_stack.is_empty());
        app.open_lesson("2.1");
        assert_eq!(app.screen, Screen::Lesson);
        app.glossary_query = "VNet".into();
        app.go_to(Screen::Glossary);
        assert_eq!(app.nav_stack.last(), Some(&Screen::Lesson));
        app.go_back();
        assert_eq!(app.screen, Screen::Lesson);
        app.go_forward();
        assert_eq!(app.screen, Screen::Glossary);
        app.go_back();
        assert_eq!(app.screen, Screen::Lesson);
    }

    /// Draws every screen at the default and the smallest window size into target/snapshots.
    #[test]
    #[ignore = "writes images to look at"]
    fn render_screens() {
        use crate::snapshot::Stage;
        let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/snapshots");
        std::fs::create_dir_all(&out).unwrap();

        let result = |ok: bool, title: &str, detail: &str| {
            Some(CheckResult {
                ok,
                title: title.into(),
                detail: detail.into(),
            })
        };
        let learner = |lesson: &str, step: usize| {
            let mut progress = at(lesson, step);
            let phase: u8 = lesson.split('.').next().unwrap().parse().unwrap();
            for done in course().lessons.iter().filter(|l| l.phase < phase) {
                progress.completed.push(Progress::done_key(1, &done.id));
            }
            progress.set_saved_step(1, lesson, step);
            progress.xp = 545;
            progress.streak = 1;
            progress.badges = vec!["P1 CLI Apprentice".into(), "P1 Identity".into()];
            progress.set_note("1:0.3".into(), "Made rg-p0-basics in centralindia.\n\nThe bare word LOCATION failed.".into());
            progress.set_recall("1:0.5:3".into(), "The lock blocked the delete until I removed it.".into());
            app(progress)
        };

        for (width, height) in [(1180, 780), (960, 620)] {
            let shoot = |name: &str, mut app: CoachApp, act: &dyn Fn(&mut Stage, &mut CoachApp)| {
                let mut stage = Stage::new(width, height);
                stage.settle(|ctx| app.draw(ctx));
                act(&mut stage, &mut app);
                stage.save(&out.join(format!("{name}-{width}.bmp")));
            };
            let on = |mut app: CoachApp, screen: Screen| {
                app.go_to(screen);
                app
            };
            let idle = |_: &mut Stage, _: &mut CoachApp| {};
            let bottom = |stage: &mut Stage, app: &mut CoachApp| {
                stage.scroll(600.0, 300.0, 5000.0, |ctx| app.draw(ctx));
            };

            shoot("learn", learner("2.1", 1), &idle);
            shoot("learn-phase", learner("2.1", 1), &|stage, app| {
                stage.scroll(600.0, 400.0, 420.0, |ctx| app.draw(ctx));
            });
            shoot("more-menu", learner("2.1", 1), &|stage, app| {
                stage.click_text("More", |ctx| app.draw(ctx));
            });
            shoot("pass-menu", learner("2.1", 1), &|stage, app| {
                stage.click_text("Pass 1", |ctx| app.draw(ctx));
            });
            shoot("learn-setup", learner("2.1", 1), &|stage, app| {
                bottom(stage, app);
                app.tools = result(false, "1 tool is missing", "Azure CLI: found\nDocker: not on PATH");
                stage.click_text("Setup", |ctx| app.draw(ctx));
                bottom(stage, app);
            });
            shoot("jump", learner("2.1", 1), &|stage, app| {
                app.pending_jump = Some(3);
                stage.settle(|ctx| app.draw(ctx));
            });
            shoot("lesson-notes", learner("2.1", 1), &|stage, app| {
                stage.click_text("Continue", |ctx| app.draw(ctx));
            });
            shoot("lesson-mission", on(learner("2.2", 0), Screen::Lesson), &idle);
            shoot("lesson-lab", on(learner("2.2", 7), Screen::Lesson), &idle);
            shoot("lesson-lab-open", on(learner("2.2", 7), Screen::Lesson), &|stage, app| {
                app.paste_draft = "SkuNotAvailable".into();
                app.coach_notes = coach::coach_paste("SkuNotAvailable", "", "");
                bottom(stage, app);
                stage.click_text("Get feedback on what you ran", |ctx| app.draw(ctx));
                bottom(stage, app);
                let vars = "Lab variables (3)";
                stage.click_text(vars, |ctx| app.draw(ctx));
                bottom(stage, app);
            });
            shoot("lesson-vars", on(learner("2.5", 2), Screen::Lesson), &|stage, app| {
                bottom(stage, app);
                let vars = format!(
                    "Lab variables ({})",
                    vars::vars_for_lesson(app.lesson().unwrap()).len()
                );
                stage.click_text(&vars, |ctx| app.draw(ctx));
                bottom(stage, app);
            });
            shoot("lesson-failed", on(learner("2.2", 7), Screen::Lesson), &|stage, app| {
                app.check = result(false, "nsg-app is not attached to snet-app", "Until it is attached, snet-app does not use its rules. Run the subnet update from this lesson, then check again.");
                app.check_arrived = true;
                stage.settle(|ctx| app.draw(ctx));
            });
            shoot("lesson-passed", on(learner("2.2", 7), Screen::Lesson), &|stage, app| {
                app.check = result(true, "Check passed", "nsg-app is attached to snet-app, and allow-ssh-myip allows SSH only from 203.0.113.7/32.");
                app.check_arrived = true;
                stage.settle(|ctx| app.draw(ctx));
            });
            shoot("lesson-break", on(learner("6.4", 7), Screen::Lesson), &bottom);
            shoot("lesson-pass2", {
                let mut app = on(learner("2.2", 2), Screen::Lesson);
                app.progress.pass = 2;
                app
            }, &idle);
            shoot("quiz-start", learner("2.1", 1), &|stage, app| {
                stage.click_text("Quiz", |ctx| app.draw(ctx));
            });
            shoot("quiz", learner("2.1", 1), &|stage, app| {
                stage.click_text("Quiz", |ctx| app.draw(ctx));
                stage.click_text("Start", |ctx| app.draw(ctx));
                app.quiz.as_mut().unwrap().selected = Some(1);
                stage.settle(|ctx| app.draw(ctx));
            });
            shoot("quiz-wrong", learner("2.1", 1), &|stage, app| {
                stage.click_text("Quiz", |ctx| app.draw(ctx));
                stage.click_text("Start", |ctx| app.draw(ctx));
                let quiz = app.quiz.as_mut().unwrap();
                quiz.selected = Some((quiz.answer + 1) % 4);
                app.reveal_answer();
                stage.settle(|ctx| app.draw(ctx));
            });
            shoot("notes", on(learner("2.1", 1), Screen::Journal), &idle);
            shoot("glossary", on(learner("2.1", 1), Screen::Glossary), &idle);
            shoot("glossary-from-lesson", on(learner("2.2", 0), Screen::Lesson), &|stage, app| {
                stage.scroll(600.0, 400.0, 900.0, |ctx| app.draw(ctx));
                stage.click_text("VNet", |ctx| app.draw(ctx));
            });
            shoot("references", on(learner("2.1", 1), Screen::Refs), &idle);
            shoot("leftovers", on(learner("2.1", 1), Screen::Cost), &|stage, app| {
                let list: String = (1..=40)
                    .map(|n| format!("rg-p2-network  resource-{n}  Microsoft.Network/virtualNetworks\n"))
                    .collect();
                app.leftovers = result(true, "Leftover groups", &list);
                stage.settle(|ctx| app.draw(ctx));
                bottom(stage, app);
            });
            shoot("notice", learner("2.1", 1), &|stage, app| {
                app.notice = Some(Notice {
                    tone: Tone::Warn,
                    text: "progress.json could not be read (expected value at line 1 column 1). The last backup was loaded. The damaged file was kept as progress.json.damaged-1798513380.".into(),
                    sticky: true,
                });
                stage.settle(|ctx| app.draw(ctx));
            });
        }
    }

    #[test]
    fn note_headings_are_readable() {
        let course = course();
        assert!(note_heading(Some(&course), "1:0.3").starts_with("Pass 1, Lesson 0.3: "));
        assert!(note_heading(Some(&course), "2:0.3:4").starts_with("Pass 2, Lesson 0.3, step 5: "));
        assert_eq!(note_heading(None, "odd"), "odd");
    }
}
