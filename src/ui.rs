use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use eframe::egui::{
    self, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui,
};

use crate::check::{self, CheckResult};
use crate::coach;
use crate::content;
use crate::glossary;
use crate::mcq;
use crate::model::{pass_name, Course, Lesson, Mcq, Progress, Step, StepKind};
use crate::progress;
use crate::theme::{self, Palette};
use crate::vars;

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
        "kubectl quick reference",
        "https://kubernetes.io/docs/reference/kubectl/quick-reference/",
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Lesson,
    Quiz,
    Cost,
    Journal,
    Refs,
    Glossary,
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
    last_correct: Option<bool>,
}

pub struct CoachApp {
    course: Option<Course>,
    load_error: Option<String>,
    progress: Progress,
    screen: Screen,
    nav_stack: Vec<Screen>,
    hint_open: bool,
    check: Option<CheckResult>,
    check_rx: Option<Receiver<CheckResult>>,
    check_running: bool,
    leftovers: Option<CheckResult>,
    leftover_rx: Option<Receiver<CheckResult>>,
    leftover_scanning: bool,
    tools: Option<CheckResult>,
    tools_rx: Option<Receiver<CheckResult>>,
    tools_scanning: bool,
    note_draft: String,
    recall_draft: String,
    paste_draft: String,
    coach_notes: Vec<String>,
    glossary_query: String,
    status: String,
    quiz: Option<QuizSession>,
    pending_jump: Option<u8>,
}

impl CoachApp {
    pub fn new() -> Self {
        let (course, load_error) = match content::load_course() {
            Ok(c) => (Some(c), None),
            Err(e) => (None, Some(e)),
        };
        let progress = progress::load();
        Self {
            course,
            load_error,
            progress,
            screen: Screen::Home,
            nav_stack: Vec::new(),
            hint_open: false,
            check: None,
            check_rx: None,
            check_running: false,
            leftovers: None,
            leftover_rx: None,
            leftover_scanning: false,
            tools: None,
            tools_rx: None,
            tools_scanning: false,
            note_draft: String::new(),
            recall_draft: String::new(),
            paste_draft: String::new(),
            coach_notes: Vec::new(),
            glossary_query: String::new(),
            status: String::new(),
            quiz: None,
            pending_jump: None,
        }
    }

    fn start_check(&mut self, check: String) {
        if self.check_running {
            return;
        }
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(check::run_check(&check));
        });
        self.check_rx = Some(rx);
        self.check_running = true;
        self.check = None;
    }

    fn poll_check(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.check_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.check = Some(result);
                self.check_rx = None;
                self.check_running = false;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.check = Some(CheckResult {
                    ok: false,
                    title: "Check stopped".into(),
                    detail: "Azure CLI ended before the check finished. Try again.".into(),
                });
                self.check_rx = None;
                self.check_running = false;
            }
        }
    }

    fn start_tool_scan(&mut self) {
        if self.tools_scanning {
            return;
        }
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(check::scan_tools());
        });
        self.tools_rx = Some(rx);
        self.tools_scanning = true;
        self.tools = None;
    }

    fn poll_tool_scan(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.tools_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.tools = Some(result);
                self.tools_rx = None;
                self.tools_scanning = false;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.tools = Some(CheckResult {
                    ok: false,
                    title: "Tool scan stopped".into(),
                    detail: "The local tool check ended early. Try again.".into(),
                });
                self.tools_rx = None;
                self.tools_scanning = false;
            }
        }
    }

    fn start_leftover_scan(&mut self) {
        if self.leftover_scanning {
            return;
        }
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(check::scan_leftovers());
        });
        self.leftover_rx = Some(rx);
        self.leftover_scanning = true;
        self.leftovers = None;
    }

    fn poll_leftover_scan(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.leftover_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.leftovers = Some(result);
                self.leftover_rx = None;
                self.leftover_scanning = false;
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                self.leftovers = Some(CheckResult {
                    ok: false,
                    title: "Scan stopped".into(),
                    detail: "The leftover scan ended before Azure CLI returned. Try again.".into(),
                });
                self.leftover_rx = None;
                self.leftover_scanning = false;
            }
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
        if let Err(e) = progress::save(&self.progress) {
            self.status = format!("Could not save progress: {e}");
        }
    }

    fn open_lesson(&mut self, id: &str) {
        self.progress.current_lesson = id.to_string();
        self.progress.current_step = self.progress.saved_step(self.progress.pass, id);
        self.hint_open = false;
        self.check = None;
        self.check_running = false;
        self.check_rx = None;
        self.coach_notes.clear();
        self.paste_draft.clear();
        self.go_to(Screen::Lesson);
        self.sync_note_draft();
        self.persist();
    }

    fn go_to(&mut self, screen: Screen) {
        if self.screen == screen {
            return;
        }
        self.nav_stack.push(self.screen);
        if self.nav_stack.len() > 24 {
            self.nav_stack.remove(0);
        }
        self.screen = screen;
    }

    fn go_back(&mut self) {
        if let Some(prev) = self.nav_stack.pop() {
            self.screen = prev;
            if prev == Screen::Lesson {
                self.sync_note_draft();
            }
        }
    }

    fn can_go_back(&self) -> bool {
        !self.nav_stack.is_empty()
    }

    fn back_label(&self) -> String {
        match self.nav_stack.last().copied() {
            Some(Screen::Lesson) => "Back to lesson".into(),
            Some(Screen::Home) => "Back to Home".into(),
            Some(Screen::Glossary) => "Back to glossary".into(),
            Some(Screen::Journal) => "Back to notes".into(),
            Some(Screen::Refs) => "Back to references".into(),
            Some(Screen::Cost) => "Back to leftover scan".into(),
            Some(Screen::Quiz) => "Back to quiz".into(),
            None => "Back".into(),
        }
    }

    fn lesson<'a>(&'a self) -> Option<&'a Lesson> {
        let course = self.course.as_ref()?;
        course
            .lessons
            .iter()
            .find(|l| l.id == self.progress.current_lesson)
            .or_else(|| course.lessons.first())
    }

    fn lesson_unlocked(&self, lesson: &Lesson) -> bool {
        let Some(course) = &self.course else {
            return false;
        };
        lesson_is_unlocked(course, &self.progress, lesson)
    }

    fn start_from_phase(&mut self, phase: u8) {
        let Some(course) = self.course.clone() else {
            return;
        };
        let Some(first) = course.lessons.iter().find(|lesson| lesson.phase == phase) else {
            return;
        };
        for lesson in course.lessons.iter().filter(|lesson| lesson.phase < phase) {
            let key = Progress::done_key(self.progress.pass, &lesson.id);
            if !self.progress.completed.iter().any(|done| done == &key) {
                self.progress.completed.push(key);
                self.progress.xp = self.progress.xp.saturating_add(lesson.xp);
            }
            self.award_phase_badge(lesson.phase);
        }
        self.progress.current_lesson = first.id.clone();
        self.progress.current_step = 0;
        self.progress
            .set_saved_step(self.progress.pass, &first.id, 0);
        self.hint_open = false;
        self.check = None;
        self.pending_jump = None;
        self.go_to(Screen::Lesson);
        self.status = format!(
            "Started at Phase {phase}. Earlier lessons are marked done for this pass."
        );
        self.sync_note_draft();
        self.persist();
    }

    fn pass_complete(&self, pass: u8) -> bool {
        let Some(course) = &self.course else {
            return false;
        };
        course
            .lessons
            .iter()
            .filter(|l| l.must_do && !l.optional)
            .all(|l| self.progress.is_done(pass, &l.id))
    }
}

