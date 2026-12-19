// Index two bytes per literal at compile time. A bucket is only a shortlist:
// confirm the full string in the original byte slice, including UTF-8 literals.
pub(crate) struct Keywords {
    words: &'static [&'static str],
    pairs: [u64; 1024],
}

impl Keywords {
    const fn bucket(a: u8, b: u8) -> usize {
        ((a as usize & 31) << 5) | (b as usize & 31)
    }
    pub(crate) const fn new(words: &'static [&'static str]) -> Self {
        assert!(words.len() <= 64);
        let mut pairs = [0; 1024];
        let mut i = 0;
        while i < words.len() {
            let word = words[i].as_bytes();
            assert!(word.len() >= 2);
            pairs[Self::bucket(word[0], word[1])] |= 1 << i;
            i += 1;
        }
        Self { words, pairs }
    }
    pub(crate) fn matches(&self, text: &str) -> bool {
        let bytes = text.as_bytes();
        for (pos, pair) in bytes.windows(2).enumerate() {
            let mut candidates = self.pairs[Self::bucket(pair[0], pair[1])];
            while candidates != 0 {
                let word = self.words[candidates.trailing_zeros() as usize].as_bytes();
                if bytes[pos..]
                    .get(..word.len())
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(word))
                {
                    return true;
                }
                candidates &= candidates - 1;
            }
        }
        false
    }
}
