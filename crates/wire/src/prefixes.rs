struct Entry {
    text: Vec<u8>,
    longest_above: Option<usize>,
    first: Match,
}

#[derive(Clone, Copy)]
struct Match {
    order: usize,
    length: usize,
}

/// Prefixes in byte order, each pointing at the longest other one it starts with. All prefixes of a text are then on
/// one short chain, however many there are.
#[derive(Default)]
pub(crate) struct Prefixes(Vec<Entry>);

impl<'a> FromIterator<&'a [u8]> for Prefixes {
    fn from_iter<T: IntoIterator<Item = &'a [u8]>>(prefixes: T) -> Self {
        let mut ordered: Vec<(&[u8], usize)> = prefixes
            .into_iter()
            .enumerate()
            .map(|(order, text)| (text, order))
            .collect();
        ordered.sort_unstable();
        ordered.dedup_by_key(|(text, _)| *text);
        let mut sorted = Self(Vec::with_capacity(ordered.len()));

        for (text, order) in ordered {
            let longest_above = sorted
                .0
                .len()
                .checked_sub(1)
                .and_then(|last| sorted.on_chain(last, text));

            let own = Match {
                order,
                length: text.len(),
            };

            let first = longest_above
                .map(|above| sorted.0[above].first)
                .filter(|above| above.order < order)
                .unwrap_or(own);
            sorted.0.push(Entry {
                text: text.to_vec(),
                longest_above,
                first,
            });
        }

        sorted
    }
}

impl Prefixes {
    pub(crate) const NONE: Self = Self(Vec::new());

    fn on_chain(&self, from: usize, text: &[u8]) -> Option<usize> {
        let mut current = Some(from);

        while let Some(index) = current {
            if text.starts_with(&self.0[index].text) {
                return Some(index);
            }

            current = self.0[index].longest_above;
        }

        None
    }

    /// The length of the prefix that was named first among those the text starts with.
    pub(crate) fn first_length(&self, text: &[u8]) -> Option<usize> {
        let after = self.0.partition_point(|entry| *entry.text <= *text);

        self.on_chain(after.checked_sub(1)?, text)
            .map(|index| self.0[index].first.length)
    }

    pub(crate) fn matches(&self, text: &[u8]) -> bool {
        self.first_length(text).is_some()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::Prefixes;

    const ALPHABET: [u8; 3] = *b"ab:";

    fn listed_first(prefixes: &[Vec<u8>], text: &[u8]) -> Option<usize> {
        prefixes
            .iter()
            .find(|prefix| text.starts_with(prefix))
            .map(Vec::len)
    }

    fn texts(longest: u32) -> Vec<Vec<u8>> {
        (0..=longest)
            .flat_map(|length| {
                (0..ALPHABET.len().pow(length)).map(move |number| {
                    (0..length)
                        .map(|place| ALPHABET[number / ALPHABET.len().pow(place) % ALPHABET.len()])
                        .collect()
                })
            })
            .collect()
    }

    #[test]
    fn finds_what_a_look_through_the_whole_list_finds() {
        let texts = texts(5);

        for seed in 1..60 {
            let prefixes: Vec<Vec<u8>> = (0..seed % 24)
                .map(|index| texts[1 + (index * 7919 + seed * 104_729) % (texts.len() - 1)].clone())
                .collect();
            let sorted: Prefixes = prefixes.iter().map(Vec::as_slice).collect();

            for text in &texts {
                assert_eq!(
                    sorted.first_length(text),
                    listed_first(&prefixes, text),
                    "{text:?} in {prefixes:?}"
                );
            }
        }
    }

    #[test]
    fn nothing_matches_an_empty_list() {
        let none = Prefixes::default();
        assert!(none.is_empty());
        assert!(!none.matches(b"message.author:1"));
    }
}
