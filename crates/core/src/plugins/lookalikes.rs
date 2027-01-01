use serde_json::Value;

use super::repositories::{Repository, trusted};
use super::signers;
use crate::support::translations::tr_with;

const FULL_WIDTH: core::ops::RangeInclusive<u32> = 0xFF01..=0xFF5E;
const FULL_WIDTH_START: u32 = 0xFEE0;
const STYLED_LETTERS: core::ops::RangeInclusive<u32> = 0x1D400..=0x1D6A3;
const STYLED_DIGITS: core::ops::RangeInclusive<u32> = 0x1D7CE..=0x1D7FF;
const LETTERS: u32 = 26;
const DIGITS: u32 = 10;
const SHORTEST_NAME: usize = 3;

const ADDED_WORDS: [&str; 15] = [
    "official", "plus", "pro", "new", "fixed", "updated", "beta", "plugin", "addon", "v2", "v3",
    "2", "3", "4", "5",
];

const LOOKALIKES: [(&str, &str); 33] = [
    ("2", "²₂②"),
    ("3", "³₃③"),
    ("4", "⁴₄④"),
    ("5", "⁵₅⑤"),
    ("6", "⁶₆⑥"),
    ("7", "⁷₇⑦"),
    ("8", "⁸₈⑧"),
    ("9", "⁹₉⑨"),
    ("a", "ªàáâãäåāăąǎǟǡǻȁȃȧɑαаᴀᴬᵃḁạảấầẩẫậắằẳẵặₐⓐ"),
    ("b", "ßβƄʙЬвᴮᵇḃḅḇℬⓑꓐ"),
    ("c", "çćĉċčϲсᴄᶜḉℂℭⅽⓒ"),
    ("d", "ďđɗԁᴅᴰᵈḋḍḏḑḓⅅⅆⅾⓓ"),
    ("e", "εèéêëēĕėęěȅȇȩеєҽᴱᵉḕḗḙḛḝẹẻẽếềểễệₑ℮ℯℰⅇⓔ"),
    ("f", "ƒᶠḟℱⓕꜰ"),
    ("g", "ĝğġģǧǵɡɢցᴳᵍḡℊⓖ"),
    ("h", "ĥħȟʜнһհᴴḣḥḧḩḫẖₕℋℌℍℎⓗ"),
    ("j", "ĵǰϳјᴊᴶⅉⓙ"),
    ("k", "ķǩκкᴋᴷᵏḱḳḵₖⓚ"),
    ("l", "|¹ìíîïĩīĭįıĺļľłǀǐȉȋɩɪΙιіӏᴵᴸᵢḭḯḷḹḻḽỉịⁱ₁ₗℐℑℒℓℹⅈⅰⅼ①ⓘⓛꓲ"),
    ("n", "ñńņňǹɴηпոᴺṅṇṉṋⁿₙℕⓝ"),
    (
        "o",
        "ºòóôõöøōŏőơǒǫǭȍȏȫȭȯȱοσоօ٥۵०০ᴏᴼᵒṍṏṑṓọỏốồổỗộớờởỡợ⁰₀ₒℴⓞ⓪○",
    ),
    ("p", "ρрᴘᴩᴾᵖṕṗₚℙⓟ"),
    ("q", "ԛզℚⓠ"),
    ("r", "ŕŗřȑȓʀгᴦᴿᵣṙṛṝṟℛℜℝⓡ"),
    ("rn", "мᴍᴹᵐḿṁṃₘℳⅿⓜ"),
    ("s", "śŝşšſƽșѕṡṣṥṧṩẛₛⓢꜱ"),
    ("t", "ţťŧțτтᴛᵀᵗṫṭṯṱẗₜⓣ"),
    ("u", "ùúûüũūŭůűųưǔǖǘǚǜȕȗʋμυцսᴜᵁᵘᵤṳṵṷṹṻụủứừửữựⓤ"),
    ("v", "νѵᴠᵛᵥṽṿⅴⓥ"),
    ("w", "ŵɯωшԝᴡᵂẁẃẅẇẉẘⓦ"),
    ("x", "×χхẋẍₓⅹⓧ"),
    ("y", "ýÿŷȳʏγуүẏẙỳỵỷỹⓨ"),
    ("z", "źżžʐᴢᶻẑẓẕℤℨⓩ"),
];

/// Greek capitals look like other Latin letters than their small forms do.
const GREEK_CAPITALS: [(&str, &str); 14] = [
    ("a", "ΑΆ"),
    ("b", "Β"),
    ("e", "ΕΈ"),
    ("h", "ΗΉ"),
    ("k", "Κ"),
    ("l", "ΙΊΪ"),
    ("n", "Ν"),
    ("o", "ΟΌ"),
    ("p", "Ρ"),
    ("rn", "Μ"),
    ("t", "Τ"),
    ("x", "Χ"),
    ("y", "ΥΎΫ"),
    ("z", "Ζ"),
];

