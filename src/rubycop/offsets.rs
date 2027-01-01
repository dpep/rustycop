//! Places in a file counted in characters, as Ruby has them.

use crate::source::{Source, Span};

/// How many bytes are counted together.
const BLOCK: usize = 256;

/// The characters before each block of a file.
pub(super) struct Offsets<'r> {
    text: &'r str,
    /// Empty if every character is a byte.
    before: Vec<u32>,
}

impl<'r> Offsets<'r> {
    pub(super) fn of(source: &'r Source) -> Self {
        let text = source.text();
        // A binary file counts bytes, whatever they are.
        let size = Span::new(0, text.len() as u32);
        let is_plain = source.chars(size) == size.len();
        let mut before = Vec::new();
        if !is_plain {
            let mut count = 0;
            for block in text.as_bytes().chunks(BLOCK) {
                before.push(count);
                count += starts(block);
            }
            before.push(count);
        }
        Self { text, before }
    }

    /// The character at a byte. What is past the end counts as one per byte.
    pub(super) fn char_at(&self, byte: u32) -> u32 {
        if self.before.is_empty() {
            return byte;
        }
        let size = self.text.len();
        let within = (byte as usize).min(size);
        let block = within / BLOCK;
        let rest = &self.text.as_bytes()[block * BLOCK..within];
        self.before[block] + starts(rest) + byte.saturating_sub(size as u32)
    }

    /// Where a character starts, or `None` if it is past the end.
    pub(super) fn byte_at(&self, char: i64) -> Option<u32> {
        let size = self.text.len();
        if self.before.is_empty() {
            let byte = usize::try_from(char).ok()?;
            return (byte <= size).then_some(byte as u32);
        }
        let char = u32::try_from(char).ok()?;
        let block = self.before.partition_point(|&before| before <= char) - 1;
        let from = block * BLOCK;
        let wanted = (char - self.before[block]) as usize;
        let rest = self.text.as_bytes().get(from..).unwrap_or_default();
        let found = rest.iter().enumerate().filter(|(_, byte)| is_start(**byte));
        let mut found = found.map(|(at, _)| from + at).chain([size]);
        found.nth(wanted).map(|at| at as u32)
    }
}

/// Every byte but the continuation bytes starts a character.
fn is_start(byte: u8) -> bool {
    (byte as i8) >= -0x40
}

fn starts(bytes: &[u8]) -> u32 {
    bytes.iter().filter(|byte| is_start(**byte)).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_those_of_a_full_count() {
        // Characters of every width, at every place around a block's edge.
        let letters = ["a", "é", "漢", "👍"];
        let long = |from: usize| -> String {
            let pick = |n: usize| letters[(n * n + from) % letters.len()];
            "x".repeat(from) + &(0..700).map(pick).collect::<String>()
        };
        let texts = (0..5)
            .map(long)
            .chain(["".into(), "abc".into(), "é".into()]);
        for text in texts {
            let source = Source::of("a.rb", text.clone());
            let offsets = Offsets::of(&source);
            let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
            let mut count = 0;
            for (char, byte) in ends.enumerate() {
                assert_eq!(offsets.byte_at(char as i64), Some(byte as u32));
                assert_eq!(offsets.char_at(byte as u32), char as u32);
                count = char as i64;
            }
            assert_eq!(offsets.byte_at(count + 1), None);
            assert_eq!(offsets.byte_at(-1), None);
            let past = text.len() as u32 + 2;
            assert_eq!(offsets.char_at(past), source.char_offset(past));
        }
    }

    #[test]
    fn a_binary_file_counts_bytes() {
        let text = "# encoding: ascii-8bit\n'é'";
        let source = Source::new("a.rb", text.as_bytes().to_vec()).unwrap();
        let offsets = Offsets::of(&source);
        let end = text.len() as u32;
        assert_eq!(offsets.char_at(end), end);
        assert_eq!(offsets.byte_at(i64::from(end)), Some(end));
    }
}
