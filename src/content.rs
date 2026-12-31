use std::fs;
use std::path::{Path, PathBuf};

use crate::glossary::{self, Term};
use crate::model::{Course, CourseFile, Lesson, McqFile};

pub fn content_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let next_to_exe = dir.join("content");
            if next_to_exe.is_dir() {
                return next_to_exe;
            }
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content");
    if manifest.is_dir() {
        return manifest;
    }
    PathBuf::from("content")
}

pub fn load_course() -> Result<Course, String> {
    load_course_from(&content_dir())
}

pub fn load_glossary() -> Result<Vec<Term>, String> {
    glossary::load_from(&content_dir())
}

/// Directories that should receive admin edits. The running app reads the first one.
pub fn writable_content_dirs() -> Vec<PathBuf> {
    let loaded = content_dir();
    let mut dirs = vec![loaded.clone()];
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content");
    if manifest.is_dir() && manifest != loaded {
        dirs.push(manifest);
    }
    dirs
}

pub fn lesson_path(dir: &Path, lesson: &Lesson) -> PathBuf {
    let num = lesson
        .id
        .split('.')
        .nth(1)
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    dir.join(format!("phase-{:02}", lesson.phase))
        .join(format!("lesson-{num:02}.toml"))
}

pub fn save_lesson(lesson: &Lesson) -> Result<(), String> {
    let body = toml::to_string_pretty(lesson).map_err(|e| format!("lesson {}: {e}", lesson.id))?;
    for dir in writable_content_dirs() {
        let path = lesson_path(&dir, lesson);
        fs::write(&path, &body).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

pub fn save_glossary(terms: &[Term]) -> Result<(), String> {
    for dir in writable_content_dirs() {
        glossary::save_to(&dir, terms)?;
    }
    Ok(())
}

pub fn load_course_from(dir: &Path) -> Result<Course, String> {
    let course_path = dir.join("course.toml");
    let raw = fs::read_to_string(&course_path)
        .map_err(|e| format!("Cannot read {}: {e}", course_path.display()))?;
    let meta: CourseFile = toml::from_str(&raw).map_err(|e| format!("course.toml: {e}"))?;

    let mut lessons = Vec::new();
    for phase in &meta.phases {
        let phase_dir = dir.join(format!("phase-{:02}", phase.id));
        if !phase_dir.is_dir() {
            return Err(format!("Missing {}", phase_dir.display()));
        }
        let mut files: Vec<_> = fs::read_dir(&phase_dir)
            .map_err(|e| format!("{}: {e}", phase_dir.display()))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("toml"))
            .collect();
        files.sort();
        for path in files {
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
            let lesson: Lesson =
                toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            lessons.push(lesson);
        }
    }
    lessons.sort_by(|a, b| lesson_ord(&a.id).cmp(&lesson_ord(&b.id)));
    if lessons.is_empty() {
        return Err("No lessons found in content/".into());
    }
    let mcq_path = dir.join("mcq.toml");
    let mcqs = if mcq_path.is_file() {
        let text = fs::read_to_string(&mcq_path)
            .map_err(|e| format!("Cannot read {}: {e}", mcq_path.display()))?;
        let file: McqFile =
            toml::from_str(&text).map_err(|e| format!("{}: {e}", mcq_path.display()))?;
        file.questions
    } else {
        Vec::new()
    };
    Ok(Course {
        title: meta.title,
        phases: meta.phases,
        lessons,
        mcqs,
    })
}

fn lesson_ord(id: &str) -> (u8, u8) {
    let mut parts = id.split('.');
    let phase = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let num = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (phase, num)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_lessons() {
        let course = load_course_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load content");
        assert_eq!(course.lessons.len(), 68);
        let glossary = glossary::load_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load glossary");
        assert!(glossary.iter().any(|t| t.name == "NSG" && t.full_form == "network security group"));
        assert!(course.lessons.iter().any(|lesson| {
            lesson.steps.iter().any(|step| step.intentional_fail)
        }));
        assert!(course.lessons.iter().all(|l| !l.steps.is_empty()));
        assert!(!course.mcqs.is_empty());
        for lesson in &course.lessons {
            for step in &lesson.steps {
                if step.kind == crate::model::StepKind::Mission {
                    assert!(
                        !step.pass3_body.is_empty(),
                        "lesson {} mission missing pass3_body",
                        lesson.id
                    );
                }
                if !step.command.trim().is_empty() {
                    assert!(
                        !step.body.trim().is_empty(),
                        "lesson {} step '{}' has a command and no body",
                        lesson.id,
                        step.title
                    );
                    assert!(
                        !step.help.is_empty(),
                        "lesson {} step '{}' has a command and no line help",
                        lesson.id,
                        step.title
                    );
                    for item in &step.help {
                        assert!(
                            !item.cmd.trim().is_empty()
                                && !item.what.trim().is_empty()
                                && !item.why.trim().is_empty(),
                            "lesson {} step '{}' has an incomplete help line",
                            lesson.id,
                            step.title
                        );
                    }
                    if matches!(
                        step.kind,
                        crate::model::StepKind::Lab
                            | crate::model::StepKind::Break
                            | crate::model::StepKind::Look
                            | crate::model::StepKind::Teardown
                    ) {
                        assert!(
                            !step.pass2_body.trim().is_empty(),
                            "lesson {} step '{}' missing pass2_body",
                            lesson.id,
                            step.title
                        );
                    }
                }
            }
        }
        for phase in &course.phases {
            let ids: Vec<_> = course
                .lessons
                .iter()
                .filter(|l| l.phase == phase.id)
                .map(|l| l.id.as_str())
                .collect();
            for difficulty in 1..=3 {
                assert!(
                    course
                        .mcqs
                        .iter()
                        .any(|q| ids.contains(&q.lesson.as_str()) && q.difficulty == difficulty),
                    "phase {} missing difficulty {difficulty} MCQ",
                    phase.id
                );
            }
        }
        for q in &course.mcqs {
            assert_eq!(q.choices.len(), 4, "{}", q.prompt);
            assert!(q.answer < q.choices.len(), "{}", q.prompt);
            assert!((1..=3).contains(&q.difficulty), "{}", q.prompt);
        }
    }

    #[test]
    fn mcq_prompts_are_unique() {
        let course = load_course_from(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content"))
            .expect("load content");
        let mut seen = std::collections::HashSet::new();
        for question in &course.mcqs {
            assert!(
                seen.insert(question.prompt.as_str()),
                "duplicate MCQ prompt: {}",
                question.prompt
            );
        }
        assert_eq!(seen.len(), course.mcqs.len());
    }
}
