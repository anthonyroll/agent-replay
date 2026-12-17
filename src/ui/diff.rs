use gpui_kit::{
    App, Div, Hsla, ListHorizontalSizingBehavior, Pixels, SharedString, UniformListScrollHandle,
    Window, component::scroll::ScrollableElement, div, prelude::*, rems, uniform_list,
};
use std::{cell::RefCell, sync::Arc};

use super::{
    row,
    theme::{Code, color},
};

type VisualRow = (usize, std::ops::Range<usize>);
type VisualRows = Arc<Vec<VisualRow>>;

const MAX_LINES: usize = 2000;
const MAX_BYTES: usize = 4096;
const FONT_SIZE: f32 = 14.;
const SIGN_WIDTH: f32 = 32.;
const PADDING_RIGHT: f32 = 18.;
const MAX_WRAP_ROWS: usize = 256;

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
pub(super) struct Patch {
    pub(super) evidence: crate::model::local::audit::Evidence,
    lines: Arc<Vec<Line>>,
    files: usize,
    added: usize,
    removed: usize,
    truncated: bool,
    gutter: f32,
    wraps: RefCell<Option<(usize, VisualRows, Option<usize>)>>,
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
    pub(super) fn parse(raw: &str) -> Self {
        let mut patch = Self::default();
        let mut lines = Vec::new();
        let mut input = raw.lines().peekable();
        let (mut old, mut new) = (Range::default(), Range::default());
        let mut first_hunk = true;
        while let Some(s) = input.next() {
            if lines.len() >= MAX_LINES {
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
                    patch.evidence.file(a, b);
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
                    patch.evidence.file(name, name);
                    file = Some(name.to_owned());
                }
                if let Some(file) = file {
                    patch.files += 1;
                    first_hunk = true;
                    lines.push(Line::info(Kind::File, &file));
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
                patch.evidence.hunk();
                (old, new) = ranges(s).unwrap_or_default();
                let context = s.rsplit_once("@@").map_or("", |(_, x)| x.trim());
                if !first_hunk || !context.is_empty() {
                    lines.push(Line::info(Kind::Separator, &format!("⋯  {context}")));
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
                    lines.push(Line::info(Kind::Note, note));
                    continue;
                }
            };
            patch.evidence.line(s.as_bytes()[0], &s[1..], right);
            lines.push(Line {
                kind,
                old: left,
                new: right,
                text: display_text(&s[1..]),
            });
        }
        if patch.truncated {
            lines.push(Line::info(Kind::Note, "Aperçu limité à 2 000 lignes."));
        }
        let digits = lines
            .iter()
            .flat_map(|line| [line.old, line.new])
            .flatten()
            .max()
            .unwrap_or(1)
            .to_string()
            .len();
        patch.gutter = (digits as f32 * 8. + 12.).max(32.);
        patch.lines = Arc::new(lines);
        patch
    }

    pub(super) fn is_empty(&self) -> bool {
        self.lines.is_empty()
            || matches!(
                self.lines.as_slice(),
                [Line {
                    kind: Kind::File,
                    ..
                }]
            )
    }

