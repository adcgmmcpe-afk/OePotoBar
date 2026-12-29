//! French for the interface text written in English in the client's own screens.
//!
//! Every label a screen draws passes through [`french`] once, so a screen only names its
//! English text. Text the player typed never does.

use std::borrow::Cow;

mod words;

/// `text` in French; unchanged when the client has no French for it.
///
/// Digits stand for any number: `Worlds (#)` covers every count of worlds.
/// Lines and `·` parts are taken one by one when the whole text is unknown.
pub(super) fn french(text: &str) -> Cow<'_, str> {
    let whole = phrase(text);
    if *whole != *text {
        return whole;
    }
    for separator in ["\n", " · "] {
        if text.contains(separator) {
            let parts: Vec<_> = text.split(separator).map(french).collect();
            return Cow::Owned(parts.join(separator));
        }
    }
    if let Some(name) = text.strip_prefix("! ") {
        return Cow::Owned(format!("! {}", french(name)));
    }
    let mut parts = text.split(", ").map(phrase);
    if text.contains(", ")
        && text
            .split(", ")
            .zip(&mut parts)
            .all(|(from, to)| from != to)
    {
        let parts: Vec<_> = text.split(", ").map(phrase).collect();
        return Cow::Owned(parts.join(", "));
    }
    Cow::Borrowed(text)
}

/// One whole label or sentence.
fn phrase(text: &str) -> Cow<'_, str> {
    if let Some(found) = lookup(text) {
        return Cow::Borrowed(found);
    }
    if !text.bytes().any(|byte| byte.is_ascii_digit()) {
        return sentence(text);
    }
    let mut pattern = String::with_capacity(text.len());
    let mut numbers = Vec::new();
    let mut start = None;
    for (at, character) in text.char_indices().chain([(text.len(), ' ')]) {
        if character.is_ascii_digit() {
            start.get_or_insert(at);
            continue;
        }
        if let Some(start) = start.take() {
            numbers.push(&text[start..at]);
            pattern.push('#');
        }
        if at < text.len() {
            pattern.push(character);
        }
    }
    let Some(found) = lookup(&pattern) else {
        return sentence(text);
    };
    let mut numbers = numbers.into_iter();
    let mut filled = String::with_capacity(found.len() + 8);
    for character in found.chars() {
        match character {
            '#' => filled.push_str(numbers.next().unwrap_or_default()),
            character => filled.push(character),
        }
    }
    Cow::Owned(filled)
}

/// `text` in French when it is a known sentence around one name.
fn sentence(text: &str) -> Cow<'_, str> {
    for (english, french) in words::SENTENCES {
        if let Some((before, after)) = english.split_once("{}")
            && let Some(name) = text
                .strip_prefix(before)
                .and_then(|text| text.strip_suffix(after))
            && !name.is_empty()
        {
            return Cow::Owned(french.replacen("{}", name, 1));
        }
    }
    Cow::Borrowed(text)
}

fn lookup(text: &str) -> Option<&'static str> {
    super::settings::french_text(text).or_else(|| {
        words::WORDS
            .binary_search_by_key(&text, |(english, _)| english)
            .ok()
            .map(|index| words::WORDS[index].1)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_sorted_once_each_and_keep_their_numbers() {
        for pair in words::WORDS.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "{:?} before {:?}",
                pair[0].0,
                pair[1].0
            );
        }
        for (english, french) in words::WORDS {
            let numbers = |text: &str| text.matches('#').count();
            assert_eq!(numbers(english), numbers(french), "{english}");
        }
    }

    #[test]
    fn numbers_survive_translation_and_unknown_text_is_unchanged() {
        assert_eq!(french("Worlds (12)"), "Mondes (12)");
        assert_eq!(french("Quit OePotoBar?"), "Quitter OePotoBar ?");
        assert_eq!(
            french("3 of 4 permissions · Camera rotation, Controls"),
            "3 / 4 permissions · Rotation de la caméra, Commandes"
        );
        assert_eq!(french("Serveur de Léo 2"), "Serveur de Léo 2");
    }
}