/// Letters in special styles, such as bold or full width, as the plain letter they are.
fn unstyled(letter: char) -> char {
    let code = u32::from(letter);

    let plain = if FULL_WIDTH.contains(&code) {
        code - FULL_WIDTH_START
    } else if STYLED_LETTERS.contains(&code) {
        u32::from(b'a') + (code - STYLED_LETTERS.start()) % (2 * LETTERS) % LETTERS
    } else if STYLED_DIGITS.contains(&code) {
        u32::from(b'0') + (code - STYLED_DIGITS.start()) % DIGITS
    } else {
        code
    };

    char::from_u32(plain).unwrap_or(letter)
}

fn push_plain(letter: char, plain: &mut String) {
    let known = LOOKALIKES
        .iter()
        .find(|(_, letters)| !letter.is_ascii() && letters.contains(letter));

    match (known, letter) {
        (Some((same, _)), _) => plain.push_str(same),
        (None, '0') => plain.push('o'),
        (None, '1' | 'i') => plain.push('l'),
        (None, 'm') => plain.push_str("rn"),
        (None, letter) if letter.is_alphanumeric() => plain.push(letter),
        _ => {}
    }
}

/// What a name looks like: names that a person can't tell apart give the same text.
pub fn plain(name: &str) -> String {
    let mut plain = String::with_capacity(name.len());

    for letter in name.chars().map(unstyled) {
        let capital = GREEK_CAPITALS
            .iter()
            .find(|(_, letters)| letters.contains(letter));

        if let Some((same, _)) = capital {
            plain.push_str(same);
        } else {
            letter
                .to_lowercase()
                .for_each(|letter| push_plain(letter, &mut plain));
        }
    }

    plain
}

fn without_added_word(name: &str) -> Option<&str> {
    ADDED_WORDS.iter().find_map(|word| {
        let word = plain(word);

        name.strip_suffix(word.as_str())
            .or_else(|| name.strip_prefix(word.as_str()))
            .filter(|rest| rest.chars().count() >= SHORTEST_NAME)
    })
}

/// Whether `name` could be taken for `original`, also with a word such as "Pro" added to it.
pub fn copies(name: &str, original: &str) -> bool {
    let original = plain(original);
    let name = plain(name);
    let mut left = name.as_str();

    while !original.is_empty() {
        if left == original {
            return true;
        }

        match without_added_word(left) {
            Some(rest) => left = rest,
            None => return false,
        }
    }

    false
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imitated {
    pub name: String,
    pub official: bool,
}

fn entry_name(entry: &Value) -> Option<&str> {
    entry.get("name").and_then(Value::as_str)
}

fn entry_repository(entry: &Value) -> Option<&str> {
    entry.get("repository").and_then(Value::as_str)
}

/// The official addon, or the installed one from another repository, whose name an outside addon copies.
pub fn imitated(
    catalog: &Value,
    list: &str,
    name: &str,
    repository: Option<&str>,
    installed: impl Fn(&Value) -> bool,
) -> Option<Imitated> {
    let entries = catalog.get(list)?.as_array()?;

    let copied = |official: bool| {
        entries
            .iter()
            .filter(|entry| entry_repository(entry).is_none() == official)
            .filter(|entry| official || entry_repository(entry) != repository)
            .filter(|entry| entry_name(entry).is_some_and(|original| copies(name, original)))
            .find(|entry| official || installed(entry))
            .and_then(entry_name)
            .map(|name| Imitated {
                name: name.to_owned(),
                official,
            })
    };

    copied(true).or_else(|| copied(false))
}

fn is_installed(list: &str, entry: &Value, repositories: &[Repository]) -> bool {
    let Some(identifier) = entry.get("id").and_then(Value::as_str) else {
        return false;
    };

    let signer = signers::signer(&signers::addon_name(list, identifier));

    signer.is_some_and(|signer| {
        repositories
            .iter()
            .any(|known| known.key == signer && Some(known.url.as_str()) == entry_repository(entry))
    })
}

fn warning_text(imitated: Imitated) -> String {
    let text = if imitated.official {
        "ASTRAL_NOT_THE_OFFICIAL_ADDON"
    } else {
        "ASTRAL_NOT_THE_INSTALLED_ADDON"
    };

    tr_with(text, &[("name", imitated.name)])
}

fn warning_from(list: &str, name: &str, repository: Option<&str>) -> Option<String> {
    let repositories = trusted();

    super::marketplace::with_entries(|catalog| {
        imitated(catalog, list, name, repository, |entry| {
            is_installed(list, entry, &repositories)
        })
    })
    .map(warning_text)
}

/// What to say about a listed addon from an outside repository that copies the name of a trusted one.
pub fn listing_warning(list: &str, package: &Value) -> Option<String> {
    let repository = entry_repository(package)?;

    warning_from(list, entry_name(package)?, Some(repository))
}

/// What to say about a plugin from a link or a file that copies the name of a trusted one.
pub fn plugin_warning(name: &str, signer_key: Option<&str>) -> Option<String> {
    if signer_key.is_some_and(|key| key == crate::app::state::signing_key()) {
        return None;
    }

    let repository = trusted()
        .into_iter()
        .find(|known| Some(known.key.as_str()) == signer_key)
        .map(|known| known.url);

    warning_from("plugins", name, repository.as_deref())
}
