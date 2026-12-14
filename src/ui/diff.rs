use gpui::{
    Div, ListHorizontalSizingBehavior, SharedString, div, prelude::*, px, rgb, uniform_list,
};

use super::{row, theme::Code};

const MAX_LINES: usize = 2000;
const MAX_BYTES: usize = 4096;
const FONT_SIZE: f32 = 14.;
const SIGN_WIDTH: f32 = 32.;
const PADDING_RIGHT: f32 = 18.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    File,
    Separator,
    Context,
    Add,
    Remove,
    Note,
}

struct Line {
    kind: Kind,
    old: Option<usize>,
    new: Option<usize>,
    text: String,
}

#[derive(Default)]
struct Patch {
    lines: Vec<Line>,
    files: usize,
    added: usize,
    removed: usize,
    truncated: bool,
}

#[derive(Default)]
struct Range {
    next: usize,
    left: usize,
}

impl Range {
    fn parse(value: &str) -> Option<Self> {
        let (start, count) = value.split_once(',').unwrap_or((value, "1"));
        Some(Self {
            next: start.parse().ok()?,
            left: count.parse().ok()?,
        })
    }
    fn take(&mut self) -> Option<usize> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let n = self.next;
        self.next = self.next.saturating_add(1);
        Some(n)
    }
}

fn ranges(header: &str) -> Option<(Range, Range)> {
    let (a, b) = header.strip_prefix("@@ -")?.split_once(" +")?;
    Some((Range::parse(a)?, Range::parse(b.split_once(" @@")?.0)?))
}

fn path(label: &str) -> &str {
    let name = label.split('\t').next().unwrap_or(label);
    name.strip_prefix("a/")
        .or_else(|| name.strip_prefix("b/"))
        .unwrap_or(name)
}

fn display_text(s: &str) -> String {
    let end = s.floor_char_boundary(MAX_BYTES);
    let mut out = s[..end].replace('\t', "    ");
    if end < s.len() {
        out.push_str("… [ligne tronquée]");
    }
    out
}

impl Patch {
    fn parse(raw: &str) -> Self {
        let mut patch = Self::default();
        let mut input = raw.lines().peekable();
        let (mut old, mut new) = (Range::default(), Range::default());
        let mut first_hunk = true;
        while let Some(s) = input.next() {
            if patch.lines.len() >= MAX_LINES {
                patch.truncated = true;
                break;
            }
            // Une ligne de code peut elle-même commencer par deux tirets ou deux plus.
            if old.left == 0 && new.left == 0 {
                let mut file = None;
                if let Some(a) = s.strip_prefix("--- ")
                    && let Some(b) = input.peek().and_then(|b| b.strip_prefix("+++ "))
                {
                    let (a, b) = (path(a), path(b));
                    file = Some(if a == "/dev/null" {
                        format!("{b} · création")
                    } else if b == "/dev/null" {
                        format!("{a} · suppression")
                    } else if a != b {
                        format!("{a} → {b}")
                    } else {
                        b.to_owned()
                    });
                    input.next();
                } else if let Some(name) = s.strip_prefix("*** Patch · ") {
                    file = Some(name.to_owned());
                }
                if let Some(file) = file {
                    patch.files += 1;
                    first_hunk = true;
                    patch.lines.push(Line::info(Kind::File, &file));
                    continue;
                }
                if s.is_empty()
                    || [
                        "diff --git ",
                        "index ",
                        "new file mode ",
                        "create file mode ",
                        "deleted file mode ",
                        "rename from ",
                        "rename to ",
                    ]
                    .iter()
                    .any(|prefix| s.starts_with(prefix))
                {
                    continue;
                }
            }
            if s.starts_with("@@") {
                (old, new) = ranges(s).unwrap_or_default();
                let context = s.rsplit_once("@@").map_or("", |(_, x)| x.trim());
                if !first_hunk || !context.is_empty() {
                    patch
                        .lines
                        .push(Line::info(Kind::Separator, &format!("⋯  {context}")));
                }
                first_hunk = false;
                continue;
            }
            let (kind, left, right) = match s.as_bytes().first() {
                Some(b'+') => {
                    patch.added += 1;
                    (Kind::Add, None, new.take())
                }
                Some(b'-') => {
                    patch.removed += 1;
                    (Kind::Remove, old.take(), None)
                }
                Some(b' ') => (Kind::Context, old.take(), new.take()),
                _ => {
                    let note = if s.starts_with("\\ No newline") {
                        "Fin de fichier sans saut de ligne"
                    } else {
                        s
                    };
                    patch.lines.push(Line::info(Kind::Note, note));
                    continue;
                }
            };
            patch.lines.push(Line {
                kind,
                old: left,
                new: right,
                text: display_text(&s[1..]),
            });
        }
        patch
    }
}

