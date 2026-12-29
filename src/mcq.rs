use crate::model::Mcq;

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
}
