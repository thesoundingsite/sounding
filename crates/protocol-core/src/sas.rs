//! The Short Auth String: four words both clients show beside the result so
//! two humans can confirm they were in the same Sounding
//! (`docs/protocol.md` §6, `docs/product.md` §2).
//!
//! One SAS per attempt, over the full transcript hash. It is a **consistency
//! check** — "same words, same conversation" — and an audit artefact, not the
//! load-bearing anti-MITM defence: that job belongs to the code and the PAKE
//! ([`crate::pake`]), which binds the counterparty *before* either Bound is
//! entered rather than after both are. A relay running two separate sessions
//! still cannot make both parties' words agree, so a mismatch here remains
//! worth showing; but nothing in the product may claim more of it than that.

use sha2::{Digest, Sha256};

use crate::TranscriptHash;

/// Words per SAS. Four 8-bit indices = 32 bits of fingerprint, which is what
/// two humans will actually read to each other.
pub const SAS_WORD_COUNT: usize = 4;

/// SHA-256 of [`SAS_WORDS`] joined by `\n`, with a trailing `\n`.
///
/// Pinned so the list can never change quietly: a changed list means two
/// clients on different bundle versions read different words at each other and
/// conclude they are being attacked. Changing it is a protocol break.
pub const SAS_WORDLIST_SHA256: [u8; 32] = [
    0x4e, 0x04, 0x31, 0x20, 0xf3, 0x8d, 0xcb, 0xda, 0x55, 0x6d, 0x82, 0xdc, 0x1d, 0x5d, 0xde, 0xb5,
    0xd5, 0x0c, 0x1b, 0xe5, 0x01, 0xa0, 0xf4, 0xa6, 0x7d, 0x08, 0xb5, 0x44, 0xed, 0x65, 0x42, 0x4d,
];

/// The fixed 256-word SAS list — one source of truth for `crates/core`,
/// `relayd` and the web shell.
///
/// Properties the tests enforce: exactly 256 entries, lowercase ASCII, 4–9
/// letters, all distinct, no two within edit distance 1, and no two sharing
/// their first three letters. Concrete everyday nouns, chosen to survive a bad
/// phone line.
///
/// **Also the vocabulary for the codes** the creator's browser generates and
/// the spoken-mode helper suggests ([`crate::pake::code_from_entropy`]): one
/// list means a human learns one kind of word, and the properties that make a
/// SAS survive a phone call are exactly the ones a spoken code needs. Being
/// lowercase ASCII is load-bearing twice over — it is what lets a code ride
/// the invite fragment with a delimiter that cannot occur inside it
/// (`crate::fragment`).
pub const SAS_WORDS: [&str; 256] = [
    "anchor",
    "antler",
    "apple",
    "apron",
    "arrow",
    "atlas",
    "avocado",
    "badge",
    "bagel",
    "bamboo",
    "bandit",
    "basket",
    "beetle",
    "bishop",
    "blossom",
    "bobcat",
    "bonfire",
    "bottle",
    "bracket",
    "bridge",
    "bronze",
    "bucket",
    "buffalo",
    "bugle",
    "bundle",
    "button",
    "cabin",
    "cactus",
    "candle",
    "cargo",
    "castle",
    "cedar",
    "cement",
    "cheddar",
    "chimney",
    "circus",
    "clarinet",
    "clover",
    "cobra",
    "comet",
    "copper",
    "coral",
    "cougar",
    "cowboy",
    "crater",
    "crystal",
    "cushion",
    "cymbal",
    "dagger",
    "dentist",
    "desert",
    "diamond",
    "dolphin",
    "domino",
    "donkey",
    "dragon",
    "eagle",
    "ember",
    "engine",
    "fabric",
    "falcon",
    "fantasy",
    "farmer",
    "fender",
    "ferry",
    "fiddle",
    "flamingo",
    "flute",
    "forest",
    "fossil",
    "fragment",
    "freezer",
    "frisbee",
    "galaxy",
    "garden",
    "gazelle",
    "giraffe",
    "glitter",
    "gopher",
    "granite",
    "gumbo",
    "gutter",
    "hammer",
    "harbor",
    "helmet",
    "hermit",
    "hickory",
    "hollow",
    "honey",
    "hornet",
    "hunter",
    "husky",
    "iguana",
    "indigo",
    "ivory",
    "jacket",
    "jaguar",
    "jersey",
    "jigsaw",
    "jockey",
    "journal",
    "kayak",
    "kennel",
    "kettle",
    "kitten",
    "koala",
    "ladder",
    "lagoon",
    "laptop",
    "laser",
    "lavender",
    "lentil",
    "leopard",
    "lettuce",
    "lilac",
    "lobster",
    "locker",
    "lumber",
    "mango",
    "maple",
    "marble",
    "mascot",
    "medal",
    "melon",
    "mentor",
    "mineral",
    "mirror",
    "mosaic",
    "muffin",
    "mustard",
    "napkin",
    "nectar",
    "nickel",
    "noodle",
    "nugget",
    "oatmeal",
    "ocelot",
    "octopus",
    "olive",
    "orbit",
    "orchid",
    "ostrich",
    "outlaw",
    "oxygen",
    "oyster",
    "paddle",
    "pancake",
    "papaya",
    "parrot",
    "peanut",
    "pebble",
    "pelican",
    "pencil",
    "pheasant",
    "piano",
    "pickle",
    "pillow",
    "piston",
    "planet",
    "pocket",
    "pony",
    "poppy",
    "portal",
    "prairie",
    "pretzel",
    "prism",
    "pudding",
    "puppet",
    "python",
    "quarry",
    "rabbit",
    "raccoon",
    "radar",
    "ranger",
    "rattle",
    "raven",
    "ribbon",
    "rooster",
    "rubber",
    "rudder",
    "salmon",
    "sandal",
    "sapling",
    "satin",
    "scooter",
    "seagull",
    "sequoia",
    "shadow",
    "sherbet",
    "shovel",
    "shrimp",
    "siren",
    "skillet",
    "sleigh",
    "smoothie",
    "snapper",
    "sneaker",
    "snorkel",
    "soprano",
    "spaniel",
    "spider",
    "spruce",
    "squirrel",
    "stadium",
    "stencil",
    "stopwatch",
    "strudel",
    "sugar",
    "sushi",
    "sweater",
    "syrup",
    "tablet",
    "tadpole",
    "tandem",
    "tapestry",
    "temple",
    "termite",
    "thimble",
    "ticket",
    "tiger",
    "timber",
    "tinsel",
    "tomato",
    "topaz",
    "torch",
    "towel",
    "tractor",
    "treasure",
    "tripod",
    "trumpet",
    "tulip",
    "tundra",
    "tuxedo",
    "ukulele",
    "umbrella",
    "unicorn",
    "velvet",
    "vinegar",
    "violet",
    "voyage",
    "waffle",
    "wagon",
    "walnut",
    "waterfall",
    "weasel",
    "whistle",
    "widget",
    "window",
    "wisdom",
    "wombat",
    "woodland",
    "wrench",
    "yarn",
    "yogurt",
    "zebra",
    "zipper",
];