impl Line {
    fn info(kind: Kind, text: &str) -> Self {
        Self {
            kind,
            old: None,
            new: None,
            text: display_text(text),
        }
    }

    fn render(&self, c: Code, gutter: f32, part: std::ops::Range<usize>) -> Div {
        let continued = part.start != 0;
        let text = self.text[part].to_owned();
        let (sign, fg, bg) = match self.kind {
            Kind::Add => ("+", c.add, c.add_bg),
            Kind::Remove => ("−", c.del, c.del_bg),
            Kind::Context => ("", c.text, c.bg),
            _ => ("", c.muted, c.header),
        };
        let base = row()
            .w_full()
            .h(px(24.))
            .bg(rgb(bg))
            .text_color(rgb(fg))
            .whitespace_nowrap()
            .font_features(gpui::FontFeatures::disable_ligatures())
            .font_family("JetBrains Mono")
            .text_size(px(FONT_SIZE))
            .line_height(px(24.))
            .pr(px(PADDING_RIGHT));
        if matches!(self.kind, Kind::File | Kind::Separator | Kind::Note) {
            return base.pl(px(16.)).text_size(px(13.)).child(text);
        }
        if continued {
            return base
                .pl(px(2. * gutter))
                .child(
                    div()
                        .w(px(SIGN_WIDTH))
                        .flex_shrink_0()
                        .text_center()
                        .child("↳"),
                )
                .child(div().flex_shrink_0().child(text));
        }
        let number = |n: Option<usize>| {
            div()
                .w(px(gutter))
                .flex_shrink_0()
                .text_right()
                .text_size(px(12.))
                .text_color(rgb(if self.kind == Kind::Context {
                    c.muted
                } else {
                    fg
                }))
                .child(n.map(|n| n.to_string()).unwrap_or_default())
        };
        base.child(number(self.old))
            .child(number(self.new))
            .child(
                div()
                    .w(px(SIGN_WIDTH))
                    .flex_shrink_0()
                    .text_center()
                    .child(sign),
            )
            .child(div().flex_shrink_0().child(text))
    }
}

// Les lignes visuelles référencent la ligne source, y compris si elle est vide.
// Les compteurs et les positions dans le patch ne changent pas au redimensionnement.
fn visual_rows(lines: &[Line], columns: usize) -> Vec<(usize, std::ops::Range<usize>)> {
    let mut rows = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        let mut start = 0;
        let mut rest = line.text.as_str();
        while rest.len() > columns
            && let Some((limit, _)) = rest.char_indices().nth(columns)
        {
            let end = rest[..limit]
                .rfind(' ')
                .map(|i| i + 1)
                .filter(|i| *i >= limit / 2)
                .unwrap_or(limit);
            rows.push((index, start..start + end));
            start += end;
            rest = &rest[end..];
        }
        rows.push((index, start..line.text.len()));
    }
    rows
}

