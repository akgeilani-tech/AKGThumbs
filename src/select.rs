use std::cmp::Ordering;

use crate::config::{IMAGE_EXTENSIONS, MAX_ENTRY_BYTES};

/// Metadatos mínimos de una entrada de archivo comprimido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryMeta {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
    pub encrypted: bool,
}

impl EntryMeta {
    pub fn file(name: impl Into<String>, size: u64) -> Self {
        Self {
            name: name.into(),
            size,
            is_dir: false,
            encrypted: false,
        }
    }
}

/// Decide qué entrada usar como portada.
///
/// Prioriza nombres que contengan "cover" y, si no, aplica orden natural
/// (`2.png` antes que `10.png`). Devuelve el índice dentro de `entries`.
pub fn choose_index(entries: &[EntryMeta]) -> Option<usize> {
    let mut candidates: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| is_candidate(entry))
        .map(|(index, _)| index)
        .collect();

    candidates.sort_by(|&left, &right| {
        let left_entry = &entries[left];
        let right_entry = &entries[right];
        is_cover(&right_entry.name)
            .cmp(&is_cover(&left_entry.name))
            .then_with(|| natural_cmp(&left_entry.name, &right_entry.name))
    });

    candidates.first().copied()
}

/// Una entrada es candidata si es una imagen, no está cifrada, no es un
/// directorio, respeta el límite de tamaño y no es basura de macOS.
pub fn is_candidate(entry: &EntryMeta) -> bool {
    if entry.is_dir || entry.encrypted || entry.size == 0 || entry.size > MAX_ENTRY_BYTES {
        return false;
    }

    let normalized = entry.name.replace('\\', "/");
    if normalized.split('/').any(|part| part == "__MACOSX") {
        return false;
    }

    let basename = normalized.rsplit('/').next().unwrap_or("");
    if basename.is_empty() || basename.starts_with("._") {
        return false;
    }

    image_extension(basename).is_some()
}

pub fn image_extension(name: &str) -> Option<&str> {
    let extension = name.rsplit('.').next()?.to_ascii_lowercase();
    IMAGE_EXTENSIONS
        .iter()
        .copied()
        .find(|candidate| *candidate == extension)
}

fn is_cover(name: &str) -> bool {
    let basename = name.rsplit('/').next().unwrap_or(name);
    basename.to_ascii_lowercase().contains("cover")
}

#[derive(Debug, PartialEq, Eq)]
enum Token {
    Number(String),
    Text(String),
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();

    for character in input.chars() {
        if character.is_ascii_digit() {
            if !text.is_empty() {
                tokens.push(Token::Text(std::mem::take(&mut text)));
            }
            digits.push(character);
        } else {
            if !digits.is_empty() {
                tokens.push(Token::Number(std::mem::take(&mut digits)));
            }
            for lower in character.to_lowercase() {
                text.push(lower);
            }
        }
    }

    if !text.is_empty() {
        tokens.push(Token::Text(text));
    }
    if !digits.is_empty() {
        tokens.push(Token::Number(digits));
    }

    tokens
}

fn compare_numbers(left: &str, right: &str) -> Ordering {
    let left = left.trim_start_matches('0');
    let right = right.trim_start_matches('0');
    left.len()
        .cmp(&right.len())
        .then_with(|| left.cmp(right))
}

/// Comparación natural: los tramos numéricos se comparan como números.
pub fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left_tokens = tokenize(left);
    let right_tokens = tokenize(right);

    for (left_token, right_token) in left_tokens.iter().zip(right_tokens.iter()) {
        let ordering = match (left_token, right_token) {
            (Token::Number(left), Token::Number(right)) => compare_numbers(left, right),
            (Token::Number(_), Token::Text(_)) => Ordering::Less,
            (Token::Text(_), Token::Number(_)) => Ordering::Greater,
            (Token::Text(left), Token::Text(right)) => left.cmp(right),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left_tokens.len().cmp(&right_tokens.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_prefers_numeric_order() {
        assert_eq!(natural_cmp("2.png", "10.png"), Ordering::Less);
        assert_eq!(natural_cmp("page 009.jpg", "page 10.jpg"), Ordering::Less);
        assert_eq!(natural_cmp("A.png", "a.png"), Ordering::Equal);
    }

    #[test]
    fn cover_wins_over_first_alphabetical() {
        let entries = vec![
            EntryMeta::file("001.png", 100),
            EntryMeta::file("cover.jpg", 100),
            EntryMeta::file("002.png", 100),
        ];
        assert_eq!(choose_index(&entries), Some(1));
    }

    #[test]
    fn ignores_macos_and_small_entries() {
        let entries = vec![
            EntryMeta::file("__MACOSX/._cover.png", 100),
            EntryMeta::file("empty.png", 0),
            EntryMeta::file("notes.txt", 100),
            EntryMeta::file("pages/003.png", 100),
        ];
        assert_eq!(choose_index(&entries), Some(3));
    }

    #[test]
    fn ignores_directories_and_encrypted_entries() {
        let mut directory = EntryMeta::file("cover", 100);
        directory.is_dir = true;
        let mut encrypted = EntryMeta::file("cover.png", 100);
        encrypted.encrypted = true;
        let entries = vec![directory, encrypted, EntryMeta::file("02.png", 100)];
        assert_eq!(choose_index(&entries), Some(2));
    }

    #[test]
    fn no_candidates_returns_none() {
        let entries = vec![EntryMeta::file("readme.txt", 10)];
        assert_eq!(choose_index(&entries), None);
    }
}
