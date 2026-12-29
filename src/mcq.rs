use crate::model::{Mcq, Review};

pub fn difficulty_name(level: u8) -> &'static str {
    match level {
        1 => "Warm-up",
        2 => "Applied",
        _ => "Depth",
    }
}

pub fn difficulty_for(daily_streak: u32, quiz_streak: u32) -> u8 {
    let mut level = if quiz_streak >= 6 {
        3
    } else if quiz_streak >= 3 {
        2
    } else {
        1
    };
    if daily_streak >= 10 {
        level = 3;
    } else if daily_streak >= 5 {
        level = level.max(2);
    }
    level
}

/// Pick `count` questions from every lesson listed. The wanted difficulty comes first,
/// then the nearest ones if there are not enough.
pub fn pick_review(
    bank: &[Mcq],
    lesson_ids: &[String],
    difficulty: u8,
    count: usize,
    seed: u64,
) -> Vec<Mcq> {
    let mut levels = [1u8, 2, 3];
    levels.sort_by_key(|level| level.abs_diff(difficulty));
    let mut picked = Vec::new();
    for level in levels {
        let mut pool: Vec<&Mcq> = bank
            .iter()
            .filter(|q| q.difficulty == level && lesson_ids.contains(&q.lesson))
            .collect();
        shuffle(&mut pool, seed);
        let need = count - picked.len();
        picked.extend(pool.into_iter().take(need).cloned());
        if picked.len() >= count {
            break;
        }
    }
    picked
}

pub fn shuffled(question: &Mcq, seed: u64) -> (Vec<String>, usize) {
    let mut order: Vec<usize> = (0..question.choices.len()).collect();
    shuffle(&mut order, seed);
    let choices = order.iter().map(|&i| question.choices[i].clone()).collect();
    let answer = order
        .iter()
        .position(|&i| i == question.answer)
        .unwrap_or(0);
    (choices, answer)
}

pub fn seed_for(text: &str, salt: u32) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for b in text.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^ u64::from(salt).wrapping_mul(0x9e3779b97f4a7c15)
}

/// Drop review rows whose prompt is no longer in the bank.
pub fn prune_reviews(reviews: &mut Vec<Review>, bank: &[Mcq]) -> bool {
    let before = reviews.len();
    reviews.retain(|review| bank.iter().any(|q| q.prompt == review.prompt));
    reviews.len() != before
}

pub fn due_count(reviews: &[Review], today: u64) -> usize {
    reviews.iter().filter(|review| review.due <= today).count()
}

/// Record one answer. `today` is a UTC Unix day so tests do not depend on the clock.
/// Wrong: add or reset, due tomorrow. Right when due: 3 days, then 7 days, then drop.
/// Right before the due day leaves the entry alone.
pub fn apply_answer(reviews: &mut Vec<Review>, prompt: &str, correct: bool, today: u64) {
    if !correct {
        if let Some(review) = reviews.iter_mut().find(|review| review.prompt == prompt) {
            review.stage = 0;
            review.due = today.saturating_add(1);
        } else {
            reviews.push(Review {
                prompt: prompt.to_string(),
                stage: 0,
                due: today.saturating_add(1),
            });
        }
        return;
    }
    let Some(index) = reviews.iter().position(|review| review.prompt == prompt) else {
        return;
    };
    if reviews[index].due > today {
        return;
    }
    match reviews[index].stage {
        0 => {
            reviews[index].stage = 1;
            reviews[index].due = today.saturating_add(3);
        }
        1 => {
            reviews[index].stage = 2;
            reviews[index].due = today.saturating_add(7);
        }
        _ => {
            reviews.remove(index);
        }
    }
}

/// Due questions first, then fill from `lesson_ids` with no repeated prompt.
pub fn pick_practice(
    bank: &[Mcq],
    reviews: &[Review],
    lesson_ids: &[String],
    difficulty: u8,
    count: usize,
    seed: u64,
    today: u64,
) -> Vec<Mcq> {
    let mut due: Vec<&Review> = reviews.iter().filter(|review| review.due <= today).collect();
    due.sort_by_key(|review| review.due);
    let mut picked = Vec::new();
    for review in due {
        if picked.len() >= count {
            break;
        }
        if picked.iter().any(|q: &Mcq| q.prompt == review.prompt) {
            continue;
        }
        if let Some(question) = bank.iter().find(|q| q.prompt == review.prompt) {
            picked.push(question.clone());
        }
    }
    if picked.len() < count {
        let taken: Vec<String> = picked.iter().map(|q| q.prompt.clone()).collect();
        let rest: Vec<Mcq> = bank
            .iter()
            .filter(|q| !taken.iter().any(|prompt| prompt == &q.prompt))
            .cloned()
            .collect();
        picked.extend(pick_review(
            &rest,
            lesson_ids,
            difficulty,
            count - picked.len(),
            seed,
        ));
    }
    picked
}