impl eframe::App for CoachApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_leftover_scan(ctx);
        self.poll_check(ctx);
        self.poll_tool_scan(ctx);
        if ctx.input(|i| i.modifiers.alt && i.key_pressed(egui::Key::ArrowLeft)) {
            self.go_back();
        }
        let p = theme::palette();
        egui::TopBottomPanel::top("top")
            .frame(
                Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.line))
                    .inner_margin(Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| self.top_bar(ui, p));

        egui::SidePanel::left("nav")
            .resizable(true)
            .default_width(292.0)
            .width_range(250.0..=360.0)
            .frame(
                Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.line))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| self.nav(ui, p));

        egui::SidePanel::right("side")
            .resizable(true)
            .default_width(268.0)
            .width_range(230.0..=340.0)
            .frame(
                Frame::new()
                    .fill(p.card)
                    .stroke(Stroke::new(1.0_f32, p.line))
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| self.side(ui, p));
            });

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin::symmetric(22, 18)))
            .show(ctx, |ui| match self.screen {
                Screen::Home => self.home(ui, p),
                Screen::Lesson => self.lesson_view(ui, p),
                Screen::Quiz => self.quiz_view(ui, p),
                Screen::Cost => self.cost(ui, p),
                Screen::Journal => self.journal(ui, p),
                Screen::Refs => self.refs(ui, p),
                Screen::Glossary => self.glossary_view(ui, p),
            });
        self.jump_confirm(ctx, p);
    }
}

