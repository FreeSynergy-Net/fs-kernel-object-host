//! The Unicode format characters (general category Cf), a fact of the Unicode standard.
//!
//! Pattern: Value Object (a set of ranges) - one place that says which characters only steer or hide (bidi controls, zero width,
//! byte order mark, tags), so a name cannot look like another one. Deviation: a table here, because the standard library has no
//! general category and the crate list may not grow for it.

/// The ranges of category Cf, inclusive (Unicode 16).
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// Whether `c` is a format character.
pub(crate) fn is_format(c: char) -> bool {
    let code = u32::from(c);
    FORMAT.iter().any(|&(from, to)| (from..=to).contains(&code))
}