/// Seeded Fisher-Yates shuffle (splitmix64).
fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut state = seed;
    for i in (1..items.len()).rev() {
        state = state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^= z >> 31;
        items.swap(i, (z % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn question(lesson: &str, difficulty: u8) -> Mcq {
        Mcq {
            lesson: lesson.into(),
            difficulty,
            prompt: format!("{lesson}/{difficulty}"),
            choices: vec!["a".into(), "b".into(), "c".into(), "d".into()],
            answer: 2,
            explain: "c".into(),
        }
    }

    fn bank() -> (Vec<Mcq>, Vec<String>) {
        let ids: Vec<String> = (1..=6).map(|n| format!("2.{n}")).collect();
        let bank = ids
            .iter()
            .flat_map(|id| (1..=3).map(move |level| question(id, level)))
            .collect();
        (bank, ids)
    }

    #[test]
    fn difficulty_rises_with_quiz_streak() {
        assert_eq!(difficulty_for(0, 0), 1);
        assert_eq!(difficulty_for(0, 2), 1);
        assert_eq!(difficulty_for(0, 3), 2);
        assert_eq!(difficulty_for(0, 6), 3);
    }

    #[test]
    fn daily_streak_raises_the_floor() {
        assert_eq!(difficulty_for(5, 0), 2);
        assert_eq!(difficulty_for(10, 0), 3);
        assert_eq!(difficulty_for(5, 6), 3);
    }

    #[test]
    fn shuffle_keeps_the_correct_choice() {
        let q = question("0.1", 1);
        let (choices, answer) = shuffled(&q, 42);
        assert_eq!(choices[answer], "c");
        assert_eq!(choices.len(), 4);
    }

    #[test]
    fn review_can_reach_every_lesson_and_difficulty() {
        let (bank, ids) = bank();
        let mut seen = HashSet::new();
        for salt in 0..200 {
            for level in 1..=3 {
                for q in pick_review(&bank, &ids, level, 1, seed_for("phase 2", salt)) {
                    assert_eq!(q.difficulty, level);
                    seen.insert(q.prompt);
                }
            }
        }
        assert_eq!(seen.len(), bank.len());
    }

    #[test]
    fn review_never_repeats_a_question_and_falls_back_when_short() {
        let (bank, ids) = bank();
        let picked = pick_review(&bank, &ids, 1, 9, 7);
        let unique: HashSet<_> = picked.iter().map(|q| &q.prompt).collect();
        assert_eq!(picked.len(), 9);
        assert_eq!(unique.len(), 9);
        assert_eq!(picked.iter().filter(|q| q.difficulty == 1).count(), 6);
        assert_eq!(picked.iter().filter(|q| q.difficulty == 2).count(), 3);
    }

    #[test]
    fn review_stays_inside_the_listed_lessons() {
        let (bank, _) = bank();
        let picked = pick_review(&bank, &["2.3".into()], 2, 10, 1);
        assert_eq!(picked.len(), 3);
        assert!(picked.iter().all(|q| q.lesson == "2.3"));
    }

    fn review(prompt: &str, stage: u8, due: u64) -> Review {
        Review {
            prompt: prompt.into(),
            stage,
            due,
        }
    }

    #[test]
    fn a_miss_schedules_the_question_for_the_next_day() {
        let mut reviews = Vec::new();
        apply_answer(&mut reviews, "What does az login leave on your PC?", false, 10);
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].stage, 0);
        assert_eq!(reviews[0].due, 11);
        assert_eq!(due_count(&reviews, 10), 0);
        assert_eq!(due_count(&reviews, 11), 1);
    }

    #[test]
    fn a_due_correct_answer_moves_to_three_then_seven_then_drops() {
        let prompt = "prompt";
        let mut reviews = vec![review(prompt, 0, 11)];
        apply_answer(&mut reviews, prompt, true, 11);
        assert_eq!(reviews[0].stage, 1);
        assert_eq!(reviews[0].due, 14);
        apply_answer(&mut reviews, prompt, true, 14);
        assert_eq!(reviews[0].stage, 2);
        assert_eq!(reviews[0].due, 21);
        apply_answer(&mut reviews, prompt, true, 21);
        assert!(reviews.is_empty());
    }

    #[test]
    fn a_correct_answer_before_the_due_day_changes_nothing() {
        let mut reviews = vec![review("prompt", 1, 20)];
        apply_answer(&mut reviews, "prompt", true, 18);
        assert_eq!(reviews[0].stage, 1);
        assert_eq!(reviews[0].due, 20);
    }

    #[test]
    fn a_later_miss_resets_the_schedule() {
        let mut reviews = vec![review("prompt", 2, 30)];
        apply_answer(&mut reviews, "prompt", false, 30);
        assert_eq!(reviews[0].stage, 0);
        assert_eq!(reviews[0].due, 31);
    }

    #[test]
    fn a_prompt_that_left_the_bank_is_dropped() {
        let (bank, _) = bank();
        let mut reviews = vec![
            review(&bank[0].prompt, 0, 1),
            review("gone from the bank", 0, 1),
        ];
        assert!(prune_reviews(&mut reviews, &bank));
        assert_eq!(reviews.len(), 1);
        assert_eq!(reviews[0].prompt, bank[0].prompt);
    }

    #[test]
    fn practice_asks_due_questions_first_and_does_not_repeat() {
        let (bank, ids) = bank();
        let reviews = vec![
            review(&bank[0].prompt, 0, 5),
            review(&bank[3].prompt, 0, 4),
            review(&bank[6].prompt, 1, 9),
        ];
        let picked = pick_practice(&bank, &reviews, &ids, 1, 5, 3, 5);
        assert_eq!(picked.len(), 5);
        assert_eq!(picked[0].prompt, bank[3].prompt);
        assert_eq!(picked[1].prompt, bank[0].prompt);
        let unique: HashSet<_> = picked.iter().map(|q| &q.prompt).collect();
        assert_eq!(unique.len(), 5);
    }

    #[test]
    fn due_questions_are_asked_even_when_no_phase_is_finished() {
        let (bank, _) = bank();
        let reviews = vec![review(&bank[1].prompt, 0, 2)];
        let picked = pick_practice(&bank, &reviews, &[], 1, 5, 1, 2);
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].prompt, bank[1].prompt);
    }
}
