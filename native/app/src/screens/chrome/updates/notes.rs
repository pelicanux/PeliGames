//! The notes of a release: the part of Markdown that they use, drawn as text.
use crate::widgets::palette;
use gpui::{prelude::*, *};
use std::ops::Range;

#[derive(Debug, PartialEq)]
enum Kind {
    Heading,
    Item,
    Paragraph,
}

#[derive(Debug, PartialEq)]
struct Block {
    kind: Kind,
    text: String,
    bold: Vec<Range<usize>>,
}

/// The title of the document is left out: the dialog already says the version.
fn parse(notes: &str) -> Vec<Block> {
    let mut blocks: Vec<(Kind, String)> = Vec::new();
    let mut joins = false;
    for line in notes.lines().map(str::trim) {
        let item = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        if line.is_empty() || line.starts_with("# ") {
            joins = false;
        } else if line.starts_with("##") {
            blocks.push((Kind::Heading, line.trim_start_matches('#').trim().into()));
            joins = false;
        } else if let Some(item) = item {
            blocks.push((Kind::Item, item.trim().into()));
            joins = true;
        } else if let Some((_, text)) = blocks.last_mut().filter(|_| joins) {
            text.push(' ');
            text.push_str(line);
        } else {
            blocks.push((Kind::Paragraph, line.into()));
            joins = true;
        }
    }
    blocks
        .into_iter()
        .map(|(kind, source)| {
            let (text, bold) = inline(&source);
            Block { kind, text, bold }
        })
        .collect()
}

/// The text without its marks, and the parts of it in bold. A link keeps only its words.
fn inline(source: &str) -> (String, Vec<Range<usize>>) {
    let mut text = String::new();
    let mut bold = Vec::new();
    let mut opened = None;
    let mut rest = source;
    while let Some(next) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**") {
            match opened.take() {
                Some(start) => bold.push(start..text.len()),
                None => opened = Some(text.len()),
            }
            rest = after;
        } else if next == '`' {
            rest = &rest[1..];
        } else if let Some((words, after)) = link(rest) {
            text.push_str(words);
            rest = after;
        } else {
            text.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    (text, bold)
}

fn link(source: &str) -> Option<(&str, &str)> {
    let (words, after) = source.strip_prefix('[')?.split_once("](")?;
    let (_, after) = after.split_once(')')?;
    (!words.contains('[')).then_some((words, after))
}

pub(super) fn view(notes: &str, scale: f32, cx: &App) -> Div {
    let p = palette(cx);
    let strong = HighlightStyle {
        color: Some(rgb(p.text).into()),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let blocks = parse(notes).into_iter().enumerate().map(|(index, block)| {
        let bold = block.bold.into_iter().map(|range| (range, strong));
        let text = StyledText::new(block.text).with_highlights(bold);
        match block.kind {
            Kind::Heading => div()
                .when(index > 0, |d| d.mt(px(10.)))
                .text_size(px(14.5 * scale))
                .text_color(rgb(p.text))
                .font_weight(FontWeight::BOLD)
                .child(text),
            Kind::Item => div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .mt(px(7.5 * scale))
                        .size(px(5.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgb(p.accent)),
                )
                .child(div().flex_1().min_w_0().child(text)),
            Kind::Paragraph => div().child(text),
        }
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .text_size(px(13. * scale))
        .line_height(relative(1.5))
        .text_color(rgb(p.muted))
        .children(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_marks_become_blocks_and_bold_parts() {
        let notes = "# PeliGames 9\n\nIntro\nin two lines.\n\n## Novidades\n\n- **Açaí:** com `AppImage`\n  e [link](https://x.y).\n* Outro\n\n**Fim";
        let blocks = parse(notes);
        let block = |kind, text: &str, bold: &[Range<usize>]| Block { kind, text: text.into(), bold: bold.to_vec() };
        assert_eq!(
            blocks,
            [
                block(Kind::Paragraph, "Intro in two lines.", &[]),
                block(Kind::Heading, "Novidades", &[]),
                block(Kind::Item, "Açaí: com AppImage e link.", &[0.."Açaí:".len()]),
                block(Kind::Item, "Outro", &[]),
                block(Kind::Paragraph, "Fim", &[]),
            ]
        );
        assert_eq!(inline("[a] (b) 2 * 3").0, "[a] (b) 2 * 3");
        assert!(parse("").is_empty());
    }
}