impl CoachApp {
    fn top_bar(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            if self.can_go_back() {
                if ghost_button(ui, p, &self.back_label())
                    .on_hover_text("Alt+Left also goes back.")
                    .clicked()
                {
                    self.go_back();
                }
                ui.add_space(8.0);
            }
            ui.label(RichText::new("Azure Coach").strong().size(20.0).color(p.accent));
            ui.label(
                RichText::new("Hands first. Break it. Then name what happened.")
                    .color(p.muted)
                    .size(13.0),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                stat_chip(ui, p, &format!("quiz {}", self.progress.mcq_streak));
                stat_chip(ui, p, &format!("streak {}", self.progress.streak));
                stat_chip(ui, p, &format!("{} XP", self.progress.xp));
                stat_chip(
                    ui,
                    p,
                    &format!("Pass {} · {}", self.progress.pass, pass_name(self.progress.pass)),
                );
            });
        });
    }

    fn nav(&mut self, ui: &mut Ui, p: Palette) {
        ui.label(RichText::new("Navigate").small().color(p.muted));
        ui.add_space(6.0);
        if nav_item(ui, p, self.screen == Screen::Home, "Home") {
            self.go_to(Screen::Home);
        }
        let quiz_selected =
            self.screen == Screen::Quiz && self.quiz.as_ref().map(|q| !q.finish_lesson).unwrap_or(false);
        if nav_item(ui, p, quiz_selected, "Quiz") {
            self.start_practice_quiz();
        }
        if nav_item(ui, p, self.screen == Screen::Cost, "Leftover scan") {
            self.go_to(Screen::Cost);
        }
        if nav_item(ui, p, self.screen == Screen::Journal, "Notes") {
            self.go_to(Screen::Journal);
        }
        if nav_item(ui, p, self.screen == Screen::Refs, "References") {
            self.go_to(Screen::Refs);
        }
        if nav_item(ui, p, self.screen == Screen::Glossary, "Glossary") {
            self.go_to(Screen::Glossary);
        }
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(RichText::new("Lessons").small().color(p.muted));
        let Some(course) = self.course.clone() else {
            ui.label(RichText::new("Course failed to load").color(p.danger));
            return;
        };
        ScrollArea::vertical().show(ui, |ui| {
            for phase in &course.phases {
                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!("Phase {}  {}", phase.id, phase.title))
                            .small()
                            .color(p.muted),
                    )
                    .wrap(),
                );
                for lesson in course.lessons.iter().filter(|l| l.phase == phase.id) {
                    let done = self.progress.is_done(self.progress.pass, &lesson.id);
                    let unlocked = self.lesson_unlocked(lesson);
                    let current = self.screen == Screen::Lesson && self.progress.current_lesson == lesson.id;
                    let (mark, mark_color) = if done {
                        ('\u{E73E}', p.ok)
                    } else if unlocked {
                        ('\u{E76C}', p.accent)
                    } else {
                        ('\u{E72E}', p.muted)
                    };
                    let label = format!("{}  {}", lesson.id, lesson.title);
                    if lesson_row(ui, current, unlocked, mark, mark_color, &label, p) {
                        self.open_lesson(&lesson.id);
                    }
                }
            }
        });
    }

    fn side(&mut self, ui: &mut Ui, p: Palette) {
        section_label(ui, p, "This pass");
        ui.label(RichText::new(pass_name(self.progress.pass)).strong().color(p.accent));
        ui.label(
            RichText::new(match self.progress.pass {
                1 => "Commands are shown. Learn the platform.",
                2 => "Mission first. Hint if you stall.",
                _ => "Mission only. Write the commands yourself.",
            })
            .color(p.muted)
            .small(),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for pass in 1..=3 {
                let enabled = pass == 1 || self.pass_complete(pass - 1) || self.progress.pass >= pass;
                ui.add_enabled_ui(enabled, |ui| {
                    let selected = self.progress.pass == pass;
                    let label = RichText::new(format!("Pass {pass}")).color(if selected {
                        p.on_accent
                    } else {
                        p.text
                    });
                    let button = if selected {
                        egui::Button::new(label).fill(p.accent)
                    } else {
                        egui::Button::new(label).fill(p.raised)
                    };
                    if ui.add(button).clicked() {
                        self.progress.pass = pass;
                        self.progress.current_step = 0;
                        self.hint_open = false;
                        self.persist();
                    }
                });
            }
        });
        ui.add_space(12.0);
        section_label(ui, p, "Lab variables");
        ui.label(
            RichText::new("Keep one PowerShell window. Hover a name for the meaning.")
                .color(p.muted)
                .small(),
        );
        ui.add_space(6.0);
        if let Some(lesson) = self.lesson() {
            let vars = vars::vars_for_lesson(lesson);
            if vars.is_empty() {
                ui.label(RichText::new("This lesson needs no saved variables.").color(p.muted).small());
            } else {
                ui.horizontal_wrapped(|ui| {
                    for var in vars {
                        chip(ui, p, &format!("${}", var.name)).on_hover_text(var.meaning);
                    }
                });
            }
        } else {
            ui.label(RichText::new("Open a lesson to see its variables.").color(p.muted).small());
        }
        ui.add_space(12.0);
        section_label(ui, p, "Quiz");
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        ui.label(
            RichText::new(format!(
                "{} · quiz streak {}",
                mcq::difficulty_name(level),
                self.progress.mcq_streak
            ))
            .color(p.accent),
        );
        ui.label(
            RichText::new("One check at the end of each phase.")
                .color(p.muted)
                .small(),
        );
        ui.label(
            RichText::new(format!(
                "{} / {} correct",
                self.progress.mcq_correct, self.progress.mcq_answered
            ))
            .color(p.muted)
            .small(),
        );
        ui.add_space(12.0);
        section_label(ui, p, "Badges");
        if self.progress.badges.is_empty() {
            ui.label(RichText::new("Finish a phase to earn one.").color(p.muted).small());
        } else {
            ui.horizontal_wrapped(|ui| {
                for b in &self.progress.badges {
                    chip(ui, p, b);
                }
            });
        }
        ui.add_space(12.0);
        section_label(ui, p, "Roadmap");
        ui.label(
            RichText::new("The original markdown is unchanged. Follow that file if you prefer it.")
                .color(p.muted)
                .small(),
        );
        if !self.status.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(&self.status).color(p.warn).small());
        }
    }

    fn home(&mut self, ui: &mut Ui, p: Palette) {
        if let Some(err) = &self.load_error {
            ui.colored_label(p.danger, err);
            return;
        }
        let Some(course) = self.course.clone() else {
            return;
        };
        ScrollArea::vertical().show(ui, |ui| {
        page_title(ui, p, &course.title, "You type every az command in PowerShell. The coach waits, checks read-only, then explains.");
        let done = course
            .lessons
            .iter()
            .filter(|l| self.progress.is_done(self.progress.pass, &l.id))
            .count();
        card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Pass {} progress", self.progress.pass)).strong());
                ui.label(
                    RichText::new(format!("{done} of {} lessons", course.lessons.len())).color(p.muted),
                );
            });
            ui.add_space(6.0);
            progress_bar(ui, p, done as f32 / course.lessons.len().max(1) as f32);
            if let Some(lesson) = self.lesson() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!("Next up: Lesson {}  {}", lesson.id, lesson.title))
                        .color(p.accent),
                );
            }
            ui.add_space(10.0);
            if primary_button(ui, p, "Continue").clicked() {
                let id = self
                    .lesson()
                    .map(|l| l.id.clone())
                    .or_else(|| course.lessons.first().map(|l| l.id.clone()));
                if let Some(id) = id {
                    self.open_lesson(&id);
                }
            }
        });
        ui.add_space(12.0);
        card(ui, p, |ui| {
            ui.label(RichText::new("How a lesson works").strong());
            ui.label("Mission, lab in PowerShell, break it, look, short explanation, then tear down when the phase says so. One MCQ at the end of the phase.");
            ui.label(
                RichText::new("Keep one PowerShell window so $RG stays alive. Glossary and lab variables stay one click away. Use Back to return to the lesson.")
                    .color(p.muted)
                    .small(),
            );
        });
        ui.add_space(12.0);
        card(ui, p, |ui| {
            ui.label(RichText::new("Lab tools").strong());
            ui.label(
                RichText::new("Checks whether az, Docker, kubectl, Helm, and the MySQL client are on PATH. It does not install anything.")
                    .color(p.muted)
                    .small(),
            );
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!self.tools_scanning, |ui| {
                    if ui.button("Check tools").clicked() {
                        self.start_tool_scan();
                    }
                });
                if self.tools_scanning {
                    ui.spinner();
                    ui.label(RichText::new("Looking for local tools…").color(p.muted));
                }
            });
            if let Some(r) = &self.tools {
                ui.label(RichText::new(&r.title).color(if r.ok { p.ok } else { p.warn }));
                ui.label(&r.detail);
            }
        });
        ui.add_space(16.0);
        card(ui, p, |ui| {
            ui.label(RichText::new("Already finished earlier phases?").strong());
            ui.label(
                RichText::new("Start at a later phase. Lessons before it are marked done for this pass. Use this only if you already did those labs.")
                    .color(p.muted)
                    .small(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for phase in course.phases.iter().filter(|phase| phase.id > 0) {
                    if ui.button(format!("Phase {}", phase.id)).clicked() {
                        self.pending_jump = Some(phase.id);
                    }
                }
            });
        });
        ui.add_space(16.0);
        ui.label(RichText::new("Phases").strong().size(18.0));
        ui.add_space(8.0);
        for phase in &course.phases {
            let total = course.lessons.iter().filter(|l| l.phase == phase.id).count();
            let n = course
                .lessons
                .iter()
                .filter(|l| l.phase == phase.id && self.progress.is_done(self.progress.pass, &l.id))
                .count();
            card(ui, p, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Phase {}  {}", phase.id, phase.title))
                            .strong()
                            .color(p.accent),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{n}/{total}  ·  {}", phase.hours)).color(p.muted));
                    });
                });
                ui.add_space(4.0);
                progress_bar(ui, p, n as f32 / total.max(1) as f32);
                ui.add_space(6.0);
                ui.label(&phase.goal);
                ui.label(RichText::new(&phase.why).color(p.muted).small());
            });
            ui.add_space(8.0);
        }
        });
    }

    fn cost(&mut self, ui: &mut Ui, p: Palette) {
        page_title(
            ui,
            p,
            "Leftover scan",
            "Read-only. Lists groups and resources, and flags AKS, MySQL, VMs, and private endpoints.",
        );
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.leftover_scanning, |ui| {
                if ui.button("Scan subscription").clicked() {
                    self.start_leftover_scan();
                }
            });
            if self.leftover_scanning {
                ui.spinner();
                ui.label(RichText::new("Scanning subscription…").color(p.muted));
            }
        });
        if self.leftover_scanning {
            ui.add_space(8.0);
            card(ui, p, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Asking Azure for resource groups. The window stays usable while this runs.");
                });
            });
        }
        if let Some(r) = &self.leftovers {
            ui.add_space(8.0);
            card(ui, p, |ui| {
                ui.label(RichText::new(&r.title).strong().color(if r.ok { p.ok } else { p.danger }));
                ui.label(&r.detail);
            });
        }
    }

    fn lesson_view(&mut self, ui: &mut Ui, p: Palette) {
        let Some(lesson) = self.lesson().cloned() else {
            ui.label("No lesson loaded.");
            return;
        };
        if lesson.steps.is_empty() {
            ui.label("This lesson has no steps.");
            return;
        }
        let step_i = self.progress.current_step.min(lesson.steps.len() - 1);
        let step = lesson.steps[step_i].clone();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Lesson {}  ·  {}", lesson.id, lesson.title))
                    .strong()
                    .size(22.0),
            );
            if lesson.optional {
                ui.label(RichText::new("optional").color(p.warn).small());
            }
        });
        ui.horizontal(|ui| {
            chip(ui, p, step.kind.label());
            ui.label(
                RichText::new(format!("Step {} of {}", step_i + 1, lesson.steps.len())).color(p.muted),
            );
        });
        ui.add_space(6.0);
        progress_bar(
            ui,
            p,
            (step_i + 1) as f32 / lesson.steps.len().max(1) as f32,
        );
        ui.label(RichText::new(&lesson.roadmap_heading).color(p.muted).small());
        ui.add_space(10.0);

        ScrollArea::vertical().show(ui, |ui| {
            card(ui, p, |ui| {
                ui.label(RichText::new(&step.title).strong().size(17.0));
                ui.add_space(4.0);
                let body = step_body(&step, self.progress.pass);
                if !body.is_empty() {
                    ui.label(body);
                }
                if !step.explain.is_empty() {
                    ui.add_space(6.0);
                    ui.label(&step.explain);
                }
                if !step.stack.is_empty() && matches!(step.kind, StepKind::Explain | StepKind::Mission)
                {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Your stack: {}", step.stack)).color(p.muted));
                }
                if self.progress.pass >= 2 && step.kind == StepKind::Explain {
                    let depth = if !step.depth.is_empty() {
                        step.depth.clone()
                    } else {
                        self.course
                            .as_ref()
                            .and_then(|c| c.phase_meta(lesson.phase))
                            .map(|m| m.why.clone())
                            .unwrap_or_default()
                    };
                    if !depth.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new(depth).color(p.accent));
                    }
                }
                if self.progress.pass >= 3
                    && self.is_phase_checkpoint(&lesson)
                    && step_i + 1 >= lesson.steps.len()
                {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Questions to ask your team").strong());
                    for q in TEAM_QUESTIONS {
                        ui.label(format!("· {q}"));
                    }
                }

                if step.kind == StepKind::Mission && self.progress.pass == 1 {
                    let commands: Vec<String> = lesson
                        .steps
                        .iter()
                        .filter(|s| !s.command.is_empty())
                        .map(|s| s.command.clone())
                        .collect();
                    if !commands.is_empty() {
                        ui.add_space(8.0);
                        ui.label(RichText::new("Commands for this lesson").strong());
                        ui.label(
                            RichText::new("Pass 1 shows them here and again on each lab step.")
                                .color(p.muted)
                                .small(),
                        );
                        for command in commands {
                            ui.add_space(6.0);
                            command_block(ui, p, &command);
                        }
                    }
                }

                let show_command = should_show_command(self.progress.pass, self.hint_open, &step);
                if !step.command.is_empty() {
                    ui.add_space(8.0);
                    if show_command {
                        if self.progress.pass >= 2 && !step.hint.is_empty() {
                            ui.label(RichText::new(&step.hint).color(p.muted).small());
                        }
                        command_block(ui, p, &step.command);
                    } else if ui.button("Hint: show the command").clicked() {
                        self.hint_open = true;
                        if self.progress.pass == 3 {
                            self.progress.xp = self.progress.xp.saturating_sub(2);
                        }
                        self.progress.hints_used = self.progress.hints_used.saturating_add(1);
                        self.persist();
                    } else {
                        ui.label(
                            RichText::new("Try it from the mission first. Hint is there if you stall.")
                                .color(p.muted)
                                .small(),
                        );
                    }
                }

                if !step.look_for.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Look for").strong());
                    for item in &step.look_for {
                        ui.label(format!("· {item}"));
                    }
                }

                if !step.question.is_empty()
                    && matches!(step.kind, StepKind::Question | StepKind::Break)
                {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&step.question).color(p.warn));
                    ui.label(
                        RichText::new("Write the answer in your own words before you continue.")
                            .color(p.muted)
                            .small(),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.recall_draft)
                            .desired_width(f32::INFINITY)
                            .desired_rows(4),
                    );
                }

                if matches!(
                    step.kind,
                    StepKind::Lab | StepKind::Break | StepKind::Look | StepKind::Teardown
                ) {
                    ui.add_space(8.0);
                    ui.label(RichText::new("Paste what you ran").strong());
                    ui.label(
                        RichText::new("Optional. Paste the command and the PowerShell output. Azure Coach comments on traps. It does not watch the terminal.")
                            .color(p.muted)
                            .small(),
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.paste_draft)
                            .desired_width(f32::INFINITY)
                            .desired_rows(4),
                    );
                    if ui.button("Coach this paste").clicked() {
                        self.coach_notes = coach::coach_paste(
                            &self.paste_draft,
                            &step.command,
                            &step.fail_hint,
                        );
                    }
                    for note in &self.coach_notes {
                        ui.label(RichText::new(note).color(p.warn));
                    }
                }

                let last_step = step_i + 1 >= lesson.steps.len();
                let show_notes = step.kind == StepKind::Notes
                    || (last_step && !lesson.steps.iter().any(|s| s.kind == StepKind::Notes));
                if show_notes {
                    ui.add_space(8.0);
                    if self.progress.pass >= 2 {
                        let prev_key = format!("{}:{}", self.progress.pass - 1, lesson.id);
                        let prev = self.progress.note(&prev_key).to_string();
                        if !prev.is_empty() {
                            ui.label(RichText::new("Your previous pass").color(p.muted).small());
                            ui.label(prev);
                            ui.add_space(6.0);
                        }
                    }
                    let drawing = step.kind == StepKind::Notes
                        && (step.title.to_ascii_lowercase().contains("draw")
                            || step.body.to_ascii_lowercase().contains("draw"));
                    if drawing {
                        ui.label("Type the boxes and arrows here. Paper is fine too; this box keeps your copy.");
                    } else {
                        ui.label("Write what you created, what broke, and what surprised you.");
                    }
                    ui.add(
                        egui::TextEdit::multiline(&mut self.note_draft)
                            .desired_width(f32::INFINITY)
                            .desired_rows(8),
                    );
                }

                if step.kind == StepKind::Read {
                    ui.add_space(6.0);
                    for link in &step.links {
                        ui.hyperlink_to(&link.label, &link.url);
                    }
                }

                if step.kind == StepKind::Teardown {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("You run the delete. Azure Coach will not delete resources for you.")
                            .color(p.warn),
                    );
                }

                let mut hay = format!("{} {} {}", step.title, step_body(&step, self.progress.pass), step.command);
                hay.push(' ');
                hay.push_str(&step.hint);
                let words = glossary::terms_in(&hay);
                if !words.is_empty() {
                    ui.add_space(10.0);
                    ui.label(RichText::new("Words on this step").strong());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        for term in words.into_iter().take(6) {
                            chip(ui, p, term.name).on_hover_text(term.meaning);
                        }
                    });
                    ui.add_space(6.0);
                    if ghost_button(ui, p, "Open glossary").clicked() {
                        self.go_to(Screen::Glossary);
                    }
                }
            });

            if self.check_running {
                ui.add_space(8.0);
                card(ui, p, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Asking Azure. The window stays usable while this runs.");
                    });
                });
            }
            if let Some(result) = &self.check {
                ui.add_space(8.0);
                card(ui, p, |ui| {
                    ui.label(
                        RichText::new(&result.title)
                            .strong()
                            .color(if result.ok { p.ok } else { p.danger }),
                    );
                    ui.label(&result.detail);
                    if !result.ok && !step.fail_hint.is_empty() {
                        ui.label(RichText::new(&step.fail_hint).color(p.warn));
                    }
                });
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(step_i > 0, egui::Button::new("Previous step"))
                .clicked()
            {
                self.progress.current_step = step_i - 1;
                self.hint_open = false;
                self.check = None;
                self.coach_notes.clear();
                self.sync_note_draft();
                self.persist();
            }

            let needs_check = matches!(
                step.kind,
                StepKind::Lab | StepKind::Break | StepKind::Check | StepKind::Teardown
            ) && !step.check.is_empty();

            if needs_check {
                ui.add_enabled_ui(!self.check_running, |ui| {
                    if ui.button("I ran it — check").clicked() {
                        self.start_check(step.check.clone());
                    }
                });
            }

            let check_ok = if needs_check {
                self.check.as_ref().map(|c| c.ok).unwrap_or(false)
                    || step.check == "self"
                    || step.check == "self_attest"
            } else {
                true
            };
            let needs_recall = !step.question.is_empty()
                && matches!(step.kind, StepKind::Question | StepKind::Break);
            let recall_ok = !needs_recall || self.recall_draft.trim().len() >= 12;
            let can_advance = check_ok && recall_ok && !self.check_running;

            let last = step_i + 1 >= lesson.steps.len();
            let phase_check = last && self.is_phase_checkpoint(&lesson);
            let next_label = if phase_check {
                "Phase check"
            } else if last {
                "Finish lesson"
            } else {
                "Next"
            };
            if ui
                .add_enabled(
                    can_advance,
                    egui::Button::new(RichText::new(next_label).color(p.on_accent).strong())
                        .fill(p.accent),
                )
                .clicked()
            {
                if needs_recall {
                    let key = format!("{}:{}:{}", self.progress.pass, lesson.id, step_i);
                    self.progress.set_recall(key, self.recall_draft.clone());
                }
                let show_notes = step.kind == StepKind::Notes
                    || (last && !lesson.steps.iter().any(|s| s.kind == StepKind::Notes));
                if show_notes {
                    let key = format!("{}:{}", self.progress.pass, lesson.id);
                    self.progress.set_note(key, self.note_draft.clone());
                }
                if phase_check {
                    self.start_phase_quiz(&lesson);
                } else if last {
                    self.finish_lesson(&lesson);
                } else {
                    self.progress.current_step = step_i + 1;
                    self.hint_open = false;
                    self.check = None;
                    self.coach_notes.clear();
                    self.paste_draft.clear();
                    self.sync_note_draft();
                    self.persist();
                }
            }
        });
    }

    fn is_phase_checkpoint(&self, lesson: &Lesson) -> bool {
        let Some(course) = &self.course else {
            return false;
        };
        course
            .lessons
            .iter()
            .filter(|l| l.phase == lesson.phase)
            .last()
            .map(|l| l.id == lesson.id)
            .unwrap_or(false)
    }

    fn start_phase_quiz(&mut self, lesson: &Lesson) {
        let Some(course) = &self.course else {
            self.finish_lesson(lesson);
            return;
        };
        let phase_ids: Vec<String> = course
            .lessons
            .iter()
            .filter(|l| l.phase == lesson.phase)
            .map(|l| l.id.clone())
            .collect();
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        let questions = mcq::pick_review(&course.mcqs, &phase_ids, level, 1);
        if questions.is_empty() {
            self.finish_lesson(lesson);
            return;
        }
        self.quiz = Some(Self::session(lesson.id.clone(), questions, true, self.progress.mcq_streak));
        self.go_to(Screen::Quiz);
        self.status = format!(
            "One check for phase {}. Difficulty follows your streaks.",
            lesson.phase
        );
    }

    fn start_practice_quiz(&mut self) {
        let Some(course) = &self.course else {
            return;
        };
        let done: Vec<String> = course
            .lessons
            .iter()
            .filter(|l| self.is_phase_checkpoint(l) && self.progress.is_done(self.progress.pass, &l.id))
            .map(|l| l.id.clone())
            .collect();
        if done.is_empty() {
            self.status = "Finish a phase first. The check comes after the labs.".into();
            self.go_to(Screen::Home);
            return;
        }
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        let questions = mcq::pick_review(&course.mcqs, &done, level, 3);
        if questions.is_empty() {
            self.status = "No quiz questions loaded.".into();
            return;
        }
        self.quiz = Some(Self::session(String::new(), questions, false, self.progress.mcq_streak));
        self.go_to(Screen::Quiz);
    }

    fn session(lesson_id: String, questions: Vec<Mcq>, finish_lesson: bool, streak: u32) -> QuizSession {
        let first = questions[0].clone();
        let (choices, answer) = mcq::shuffled(&first, mcq::seed_for(&first.prompt, streak));
        QuizSession {
            lesson_id,
            questions,
            index: 0,
            selected: None,
            revealed: false,
            choices,
            answer,
            finish_lesson,
            last_correct: None,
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
        let correct = selected == quiz.answer;
        quiz.revealed = true;
        quiz.last_correct = Some(correct);
        self.progress.mcq_answered = self.progress.mcq_answered.saturating_add(1);
        if correct {
            self.progress.mcq_correct = self.progress.mcq_correct.saturating_add(1);
            self.progress.mcq_streak = self.progress.mcq_streak.saturating_add(1);
            self.progress.mcq_best_streak = self.progress.mcq_best_streak.max(self.progress.mcq_streak);
            self.progress.xp = self.progress.xp.saturating_add(5);
        } else {
            self.progress.mcq_streak = 0;
        }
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
            quiz.last_correct = None;
            let next = quiz.questions[quiz.index].clone();
            let (choices, answer) = mcq::shuffled(&next, mcq::seed_for(&next.prompt, self.progress.mcq_streak));
            quiz.choices = choices;
            quiz.answer = answer;
            return;
        }
        let finish = quiz.finish_lesson;
        let lesson_id = quiz.lesson_id.clone();
        self.quiz = None;
        if finish {
            if let Some(lesson) = self
                .course
                .as_ref()
                .and_then(|c| c.lessons.iter().find(|l| l.id == lesson_id).cloned())
            {
                self.finish_lesson(&lesson);
                return;
            }
        }
        self.go_to(Screen::Home);
        self.persist();
    }

    fn quiz_view(&mut self, ui: &mut Ui, p: Palette) {
        let Some(snapshot) = self.quiz.as_ref().map(|quiz| {
            (
                quiz.finish_lesson,
                quiz.lesson_id.clone(),
                quiz.index,
                quiz.questions.len(),
                quiz.questions[quiz.index].prompt.clone(),
                quiz.questions[quiz.index].explain.clone(),
                quiz.choices.clone(),
                quiz.answer,
                quiz.revealed,
                quiz.selected,
                quiz.last_correct,
            )
        }) else {
            ui.label("No quiz in progress.");
            if ghost_button(ui, p, "Back to Home").clicked() {
                self.go_back();
                if self.screen == Screen::Quiz {
                    self.go_to(Screen::Home);
                }
            }
            return;
        };
        let (
            finish_lesson,
            lesson_id,
            index,
            total,
            prompt,
            explain,
            choices,
            answer,
            revealed,
            selected,
            last_correct,
        ) = snapshot;
        let level = mcq::difficulty_for(self.progress.streak, self.progress.mcq_streak);
        page_title(
            ui,
            p,
            &if finish_lesson {
                format!("Phase check after lesson {lesson_id}")
            } else {
                "Practice quiz".into()
            },
            "One check at a time. A miss resets the quiz streak.",
        );
        ui.label(
            RichText::new(format!(
                "Question {} of {}   ·   {}   ·   quiz streak {}",
                index + 1,
                total,
                mcq::difficulty_name(level),
                self.progress.mcq_streak
            ))
            .color(p.muted),
        );
        ui.add_space(8.0);

        let mut clicked = None;
        card(ui, p, |ui| {
            ui.label(RichText::new(&prompt).strong().size(17.0));
            ui.add_space(8.0);
            for (i, choice) in choices.iter().enumerate() {
                ui.add_enabled_ui(!revealed, |ui| {
                    if ui.radio(selected == Some(i), choice).clicked() {
                        clicked = Some(i);
                    }
                });
                if revealed && i == answer {
                    ui.label(RichText::new("Correct choice").color(p.ok).small());
                }
            }
        });
        if let Some(i) = clicked {
            if let Some(session) = self.quiz.as_mut() {
                session.selected = Some(i);
            }
        }

        if revealed {
            ui.add_space(8.0);
            card(ui, p, |ui| {
                let ok = last_correct.unwrap_or(false);
                ui.label(
                    RichText::new(if ok { "Correct" } else { "Not this time" })
                        .strong()
                        .color(if ok { p.ok } else { p.danger }),
                );
                ui.label(&explain);
            });
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if !revealed {
                let can_check = self.quiz.as_ref().and_then(|q| q.selected).is_some();
                if ui
                    .add_enabled(can_check, egui::Button::new("Check answer"))
                    .clicked()
                {
                    self.reveal_answer();
                }
            } else {
                let last_question = index + 1 >= total;
                let label = if last_question {
                    if finish_lesson {
                        "Finish lesson"
                    } else {
                        "Done"
                    }
                } else {
                    "Next question"
                };
                if ui.button(label).clicked() {
                    self.advance_quiz();
                }
            }
        });
    }

    fn finish_lesson(&mut self, lesson: &Lesson) {
        let key = Progress::done_key(self.progress.pass, &lesson.id);
        if !self.progress.completed.iter().any(|k| k == &key) {
            self.progress.completed.push(key);
            let mut gained = lesson.xp;
            if self.progress.pass == 3 && self.hint_open {
                gained = gained.saturating_sub(5);
            }
            self.progress.xp = self.progress.xp.saturating_add(gained);
        }
        progress::bump_streak(&mut self.progress);
        self.award_phase_badge(lesson.phase);
        if let Some(course) = &self.course {
            if let Some(idx) = course.lesson_index(&lesson.id) {
                if let Some(next) = course.lessons.get(idx + 1) {
                    self.progress.current_lesson = next.id.clone();
                    self.progress.current_step =
                        self.progress.saved_step(self.progress.pass, &next.id);
                }
            }
        }
        if self.pass_complete(self.progress.pass) && self.progress.pass < 3 {
            self.status = format!(
                "Pass {} complete. Pass {} is unlocked when you are ready to go deeper.",
                self.progress.pass,
                self.progress.pass + 1
            );
        }
        self.hint_open = false;
        self.check = None;
        self.go_to(Screen::Home);
        self.persist();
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
            if !self.progress.badges.iter().any(|b| b == &badge) {
                self.progress.badges.push(badge);
            }
        }
    }

    fn sync_note_draft(&mut self) {
        let key = format!("{}:{}", self.progress.pass, self.progress.current_lesson);
        self.note_draft = self.progress.note(&key).to_string();
        let recall_key = format!(
            "{}:{}:{}",
            self.progress.pass, self.progress.current_lesson, self.progress.current_step
        );
        self.recall_draft = self.progress.recall(&recall_key).to_string();
    }

    fn journal(&mut self, ui: &mut Ui, p: Palette) {
        page_title(ui, p, "Notes", "Your own-words notes from this pass and earlier passes.");
        ui.add_space(8.0);
        if self.progress.notes.is_empty() && self.progress.recalls.is_empty() {
            ui.label("No notes yet. Finish a lesson and write what you saw.");
            return;
        }
        ScrollArea::vertical().show(ui, |ui| {
            for note in &self.progress.notes {
                if note.text.trim().is_empty() {
                    continue;
                }
                card(ui, p, |ui| {
                    ui.label(RichText::new(&note.key).color(p.muted).small());
                    ui.label(&note.text);
                });
                ui.add_space(6.0);
            }
            if !self.progress.recalls.is_empty() {
                ui.add_space(8.0);
                ui.label(RichText::new("After the break").strong());
                for note in &self.progress.recalls {
                    if note.text.trim().is_empty() {
                        continue;
                    }
                    card(ui, p, |ui| {
                        ui.label(RichText::new(&note.key).color(p.muted).small());
                        ui.label(&note.text);
                    });
                    ui.add_space(6.0);
                }
            }
        });
    }

    fn refs(&mut self, ui: &mut Ui, p: Palette) {
        page_title(
            ui,
            p,
            "References",
            "Always-open pages from the roadmap. Read them after the lab, not before.",
        );
        ui.add_space(8.0);
        card(ui, p, |ui| {
            for (label, url) in REFERENCE_LINKS {
                ui.hyperlink_to(*label, *url);
                ui.add_space(4.0);
            }
        });
    }

    fn glossary_view(&mut self, ui: &mut Ui, p: Palette) {
        page_title(
            ui,
            p,
            "Glossary",
            "Short meanings for the words the labs keep using. First lesson is where you meet the word.",
        );
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Find").color(p.muted));
            ui.add(
                egui::TextEdit::singleline(&mut self.glossary_query)
                    .desired_width(280.0)
                    .hint_text("VNet, NSG, identity…"),
            );
        });
        ui.add_space(10.0);
        ScrollArea::vertical().show(ui, |ui| {
            for term in glossary::search(&self.glossary_query) {
                card(ui, p, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(term.name).strong().size(17.0).color(p.accent));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("Lesson {}", term.first_lesson))
                                    .color(p.muted)
                                    .small(),
                            );
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(term.meaning);
                });
                ui.add_space(8.0);
            }
        });
    }

    fn jump_confirm(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(phase) = self.pending_jump else {
            return;
        };
        let title = self
            .course
            .as_ref()
            .and_then(|course| course.phase_meta(phase))
            .map(|meta| meta.title.clone())
            .unwrap_or_else(|| format!("Phase {phase}"));
        let mut open = true;
        let mut start = false;
        let mut cancel = false;
        egui::Window::new("Start at a later phase")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("Start at Phase {phase}: {title}?"));
                ui.label(
                    RichText::new("Every lesson before that phase will be marked done for this pass.")
                        .color(p.muted),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui
                        .button(RichText::new(format!("Start Phase {phase}")).color(p.on_accent))
                        .clicked()
                    {
                        start = true;
                    }
                });
            });
        if start {
            self.start_from_phase(phase);
        } else if cancel || !open {
            self.pending_jump = None;
        }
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

