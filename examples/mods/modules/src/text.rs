//! Widths of HUD text, so a plate fits what it holds without asking the host.

/// Thousandths of an em each character from space to `~` advances in the menu's face.
const ADVANCES: [u16; 95] = [
    260, 269, 408, 646, 572, 831, 732, 225, 300, 300, 551, 572, 268, 322, 268, 372, 572, 572, 572,
    572, 572, 572, 572, 572, 572, 572, 268, 268, 572, 572, 572, 434, 899, 639, 650, 632, 730, 556,
    519, 728, 741, 339, 273, 619, 524, 907, 760, 781, 605, 781, 622, 549, 556, 731, 600, 930, 586,
    566, 572, 329, 372, 329, 572, 444, 281, 561, 615, 480, 615, 564, 344, 615, 618, 258, 258, 534,
    258, 935, 618, 605, 615, 615, 413, 479, 361, 618, 508, 786, 529, 510, 470, 380, 551, 380, 572,
];
/// The advance of the accented letters HUD text uses.
const OTHER: u16 = 572;
/// Free space on both sides of a line together.
const PADDING: f32 = 11.0;

/// The width in GUI units of `text` drawn `size` pixels high on a 1080p screen.
pub fn width(text: &str, size: f32) -> f32 {
    let sum: u32 = text
        .chars()
        .map(|character| {
            let index = (character as usize).wrapping_sub(32);
            u32::from(ADVANCES.get(index).copied().unwrap_or(OTHER))
        })
        .sum();
    sum as f32 / 1000.0 * size / 2.0
}

/// The width of a line of text with its plate, in whole units so it seldom changes.
pub fn plate(text: &str) -> f32 {
    (width(text, 18.0) + PADDING).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plates_grow_with_their_text() {
        assert_eq!(width("", 18.0), 0.0);
        assert!(plate("FPS : 1000") > plate("FPS : 60"));
        assert!(width("é", 18.0) > 0.0);
    }
}