    fn rows(&self, columns: usize) -> (VisualRows, Option<usize>) {
        let mut wraps = self.wraps.borrow_mut();
        if let Some((cached_columns, rows, widest)) = &*wraps
            && *cached_columns == columns
        {
            return (Arc::clone(rows), *widest);
        }
        let skip = usize::from(
            self.files == 1 && self.lines.first().is_some_and(|l| l.kind == Kind::File),
        );
        let rows = Arc::new(visual_rows(&self.lines, columns, skip));
        let widest = rows
            .iter()
            .enumerate()
            .max_by_key(|(_, (_, part))| part.len())
            .map(|(ix, _)| ix);
        *wraps = Some((columns, Arc::clone(&rows), widest));
        (rows, widest)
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
            .h(rems(1.5))
            .bg(color(bg))
            .text_color(color(fg))
            .whitespace_nowrap()
            .font_features(gpui_kit::FontFeatures::disable_ligatures())
            .font_family("JetBrains Mono")
            .text_size(rems(FONT_SIZE / 16.))
            .line_height(rems(1.5))
            .pr(rems(PADDING_RIGHT / 16.));
        if matches!(self.kind, Kind::File | Kind::Separator | Kind::Note) {
            return base.pl(rems(1.)).text_size(rems(13. / 16.)).child(text);
        }
        if continued {
            return base
                .pl(rems(2. * gutter / 16.))
                .child(
                    div()
                        .w(rems(SIGN_WIDTH / 16.))
                        .flex_shrink_0()
                        .text_center()
                        .child("↳"),
                )
                .child(div().flex_shrink_0().child(text));
        }
        let number = |n: Option<usize>| {
            div()
                .w(rems(gutter / 16.))
                .flex_shrink_0()
                .text_right()
                .text_size(rems(12. / 16.))
                .text_color(color(if self.kind == Kind::Context {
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
                    .w(rems(SIGN_WIDTH / 16.))
                    .flex_shrink_0()
                    .text_center()
                    .child(sign),
            )
            .child(div().flex_shrink_0().child(text))
    }
}

// Les lignes visuelles référencent la ligne source, y compris si elle est vide.
// Les compteurs et les positions dans le patch ne changent pas au redimensionnement.
fn visual_rows(lines: &[Line], columns: usize, skip: usize) -> Vec<VisualRow> {
    let columns = columns.max(1);
    let mut rows = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate().skip(skip) {
        let mut start = 0;
        let mut rest = line.text.as_str();
        let mut count = 1;
        while rest.len() > columns
            && count < MAX_WRAP_ROWS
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
            count += 1;
        }
        // À la limite, conserver le reste sur une ligne plutôt que perdre du texte.
        rows.push((index, start..line.text.len()));
    }
    rows
}

pub(super) fn viewer(
    id: impl Into<SharedString>,
    patch: &Patch,
    c: Code,
    width: Pixels,
    rem: Pixels,
) -> Div {
    let title = if patch.files == 1 && patch.lines.first().is_some_and(|l| l.kind == Kind::File) {
        patch.lines[0].text.clone()
    } else if patch.files > 1 {
        format!("{} fichiers", patch.files)
    } else {
        "Diff".to_owned()
    };
    let gutter = patch.gutter;
    let body = div()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .flex()
        .flex_col()
        .bg(color(c.bg))
        .child(
            row()
                .flex_shrink_0()
                .h(rems(2.5))
                .bg(color(c.header))
                .px(rems(1.))
                .gap(rems(14. / 16.))
                .text_color(color(c.text))
                .font_family("JetBrains Mono")
                .text_size(rems(13. / 16.))
                .child(div().flex_1().min_w_0().truncate().child(title))
                .when(patch.truncated, |bar| {
                    bar.child(div().font_family("Inter").child("Aperçu limité"))
                })
                .child(
                    div()
                        .text_color(color(c.add))
                        .child(format!("+{}", patch.added)),
                )
                .child(
                    div()
                        .text_color(color(c.del))
                        .child(format!("−{}", patch.removed)),
                ),
        );
    if patch.is_empty() {
        return body.child(
            div()
                .p(rems(1.))
                .text_color(color(c.muted))
                .child("Aucune ligne modifiée."),
        );
    }
    // JetBrains Mono occupe environ 0,6 em par caractère.
    let scale = (f32::from(rem) / 16.).max(f32::EPSILON);
    let room = f32::from(width) / scale - gutter * 2. - SIGN_WIDTH - PADDING_RIGHT;
    let (rows, widest) = patch.rows(((room / (FONT_SIZE * 0.6)) as usize).max(1));
    body.child(DiffLines {
        id: id.into(),
        lines: Arc::clone(&patch.lines),
        rows,
        widest,
        gutter,
        code: c,
        focus: color(c.text),
    })
}

#[derive(gpui_kit::IntoElement)]
struct DiffLines {
    id: SharedString,
    lines: Arc<Vec<Line>>,
    rows: VisualRows,
    widest: Option<usize>,
    gutter: f32,
    code: Code,
    focus: Hsla,
}

impl RenderOnce for DiffLines {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (scroll, handle) = window
            .use_keyed_state(format!("diff-scroll-{}", self.id), cx, |_, cx| {
                (
                    UniformListScrollHandle::new(),
                    cx.focus_handle().tab_stop(true),
                )
            })
            .read(cx)
            .clone();
        let base = scroll.0.borrow().base_handle.clone();
        let list = uniform_list("lines", self.rows.len(), move |range, _, _| {
            self.rows[range]
                .iter()
                .map(|(ix, part)| self.lines[*ix].render(self.code, self.gutter, part.clone()))
                .collect()
        })
        .with_width_from_item(self.widest)
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .track_scroll(&scroll)
        .size_full();
        super::reader::region(
            format!("diff-lines-{}", self.id).into(),
            "Lignes du diff",
            &base,
            &handle,
            self.focus,
        )
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(list)
        .vertical_scrollbar(&scroll)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapping_keeps_indentation_utf8_empty_lines_and_counts() {
        let p = Patch::parse("@@ -0,0 +1,2 @@\n+  coût = 'été';\n+\n");
        let rows = visual_rows(&p.lines, 6, 0);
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

    #[test]
    fn wrapping_is_reused_until_the_column_count_changes() {
        assert!(Patch::parse("--- a/a\n+++ b/a\n").is_empty());
        let patch = Patch::parse("*** Patch · a\n@@\n+hello world\n");
        let first = patch.rows(6).0;
        assert!(Arc::ptr_eq(&first, &patch.rows(6).0));
        let resized = patch.rows(20).0;
        assert!(!Arc::ptr_eq(&first, &resized));
        assert_eq!(resized.as_slice(), &[(1, 0..11)]);
    }

    #[test]
    fn extreme_wrapping_keeps_the_entire_line() {
        let patch = Patch::parse(&format!("+{}", "é".repeat(1000)));
        let rows = patch.rows(1).0;
        assert_eq!(rows.len(), MAX_WRAP_ROWS);
        let reconstructed = rows
            .iter()
            .map(|(index, part)| &patch.lines[*index].text[part.clone()])
            .collect::<String>();
        assert_eq!(reconstructed, "é".repeat(1000));
    }
}