fn lesson_row(
    ui: &mut Ui,
    selected: bool,
    enabled: bool,
    mark: char,
    mark_color: Color32,
    text: &str,
    p: Palette,
) -> bool {
    let width = ui.available_width();
    let height = 26.0;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), p.accent.linear_multiply(0.35));
    } else if enabled && response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), p.hover);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 12.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        mark.to_string(),
        egui::FontId::new(13.0, theme::icons()),
        mark_color,
    );
    let text_color = if enabled { p.text } else { p.muted };
    let shown = elide(ui, text, width - 32.0);
    ui.painter().text(
        egui::pos2(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        shown.as_str(),
        egui::FontId::proportional(13.0),
        text_color,
    );
    if !enabled {
        response
            .clone()
            .on_hover_text("Finish the previous lesson to unlock this one.");
    } else if text != shown {
        response.clone().on_hover_text(text);
    }
    enabled && response.clicked()
}

fn elide(ui: &Ui, text: &str, max_width: f32) -> String {
    let font = egui::FontId::proportional(13.0);
    let width = |value: &str| {
        ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(value.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    if width(text) <= max_width {
        return text.to_owned();
    }
    let mut cut = text.to_owned();
    while cut.chars().count() > 1 {
        cut.pop();
        let trial = format!("{cut}...");
        if width(&trial) <= max_width {
            return trial;
        }
    }
    "...".into()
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

fn should_show_command(pass: u8, hint_open: bool, step: &Step) -> bool {
    if step.command.is_empty() {
        return false;
    }
    match pass {
        1 => true,
        _ => hint_open,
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
        "Command"
    }
}

fn command_block(ui: &mut Ui, p: Palette, command: &str) {
    Frame::new()
        .fill(p.code_bg)
        .stroke(Stroke::new(1.0_f32, p.line))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(command_label(command)).small().color(p.muted));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, p, "Copy").clicked() {
                        ui.ctx().copy_text(command.to_string());
                    }
                });
            });
            ui.add_space(4.0);
            ui.label(RichText::new(command).monospace().color(p.text));
        });
}

