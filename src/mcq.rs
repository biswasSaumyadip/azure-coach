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

pub fn pick_for_lesson(bank: &[Mcq], lesson_id: &str, difficulty: u8, count: usize) -> Vec<Mcq> {
    let mut picked = take_matching(bank, |q| q.lesson == lesson_id && q.difficulty == difficulty, count);
    if picked.len() < count {
        for fallback in [difficulty.saturating_sub(1), difficulty.saturating_add(1), 1, 2, 3] {
            if fallback == 0 || fallback == difficulty {
                continue;
            }
            let need = count - picked.len();
            let extra = take_matching(
                bank,
                |q| {
                    q.lesson == lesson_id
                        && q.difficulty == fallback
                        && !picked.iter().any(|p| p.prompt == q.prompt)
                },
                need,
            );
            picked.extend(extra);
            if picked.len() >= count {
                break;
            }
        }
    }
    picked
}

pub fn pick_review(bank: &[Mcq], lesson_ids: &[String], difficulty: u8, count: usize) -> Vec<Mcq> {
    let mut picked = Vec::new();
    for id in lesson_ids {
        if picked.len() >= count {
            break;
        }
        picked.extend(pick_for_lesson(bank, id, difficulty, 1));
    }
    if picked.len() < count {
        for q in bank {
            if picked.len() >= count {
                break;
            }
            if lesson_ids.iter().any(|id| id == &q.lesson)
                && q.difficulty == difficulty
                && !picked.iter().any(|p| p.prompt == q.prompt)
            {
                picked.push(q.clone());
            }
        }
    }
    picked
}

pub fn shuffled(question: &Mcq, seed: u64) -> (Vec<String>, usize) {
    let mut order: Vec<usize> = (0..question.choices.len()).collect();
    let mut state = seed | 1;
    for i in (1..order.len()).rev() {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let j = (state as usize) % (i + 1);
        order.swap(i, j);
    }
    let choices = order.iter().map(|&i| question.choices[i].clone()).collect();
    let answer = order
        .iter()
        .position(|&i| i == question.answer)
        .unwrap_or(0);
    (choices, answer)
}

pub fn seed_for(prompt: &str, streak: u32) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for b in prompt.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^ u64::from(streak).wrapping_mul(0x9e3779b97f4a7c15)
}

fn take_matching(bank: &[Mcq], pred: impl Fn(&Mcq) -> bool, count: usize) -> Vec<Mcq> {
    bank.iter().filter(|q| pred(q)).take(count).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let q = Mcq {
            lesson: "0.1".into(),
            difficulty: 1,
            prompt: "sample".into(),
            choices: vec!["a".into(), "b".into(), "c".into(), "d".into()],
            answer: 2,
            explain: "c".into(),
        };
        let (choices, answer) = shuffled(&q, 42);
        assert_eq!(choices[answer], "c");
        assert_eq!(choices.len(), 4);
    }
}
