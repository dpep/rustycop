//! Places in a text counted in characters.

/// How many bytes are counted together.
pub(super) const BLOCK: usize = 256;

/// How many characters come before each block of a text, and before its end.
#[derive(Debug)]
pub(super) struct Offsets(Vec<u32>);

impl Offsets {
    pub(super) fn of(text: &str) -> Self {
        let mut before = Vec::with_capacity(text.len() / BLOCK + 2);
        let mut count = 0;
        for block in text.as_bytes().chunks(BLOCK) {
            before.push(count);
            count += starts(block);
        }
        before.push(count);
        Self(before)
    }

    /// The character at a byte. What is past the end counts as one per byte.
    pub(super) fn char_at(&self, text: &str, byte: u32) -> u32 {
        let within = (byte as usize).min(text.len());
        let block = within / BLOCK;
        let rest = &text.as_bytes()[block * BLOCK..within];
        self.0[block] + starts(rest) + (byte - within as u32)
    }

    /// Where a character starts, or `None` if it is past the end.
    pub(super) fn byte_at(&self, text: &str, char: u32) -> Option<u32> {
        let block = self.0.partition_point(|&before| before <= char) - 1;
        let from = block * BLOCK;
        let wanted = (char - self.0[block]) as usize;
        let rest = text.as_bytes().get(from..).unwrap_or_default();
        let found = rest.iter().enumerate().filter(|(_, byte)| is_start(**byte));
        let mut found = found.map(|(at, _)| from + at).chain([text.len()]);
        found.nth(wanted).map(|at| at as u32)
    }
}

/// Every byte but the continuation bytes starts a character.
fn is_start(byte: u8) -> bool {
    (byte as i8) >= -0x40
}

pub(super) fn starts(bytes: &[u8]) -> u32 {
    bytes.iter().filter(|byte| is_start(**byte)).count() as u32
}

#[cfg(test)]
mod tests {
    use crate::source::{Source, Span};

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
            let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
            let mut count = 0;
            for (char, byte) in ends.enumerate() {
                assert_eq!(source.byte_at(char as i64), Some(byte as u32));
                assert_eq!(source.char_offset(byte as u32), char as u32);
                let rest = Span::new(byte as u32, text.len() as u32);
                assert_eq!(source.chars(rest) as usize, text[byte..].chars().count());
                count = char as i64;
            }
            assert_eq!(source.byte_at(count + 1), None);
            assert_eq!(source.byte_at(-1), None);
            let end = text.len() as u32;
            assert_eq!(source.char_offset(end + 2), count as u32 + 2);
            assert_eq!(source.chars(Span::new(end, end + 2)), 2);
        }
    }

    #[test]
    fn a_binary_file_counts_bytes() {
        let text = "# encoding: ascii-8bit\n'é'";
        let source = Source::new("a.rb", text.as_bytes().to_vec()).unwrap();
        let end = text.len() as u32;
        assert_eq!(source.char_offset(end), end);
        assert_eq!(source.byte_at(i64::from(end)), Some(end));
    }
}