pub(super) fn viewer(id: impl Into<SharedString>, raw: &str, c: Code, width: gpui::Pixels) -> Div {
    let mut patch = Patch::parse(raw);
    let title = if patch.files == 1 && patch.lines.first().is_some_and(|l| l.kind == Kind::File) {
        patch.lines.remove(0).text
    } else if patch.files > 1 {
        format!("{} fichiers", patch.files)
    } else {
        "Diff".to_owned()
    };
    let digits = patch
        .lines
        .iter()
        .flat_map(|line| [line.old, line.new])
        .flatten()
        .max()
        .unwrap_or(1)
        .to_string()
        .len();
    let gutter = (digits as f32 * 8. + 12.).max(32.);
    let mut body = div()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .flex()
        .flex_col()
        .bg(rgb(c.bg))
        .child(
            row()
                .flex_shrink_0()
                .h(px(40.))
                .bg(rgb(c.header))
                .px(px(16.))
                .gap(px(14.))
                .text_color(rgb(c.text))
                .font_family("JetBrains Mono")
                .text_size(px(13.))
                .child(div().flex_1().min_w(px(0.)).truncate().child(title))
                .when(patch.truncated, |bar| {
                    bar.child(div().font_family("Inter").child("Aperçu limité"))
                })
                .child(
                    div()
                        .text_color(rgb(c.add))
                        .child(format!("+{}", patch.added)),
                )
                .child(
                    div()
                        .text_color(rgb(c.del))
                        .child(format!("−{}", patch.removed)),
                ),
        );
    if patch.lines.is_empty() {
        return body.child(
            div()
                .p(px(16.))
                .text_color(rgb(c.muted))
                .child("Aucune ligne modifiée."),
        );
    }
    if patch.truncated {
        patch
            .lines
            .push(Line::info(Kind::Note, "Aperçu limité à 2 000 lignes."));
    }
    // JetBrains Mono occupe 0,6 em par caractère.
    let room = f32::from(width) - gutter * 2. - SIGN_WIDTH - PADDING_RIGHT;
    let rows = visual_rows(&patch.lines, ((room / (FONT_SIZE * 0.6)) as usize).max(1));
    let widest = rows
        .iter()
        .enumerate()
        .max_by_key(|(_, (_, part))| part.len())
        .map(|(index, _)| index);
    let list = uniform_list(id.into(), rows.len(), move |range, _, _| {
        rows[range]
            .iter()
            .map(|(index, part)| patch.lines[*index].render(c, gutter, part.clone()))
            .collect()
    })
    .with_width_from_item(widest)
    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
    .flex_1()
    .min_h(px(0.))
    .w_full();
    body = body.child(list);
    body
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapping_keeps_indentation_utf8_empty_lines_and_counts() {
        let p = Patch::parse("@@ -0,0 +1,2 @@\n+  coût = 'été';\n+\n");
        let rows = visual_rows(&p.lines, 6);
        assert_eq!(rows.last(), Some(&(1, 0..0)));
        assert_eq!(
            rows.iter()
                .map(|(i, r)| &p.lines[*i].text[r.clone()])
                .collect::<String>(),
            "  coût = 'été';"
        );
        assert_eq!((p.added, p.lines[1].new), (2, Some(2)));
    }
    #[test]
    fn unified_diff_numbers_are_independent_and_restart_at_hunks() {
        let p = Patch::parse(
            "--- a/a.rs\n+++ b/a.rs\n@@ -5,2 +8,2 @@\n same\n--- minus\n+++ plus\n@@ -40 +45 @@\n next\n",
        );
        assert_eq!((p.files, p.added, p.removed), (1, 1, 1));
        assert_eq!((p.lines[1].old, p.lines[1].new), (Some(5), Some(8)));
        assert_eq!((p.lines[2].old, p.lines[2].new), (Some(6), None));
        assert_eq!(p.lines[3].text, "++ plus");
        assert_eq!((p.lines[5].old, p.lines[5].new), (Some(40), Some(45)));
    }
    #[test]
    fn counts_creations_and_deletions_across_files() {
        let p = Patch::parse(
            "diff --git a/a b/a\n--- /dev/null\n+++ b/a\n@@ -0,0 +1 @@\n+\tnew\n\n--- a/b\n+++ /dev/null\n@@ -1 +0,0 @@\n-old\n\\ No newline at end of file\n",
        );
        assert_eq!((p.files, p.added, p.removed), (2, 1, 1));
        assert_eq!(p.lines[1].text, "    new");
        assert_eq!(p.lines[1].new, Some(1));
        assert_eq!(p.lines[3].old, Some(1));
        assert_eq!(p.lines[4].kind, Kind::Note);
    }
    #[test]
    fn codex_patches_without_offsets_never_invent_numbers() {
        let p = Patch::parse("*** Patch · a\n@@\n-old\n+new\n");
        assert_eq!(p.lines[1].old, None);
        assert_eq!(p.lines[2].new, None);
        assert!(!p.truncated);
        assert!(Patch::parse(&"+x\n".repeat(2001)).truncated);
        assert!(display_text(&"€".repeat(1500)).ends_with("[ligne tronquée]"));
    }
}