/// Four words derived from a 32-byte binding value.
///
/// Carries `&'static str`s from [`SAS_WORDS`]: a `Sas` cannot hold a word that
/// is not on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sas([&'static str; SAS_WORD_COUNT]);

impl Sas {
    /// The SAS both clients show next to the result bit, over the full
    /// transcript of the attempt.
    pub fn for_result(transcript: &TranscriptHash) -> Sas {
        Sas::derive(b"sounding/sas-result/v1", transcript.as_bytes())
    }

    pub fn words(&self) -> [&'static str; SAS_WORD_COUNT] {
        self.0
    }

    /// `SHA-256(domain || value)`, then one word per leading byte. The domain
    /// is what keeps these words unrelated to anything else derived from the
    /// same transcript.
    fn derive(domain: &[u8], value: &[u8; 32]) -> Sas {
        let mut hasher = Sha256::new();
        hasher.update(domain);
        hasher.update(value);
        let seed: [u8; 32] = hasher.finalize().into();
        let mut words = [""; SAS_WORD_COUNT];
        for (word, byte) in words.iter_mut().zip(seed.iter()) {
            *word = SAS_WORDS[*byte as usize];
        }
        Sas(words)
    }
}

impl std::fmt::Display for Sas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} {} {}", self.0[0], self.0[1], self.0[2], self.0[3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wordlist_is_pinned() {
        let mut hasher = Sha256::new();
        for word in SAS_WORDS {
            hasher.update(word.as_bytes());
            hasher.update(b"\n");
        }
        let digest: [u8; 32] = hasher.finalize().into();
        assert_eq!(
            digest, SAS_WORDLIST_SHA256,
            "the SAS wordlist changed; that is a protocol break, not a tweak"
        );
    }

    #[test]
    fn the_wordlist_is_speakable() {
        assert_eq!(SAS_WORDS.len(), 256);
        for word in SAS_WORDS {
            assert!(
                (4..=9).contains(&word.len()),
                "{word} is the wrong length for a spoken word"
            );
            assert!(
                word.bytes().all(|b| b.is_ascii_lowercase()),
                "{word} is not plain lowercase ASCII"
            );
        }
    }

    #[test]
    fn no_two_words_can_be_confused() {
        for (i, a) in SAS_WORDS.iter().enumerate() {
            for b in SAS_WORDS.iter().skip(i + 1) {
                assert_ne!(a, b, "duplicate word");
                assert_ne!(a[..3], b[..3], "{a} and {b} start alike");
                assert!(
                    edit_distance(a, b) > 1,
                    "{a} and {b} are one typo/mishearing apart"
                );
            }
        }
    }

    #[test]
    fn sas_words_come_from_the_list_and_are_stable() {
        let sas = Sas::for_result(&TranscriptHash::from_bytes([0u8; 32]));
        // Frozen vector: any change to the derivation moves these words.
        assert_eq!(sas.words(), ["tadpole", "tablet", "velvet", "jigsaw"]);
        assert_eq!(sas.to_string(), "tadpole tablet velvet jigsaw");
        for word in sas.words() {
            assert!(SAS_WORDS.contains(&word));
        }
    }

    #[test]
    fn the_words_follow_the_transcript() {
        assert_ne!(
            Sas::for_result(&TranscriptHash::from_bytes([0u8; 32])),
            Sas::for_result(&TranscriptHash::from_bytes([1u8; 32]))
        );
    }

    fn edit_distance(a: &str, b: &str) -> usize {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut prev: Vec<usize> = (0..=b.len()).collect();
        for (i, ca) in a.iter().enumerate() {
            let mut row = vec![i + 1];
            for (j, cb) in b.iter().enumerate() {
                let cost = usize::from(ca != cb);
                row.push((prev[j + 1] + 1).min(row[j] + 1).min(prev[j] + cost));
            }
            prev = row;
        }
        prev[b.len()]
    }
}