fn card(ui: &mut Ui, p: Palette, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(p.raised)
        .stroke(Stroke::new(1.0_f32, p.line))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui);
        });
}

fn page_title(ui: &mut Ui, p: Palette, title: &str, subtitle: &str) {
    ui.label(RichText::new(title).strong().size(26.0));
    ui.label(RichText::new(subtitle).color(p.muted));
    ui.add_space(12.0);
}

fn section_label(ui: &mut Ui, p: Palette, text: &str) {
    ui.label(RichText::new(text).small().color(p.muted));
    ui.add_space(4.0);
}

fn primary_button(ui: &mut Ui, p: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(p.on_accent).strong())
            .fill(p.accent)
            .corner_radius(CornerRadius::same(8)),
    )
}

fn ghost_button(ui: &mut Ui, p: Palette, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).color(p.text))
            .fill(p.raised)
            .stroke(Stroke::new(1.0_f32, p.line))
            .corner_radius(CornerRadius::same(8)),
    )
}

fn nav_item(ui: &mut Ui, p: Palette, selected: bool, label: &str) -> bool {
    let width = ui.available_width();
    let height = 30.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.accent_soft);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(rect.left_top(), egui::vec2(3.0, height)),
            CornerRadius::same(2),
            p.accent,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(8), p.hover);
    }
    ui.painter().text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.5),
        if selected { p.text } else { p.muted },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    response.clicked()
}

fn chip(ui: &mut Ui, p: Palette, text: &str) -> egui::Response {
    let galley = ui.fonts(|fonts| {
        fonts.layout_no_wrap(
            text.to_owned(),
            egui::FontId::proportional(12.5),
            p.text,
        )
    });
    let size = galley.size() + egui::vec2(16.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
            .rect_filled(rect, CornerRadius::same(12), p.accent_soft);
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
        galley,
        p.text,
    );
    response
}

fn stat_chip(ui: &mut Ui, p: Palette, text: &str) {
    chip(ui, p, text);
}

fn progress_bar(ui: &mut Ui, p: Palette, fraction: f32) {
    let width = ui.available_width();
    let height = 7.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(99), p.line);
    let fill_w = (width * fraction.clamp(0.0, 1.0)).max(if fraction > 0.0 { 7.0 } else { 0.0 });
    if fill_w > 0.0 {
        let fill = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, height));
        ui.painter()
            .rect_filled(fill, CornerRadius::same(99), p.accent);
    }
}

#[cfg(test)]
mod tests {
    use super::lesson_is_unlocked;
    use crate::content;
    use crate::model::Progress;
    use std::path::PathBuf;

    fn course() -> crate::model::Course {
        content::load_course_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load content")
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
}
