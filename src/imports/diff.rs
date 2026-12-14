pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

pub(super) fn sanitize_label(label: &str) -> String {
    label
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}

pub(super) fn hunks_end(lines: &[&str], start: usize) -> Option<usize> {
    let mut index = start;
    while lines.get(index).is_some_and(|l| l.starts_with("@@ ")) {
        let (mut old, mut new) = hunk_counts(lines[index])?;
        index += 1;
        while old > 0 || new > 0 {
            let line = *lines.get(index)?;
            match line.as_bytes().first().copied()? {
                b' ' => {
                    old = old.checked_sub(1)?;
                    new = new.checked_sub(1)?;
                }
                b'-' => old = old.checked_sub(1)?,
                b'+' => new = new.checked_sub(1)?,
                b'\\' if line == "\\ No newline at end of file" => {}
                _ => return None,
            }
            index += 1;
        }
        if lines.get(index) == Some(&"\\ No newline at end of file") {
            index += 1;
        }
    }
    (index > start).then_some(index)
}

fn hunk_counts(header: &str) -> Option<(usize, usize)> {
    let (old, rest) = header.strip_prefix("@@ -")?.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((range_count(old)?, range_count(new)?))
}

fn range_count(range: &str) -> Option<usize> {
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    start.parse::<usize>().ok()?;
    count.parse().ok()
}
