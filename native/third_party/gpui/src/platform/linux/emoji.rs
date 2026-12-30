//! Which parts of a text are drawn with the emoji font of the application.
use std::ops::Range;

/// A color font that an application can load to have the same emojis everywhere. The one of the
/// system can be in a format that is not drawn, such as COLRv1.
pub(crate) const FAMILY: &str = "Twemoji Mozilla";
pub(crate) const POSTSCRIPT_NAME: &str = "TwemojiMozilla";

/// The letters before U+1F000 that are emojis without a variation selector.
const EARLY: &[(u32, u32)] = &[
    (0x231A, 0x231B),
    (0x23E9, 0x23EC),
    (0x23F0, 0x23F0),
    (0x23F3, 0x23F3),
    (0x25FD, 0x25FE),
    (0x2614, 0x2615),
    (0x2648, 0x2653),
    (0x267F, 0x267F),
    (0x2693, 0x2693),
    (0x26A1, 0x26A1),
    (0x26AA, 0x26AB),
    (0x26BD, 0x26BE),
    (0x26C4, 0x26C5),
    (0x26CE, 0x26CE),
    (0x26D4, 0x26D4),
    (0x26EA, 0x26EA),
    (0x26F2, 0x26F3),
    (0x26F5, 0x26F5),
    (0x26FA, 0x26FA),
    (0x26FD, 0x26FD),
    (0x2705, 0x2705),
    (0x270A, 0x270B),
    (0x2728, 0x2728),
    (0x274C, 0x274C),
    (0x274E, 0x274E),
    (0x2753, 0x2755),
    (0x2757, 0x2757),
    (0x2795, 0x2797),
    (0x27B0, 0x27B0),
    (0x27BF, 0x27BF),
    (0x2B1B, 0x2B1C),
    (0x2B50, 0x2B50),
    (0x2B55, 0x2B55),
];

fn is_emoji(letter: char) -> bool {
    let code = letter as u32;
    (0x1F000..0x20000).contains(&code)
        || EARLY.iter().any(|(first, last)| (*first..=*last).contains(&code))
}

/// The ranges of `text` that are emojis, whole with their selectors, tones and joiners.
pub(crate) fn ranges(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    if text.is_ascii() {
        return found;
    }
    let mut letters = text.char_indices().peekable();
    while let Some((start, letter)) = letters.next() {
        let end = start + letter.len_utf8();
        let selected = letters.peek().is_some_and(|(_, next)| *next == '\u{FE0F}');
        let follows = found.last().is_some_and(|last| last.end == start)
            && matches!(letter, '\u{FE0F}' | '\u{200D}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}');
        if !(is_emoji(letter) || selected || follows) {
            continue;
        }
        match found.last_mut().filter(|last| last.end == start) {
            Some(last) => last.end = end,
            None => found.push(start..end),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::ranges;

    #[test]
    fn emojis_are_whole_and_letters_are_left_alone() {
        let found = |text: &'static str| -> Vec<_> {
            ranges(text).into_iter().map(|range| &text[range]).collect()
        };
        assert_eq!(found("a 🎮🔥 b ❤️!"), ["🎮🔥", "❤️"]);
        assert_eq!(found("👨‍👩‍👧 1️⃣ 🇧🇷 👍🏽"), ["👨‍👩‍👧", "1️⃣", "🇧🇷", "👍🏽"]);
        assert!(found("ação ✕ ▼ → ❤ 123").is_empty());
    }
}
