use std::collections::BTreeMap;

#[derive(Debug, Default)]
pub(super) struct Turn {
    pub number: u64,
    pub elapsed_ms: Option<u64>,
    pub tokens: Option<u64>,
    pub tools: Vec<Option<String>>,
    pub edits: Vec<Option<bool>>,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Period {
    pub first: u64,
    pub last: u64,
    pub count: usize,
    pub elapsed_ms: Option<u64>,
    pub tokens: Option<u64>,
    pub repeats: Option<u64>,
    pub attempts: Option<u64>,
}

pub(super) fn compare(before: &[Turn], after: &[Turn]) -> Option<[Period; 2]> {
    let before = contiguous_before(before);
    let after = contiguous_after(after);
    let count = before.len().min(after.len()).min(3);
    if count == 0 {
        return None;
    }
    let a = period(&before[before.len() - count..]);
    let b = period(&after[..count]);
    let comparable = a.elapsed_ms.zip(b.elapsed_ms).is_some()
        || a.tokens.zip(b.tokens).is_some()
        || a.repeats.zip(b.repeats).is_some()
        || a.attempts.zip(b.attempts).is_some();
    comparable.then_some([a, b])
}

fn contiguous_before(turns: &[Turn]) -> &[Turn] {
    let mut start = turns.len().saturating_sub(1);
    while start > 0 && turns[start - 1].number.checked_add(1) == Some(turns[start].number) {
        start -= 1;
    }
    &turns[start..]
}

fn contiguous_after(turns: &[Turn]) -> &[Turn] {
    let mut end = usize::from(!turns.is_empty());
    while end < turns.len() && turns[end - 1].number.checked_add(1) == Some(turns[end].number) {
        end += 1;
    }
    &turns[..end]
}

fn period(turns: &[Turn]) -> Period {
    let elapsed_ms = sum(turns.iter().map(|turn| turn.elapsed_ms));
    let tokens = sum(turns.iter().map(|turn| turn.tokens));
    let repeats = repeated_tools(turns);
    let attempts = attempts_to_success(turns);
    Period {
        first: turns.first().expect("period is nonempty").number,
        last: turns.last().expect("period is nonempty").number,
        count: turns.len(),
        elapsed_ms,
        tokens,
        repeats,
        attempts,
    }
}

fn sum(mut values: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    values.try_fold(0u64, |total, value| total.checked_add(value?))
}

fn repeated_tools(turns: &[Turn]) -> Option<u64> {
    let mut counts = BTreeMap::<&str, u64>::new();
    let mut known = false;
    for tool in turns.iter().flat_map(|turn| &turn.tools) {
        let name = tool.as_deref()?;
        if name.is_empty() {
            return None;
        }
        known = true;
        let count = counts.entry(name).or_default();
        *count = count.checked_add(1)?;
    }
    if !known {
        return None;
    }
    counts
        .values()
        .try_fold(0u64, |total, count| total.checked_add(count - 1))
}

fn attempts_to_success(turns: &[Turn]) -> Option<u64> {
    let mut attempts = 0u64;
    for result in turns.iter().flat_map(|turn| &turn.edits) {
        attempts = attempts.checked_add(1)?;
        if (*result)? {
            return Some(attempts);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(number: u64) -> Turn {
        Turn {
            number,
            elapsed_ms: Some(10),
            tokens: Some(20),
            tools: Vec::new(),
            edits: Vec::new(),
        }
    }

    #[test]
    fn compares_three_nearest_contiguous_turns() {
        let before = (1..=5).map(turn).collect::<Vec<_>>();
        let after = (6..=9).map(turn).collect::<Vec<_>>();
        let periods = compare(&before, &after).unwrap();
        assert_eq!(
            (periods[0].first, periods[0].last, periods[0].count),
            (3, 5, 3)
        );
        assert_eq!(
            (periods[1].first, periods[1].last, periods[1].count),
            (6, 8, 3)
        );
        assert_eq!(
            (periods[0].elapsed_ms, periods[0].tokens),
            (Some(30), Some(60))
        );
    }

    #[test]
    fn truncates_each_side_at_a_gap_and_requires_both_sides() {
        let before = vec![turn(1), turn(3), turn(4)];
        let after = vec![turn(7), turn(9)];
        let periods = compare(&before, &after).unwrap();
        assert_eq!((periods[0].first, periods[0].count), (4, 1));
        assert_eq!((periods[1].first, periods[1].count), (7, 1));
        assert!(compare(&[], &after).is_none());
    }

    #[test]
    fn keeps_missing_totals_and_counts_repeated_tools_and_edit_attempts() {
        let mut a = turn(1);
        a.elapsed_ms = None;
        a.tools = vec![
            Some("read".into()),
            Some("read".into()),
            Some("edit".into()),
        ];
        a.edits = vec![Some(false)];
        let mut b = turn(2);
        b.tools = vec![Some("read".into())];
        b.edits = vec![Some(true), Some(false)];
        let periods = compare(&[a], &[b]).unwrap();
        assert_eq!(periods[0].elapsed_ms, None);
        assert_eq!(periods[0].repeats, Some(1));
        assert_eq!(periods[0].attempts, None);
        assert_eq!(periods[1].repeats, Some(0));
        assert_eq!(periods[1].attempts, Some(1));
    }

    #[test]
    fn unknown_tool_or_edit_result_stays_unknown() {
        let mut before = turn(1);
        before.tools = vec![None];
        before.edits = vec![None, Some(true)];
        let periods = compare(&[before], &[turn(2)]).unwrap();
        assert_eq!(periods[0].repeats, None);
        assert_eq!(periods[0].attempts, None);
        assert_eq!(periods[1].repeats, None);
        assert_eq!(periods[1].attempts, None);
    }

    #[test]
    fn compares_only_shared_observations_and_preserves_a_measured_zero() {
        let mut before = turn(1);
        before.tokens = None;
        let mut after = turn(2);
        after.elapsed_ms = None;
        assert!(compare(&[before], &[after]).is_none());

        let mut a = Turn::default();
        let mut b = Turn::default();
        a.tools.push(Some("read".into()));
        b.tools.push(Some("read".into()));
        let [left, right] = compare(&[a], &[b]).unwrap();
        assert_eq!((left.repeats, right.repeats), (Some(0), Some(0)));
        assert_eq!((left.elapsed_ms, right.tokens), (None, None));
    }

    #[test]
    fn an_overflow_only_invalidates_the_affected_measure() {
        let mut first = turn(1);
        first.tokens = Some(u64::MAX);
        let [left, right] = compare(&[first, turn(2)], &[turn(3), turn(4)]).unwrap();
        assert_eq!((left.tokens, right.tokens), (None, Some(40)));
        assert_eq!((left.elapsed_ms, right.elapsed_ms), (Some(20), Some(20)));
    }

    #[test]
    fn counts_repeats_and_attempts_across_turns_until_the_first_confirmed_edit() {
        let mut first = turn(1);
        first.tools = vec![Some("read".into()), Some("write".into())];
        first.edits = vec![Some(false), Some(false)];
        let mut next = turn(2);
        next.tools = vec![Some("read".into()), Some("read".into())];
        next.edits = vec![Some(true), None];
        let [left, _] = compare(&[first, next], &[turn(3), turn(4)]).unwrap();
        assert_eq!((left.repeats, left.attempts), (Some(2), Some(3)));
    }
}
