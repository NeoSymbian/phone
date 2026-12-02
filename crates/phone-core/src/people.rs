// SPDX-License-Identifier: Apache-2.0
//! The Contacts page without UI (NEOPHONE v2 p2-contacts-*): avatars, the list's section offsets and the letter
//! strip's spans, search hits, the card's
//! speed-dial key, block and birthday lines, the editor's checks, vCard merging and the known-number hashes MODEMD gets.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use contacts::index::{Mark, Section};
use contacts::{Birthday, Book, Contact, Label, NameOrder};
use phone_rules::number;

/// A section band's and a row's height on the list (dp), for scrolling to a section.
pub const BAND_H: f32 = 34.0;
pub const ROW_H: f32 = 56.0;
/// The letter strip's pitch (dp per place).
pub const INDEX_PITCH: f32 = 15.0;

/// The initials an avatar shows: the first letters of the first two words ("#" for none).
pub fn initials(name: &str) -> String {
    let i: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if i.is_empty() { "#".into() } else { i }
}

/// An avatar colour (0xRRGGBB) that stays with the contact.
pub fn tint(id: u32) -> u32 {
    const TINTS: [u32; 8] = [
        0x22b46a, 0xd6409f, 0xe8833a, 0x8b5cf6, 0x14a3a3, 0x2f80ed, 0xe5484d, 0x14a37f,
    ];
    TINTS[id as usize % TINTS.len()]
}

/// A blocked contact's avatar: the colour at 45 % saturation.
pub fn desaturate(rgb: u32) -> u32 {
    let ch = |s: u32| ((rgb >> s) & 0xff) as f32;
    let (r, g, b) = (ch(16), ch(8), ch(0));
    let grey = 0.299 * r + 0.587 * g + 0.114 * b;
    let mix = |c: f32| (grey + (c - grey) * 0.45) as u32 & 0xff;
    mix(r) << 16 | mix(g) << 8 | mix(b)
}

/// Where each section's band starts below the first one (dp).
pub fn tops(sections: &[Section]) -> Vec<f32> {
    let mut y = 0.0;
    sections
        .iter()
        .map(|s| {
            let top = y;
            y += BAND_H + ROW_H * s.ids.len() as f32;
            top
        })
        .collect()
}

/// How many places the letter strip has in a list `height` dp high.
pub fn index_room(height: f32) -> usize {
    (height / INDEX_PITCH).max(3.0) as usize
}

/// Where each strip place is lit: [start, end) of the list's scroll (dp below the first band, as [`tops`]). The first
/// letter is lit above the first band too; a dash never is (an empty span).
pub fn index_spans(marks: &[Mark], tops: &[f32]) -> Vec<(f32, f32)> {
    let start = |k: &Mark| k.sections.first().map(|&i| tops[i]);
    let mut first = true;
    marks
        .iter()
        .enumerate()
        .map(|(n, k)| {
            let Some(s) = start(k) else {
                return (0.0, 0.0);
            };
            let end = marks[n + 1..].iter().find_map(start).unwrap_or(f32::MAX);
            let s = if core::mem::take(&mut first) {
                f32::MIN
            } else {
                s
            };
            (s, end)
        })
        .collect()
}

fn low(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// `text` cut around the first place `query` matches (case folded): (before, match, after); `word_start`: only at the
/// start of a word, else anywhere ([`Book::search`] matches inside words too).
pub fn split_word<'a>(
    text: &'a str,
    query: &str,
    word_start: bool,
) -> Option<(&'a str, &'a str, &'a str)> {
    let q: Vec<char> = query.chars().map(low).collect();
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    if q.is_empty() || q.len() > cs.len() {
        return None;
    }
    (0..=cs.len() - q.len())
        .filter(|&i| !word_start || i == 0 || cs[i - 1].1.is_whitespace())
        .find(|&i| (0..q.len()).all(|k| low(cs[i + k].1) == q[k]))
        .map(|i| {
            let (a, b) = (cs[i].0, cs.get(i + q.len()).map_or(text.len(), |c| c.0));
            (&text[..a], &text[a..b], &text[b..])
        })
}

/// A search result's two lines, each as (before, match, after): the name, then the first number or what matched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hit {
    pub name: [String; 3],
    pub detail: [String; 3],
}

fn parts(p: (&str, &str, &str)) -> [String; 3] {
    [p.0.into(), p.1.into(), p.2.into()]
}

/// How `c` matched the search `query` ([`Book::search`]).
pub fn hit(c: &Contact, query: &str, order: NameOrder) -> Hit {
    let title = c.title(order);
    let words: Vec<&str> = query.split_whitespace().collect();
    let first_number =
        |(l, n): &(Label, String)| [format!("{} · ", l.text()), String::new(), n.clone()];
    let in_name = |start| words.iter().find_map(|w| split_word(&title, w, start));
    let in_company = |start| words.iter().find_map(|w| split_word(&c.company, w, start));
    // a word start in the name, then in the company; then inside a word, the company first (p2-contacts-search:
    // "an" lights Vahan & Co, not Hakobyan)
    let (name, company) = match in_name(true) {
        Some(n) => (Some(n), None),
        None => match in_company(true).or_else(|| in_company(false)) {
            Some(p) => (None, Some(p)),
            None => (in_name(false), None),
        },
    };
    let detail = if name.is_some() {
        None
    } else if let Some(p) = company {
        Some([format!("Company: {}", p.0), p.1.into(), p.2.into()])
    } else {
        let d = number::digits(query);
        c.numbers.iter().find_map(|(l, n)| {
            let at = n.find(d.as_str()).filter(|_| !d.is_empty())?;
            Some([
                format!("{} · {}", l.text(), &n[..at]),
                d.clone(),
                n[at + d.len()..].into(),
            ])
        })
    };
    Hit {
        name: name.map_or_else(|| [title.clone(), String::new(), String::new()], parts),
        detail: detail
            .or_else(|| c.numbers.first().map(first_number))
            .unwrap_or_default(),
    }
}

/// The speed-dial key (2..=9) one of `c`'s numbers is on; `speed` holds keys 2..=9.
pub fn speed_key(speed: &[String], c: &Contact) -> Option<u8> {
    speed
        .iter()
        .position(|s| c.numbers.iter().any(|(_, n)| number::matches(s, n)))
        .map(|i| i as u8 + 2)
}

/// Clear every speed-dial key that calls one of `c`'s numbers; true if one was.
pub fn clear_speed(speed: &mut [String], c: &Contact) -> bool {
    let mut cleared = false;
    for s in speed.iter_mut() {
        if c.numbers.iter().any(|(_, n)| number::matches(s, n)) {
            s.clear();
            cleared = true;
        }
    }
    cleared
}

/// The blocked card's line: what the rule blocks.
pub fn block_text(calls: bool, messages: bool) -> &'static str {
    match (calls, messages) {
        (true, true) => "Calls and messages",
        (true, false) => "Calls",
        _ => "Messages",
    }
}

/// The card's birthday line on `today` (year, month, day): "14 March", with the age when the year is known
/// ("14 March · 36 years").
pub fn birthday_text(b: &Birthday, today: (u16, u8, u8)) -> String {
    let date = Birthday { year: None, ..*b }.text();
    match b.age(today) {
        Some(1) => format!("{date} · 1 year"),
        Some(n) if n > 0 => format!("{date} · {n} years"),
        _ => date,
    }
}

/// The delete query's detail.
pub fn delete_detail(key: Option<u8>) -> String {
    key.map(|k| format!("Its speed dial key {k} is cleared too."))
        .unwrap_or_default()
}

/// The editor saves a contact with a name (or company, nickname) or a number.
pub fn worth_saving(c: &Contact) -> bool {
    let mut c = c.clone();
    c.tidy();
    !(c.first.is_empty()
        && c.last.is_empty()
        && c.company.is_empty()
        && c.nickname.is_empty()
        && c.numbers.is_empty())
}

/// The editor's fields changed from what it opened with (spaces and empty number rows don't count): ✕ and Back ask
/// "Discard changes?" first.
pub fn edited(start: &Contact, now: &Contact) -> bool {
    let (mut a, mut b) = (start.clone(), now.clone());
    a.tidy();
    b.tidy();
    a != b
}

/// The file "Send as vCard" writes in `C:\Data\`: the name without what a file name can't hold, never the full
/// export's `contacts.vcf`.
pub fn vcard_file(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let base = clean.trim().trim_end_matches('.');
    match base {
        "" => String::from("Contact.vcf"),
        b if b.eq_ignore_ascii_case("contacts") => format!("{b} (1).vcf"),
        b => format!("{b}.vcf"),
    }
}

/// "Send as vCard" ▸ Message: the card as text any phone reads (a raw vCard over SMS shows as code): the name, then
/// "label number" per number; at most `max` bytes (whole lines; the argument another app is opened with).
pub fn share_text(c: &Contact, order: NameOrder, max: usize) -> String {
    let mut text = c.title(order);
    for (label, n) in &c.numbers {
        let line = format!("\n{} {}", label.text(), n);
        if text.len() + line.len() > max {
            break;
        }
        text.push_str(&line);
    }
    if text.len() > max {
        let mut n = max;
        while !text.is_char_boundary(n) {
            n -= 1;
        }
        text.truncate(n);
    }
    text
}

/// Add imported contacts, skipping ones the book has (same name and first number); (added, skipped).
pub fn merge(book: &mut Book, found: Vec<Contact>) -> (usize, usize) {
    let (mut added, mut skipped) = (0, 0);
    for c in found {
        if book.has_same(&c) || book.add(c).is_err() {
            skipped += 1;
        } else {
            added += 1;
        }
    }
    (added, skipped)
}

/// Every contact number as [`phone_rules::block::known_key`], sorted, once each (my card is not a caller).
pub fn known_keys(book: &Book) -> Vec<u32> {
    let mut v: Vec<u32> = book
        .contacts
        .iter()
        .flat_map(|c| &c.numbers)
        .filter_map(|(_, n)| phone_rules::block::known_key(n))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The favourites' numbers as [`phone_rules::block::known_key`], sorted, once each: MODEMD lets them ring through Do
/// not disturb (modem-ipc 2.10 `ALERT_POLICY`).
pub fn favourite_keys(book: &Book) -> Vec<u32> {
    let mut v: Vec<u32> = book
        .contacts
        .iter()
        .filter(|c| c.favourite)
        .flat_map(|c| &c.numbers)
        .filter_map(|(_, n)| phone_rules::block::known_key(n))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn person(first: &str, last: &str, company: &str, numbers: &[&str]) -> Contact {
        Contact {
            first: first.into(),
            last: last.into(),
            company: company.into(),
            numbers: numbers
                .iter()
                .map(|n| (Label::Mobile, String::from(*n)))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn share_text_lines() {
        let mut c = person("Ava", "Lindqvist", "", &["+15550142", "+15550143"]);
        c.numbers[1].0 = Label::MobileWork;
        let t = share_text(&c, NameOrder::FirstLast, 256);
        assert_eq!(
            t,
            "Ava Lindqvist\nMobile +15550142\nMobile (work) +15550143"
        );
        // whole lines only
        assert_eq!(
            share_text(&c, NameOrder::FirstLast, 35),
            "Ava Lindqvist\nMobile +15550142"
        );
        assert_eq!(share_text(&c, NameOrder::FirstLast, 3), "Ava");
    }

    #[test]
    fn avatars() {
        assert_eq!(initials("Ava Lindqvist"), "AL");
        assert_eq!(initials("անի պետրոսյան"), "ԱՊ");
        assert_eq!(initials("Мария"), "М");
        assert_eq!(initials("  "), "#");
        assert_eq!(tint(1), tint(9));
        assert_ne!(tint(1), tint(2));
        assert_eq!(desaturate(0x808080), 0x808080);
        let d = desaturate(0xd6409f);
        assert!((d >> 16) < 0xd6 && (d >> 16) > 0x80, "{d:06x}");
    }

    #[test]
    fn hits() {
        assert_eq!(
            split_word("Ani Petrosyan", "an", true),
            Some(("", "An", "i Petrosyan"))
        );
        assert_eq!(
            split_word("Ani Petrosyan", "PE", true),
            Some(("Ani ", "Pe", "trosyan"))
        );
        assert_eq!(split_word("Vahan & Co", "an", true), None);
        assert_eq!(
            split_word("Vahan & Co", "an", false),
            Some(("Vah", "an", " & Co"))
        );
        assert_eq!(
            split_word("Мария Ковалёва", "ков", true),
            Some(("Мария ", "Ков", "алёва"))
        );
        assert_eq!(split_word("Ab", "abc", false), None);
        let o = NameOrder::FirstLast;
        let ani = person("Ani", "Petrosyan", "", &["+37428123456"]);
        assert_eq!(
            hit(&ani, "an", o),
            Hit {
                name: ["".into(), "An".into(), "i Petrosyan".into()],
                detail: ["Mobile · ".into(), "".into(), "+37428123456".into()],
            }
        );
        let aram = person("Aram", "Hakobyan", "Anahit & Co", &["+37491000111"]);
        assert_eq!(hit(&aram, "an", o).detail, ["Company: ", "An", "ahit & Co"]);
        assert_eq!(hit(&aram, "an", o).name[0], "Aram Hakobyan");
        // inside a word: the company before the name (the board's search)
        let aram = person("Aram", "Hakobyan", "Vahan & Co", &["+37491000111"]);
        assert_eq!(hit(&aram, "an", o).detail, ["Company: Vah", "an", " & Co"]);
        assert_eq!(hit(&aram, "an", o).name, ["Aram Hakobyan", "", ""]);
        assert_eq!(
            hit(&aram, "kob", o).name,
            ["Aram Ha", "kob", "yan"].map(String::from)
        );
        assert_eq!(
            hit(&aram, "000", o).detail,
            ["Mobile · +37491", "000", "111"]
        );
        assert_eq!(
            hit(&Contact::default(), "x", o),
            Hit {
                name: ["Unnamed".into(), "".into(), "".into()],
                ..Default::default()
            }
        );
    }

    #[test]
    fn speed_and_delete() {
        let mut speed: Vec<String> = vec!["".into(), "".into(), "091234567".into(), "".into()];
        let c = person("Ani", "", "", &["+37491234567"]);
        assert_eq!(speed_key(&speed, &c), Some(4));
        assert_eq!(speed_key(&speed, &person("X", "", "", &[])), None);
        assert_eq!(
            delete_detail(Some(4)),
            "Its speed dial key 4 is cleared too."
        );
        assert_eq!(delete_detail(None), "");
        assert!(clear_speed(&mut speed, &c));
        assert_eq!(speed_key(&speed, &c), None);
        assert!(!clear_speed(&mut speed, &c));
    }

    #[test]
    fn editor_checks_and_merge() {
        assert!(!worth_saving(&Contact {
            email: "a@b".into(),
            note: "x".into(),
            ..Default::default()
        }));
        assert!(worth_saving(&person(" ", "", "", &["+1 555"])));
        assert!(worth_saving(&person("Ani", "", "", &[])));
        let ava = person("Ava", "Lindqvist", "", &["+1 555 0142"]);
        let mut now = ava.clone();
        now.first.push(' ');
        now.numbers.push((Label::Mobile, String::new()));
        assert!(
            !edited(&ava, &now),
            "a space and an empty row are no change"
        );
        now.numbers[0].0 = Label::Fax;
        assert!(edited(&ava, &now));
        assert!(edited(&ava, &person("Ava", "L", "", &["+1 555 0142"])));
        assert_eq!(vcard_file("Ava Lindqvist"), "Ava Lindqvist.vcf");
        assert_eq!(vcard_file("Անի Պետրոսյան"), "Անի Պետրոսյան.vcf");
        assert_eq!(vcard_file("A/B: C?."), "A_B_ C_.vcf");
        assert_eq!(vcard_file(" \t"), "Contact.vcf");
        assert_eq!(vcard_file("Contacts"), "Contacts (1).vcf");
        let mut b = Book::default();
        b.add(person("Ani", "P", "", &["1"])).unwrap();
        let (a, s) = merge(
            &mut b,
            vec![
                person("Ani", "P", "", &["1"]),
                person("Ani", "P", "", &["2"]),
                Contact::default(),
            ],
        );
        assert_eq!((a, s), (1, 2));
        assert_eq!(b.contacts.len(), 2);
    }

    #[test]
    fn offsets_and_keys() {
        let s = vec![
            Section {
                script: contacts::index::Script::Latin,
                letter: 'A',
                ids: vec![1, 2],
            },
            Section {
                script: contacts::index::Script::Latin,
                letter: 'B',
                ids: vec![3],
            },
            Section {
                script: contacts::index::Script::Other,
                letter: '#',
                ids: vec![4],
            },
        ];
        assert_eq!(tops(&s), [0.0, 146.0, 236.0]);
        assert_eq!(index_room(518.0), 34);
        let marks = contacts::index::side_index(&s, 10);
        assert_eq!(
            index_spans(&marks, &tops(&s)),
            [(f32::MIN, 146.0), (146.0, 236.0), (236.0, f32::MAX)]
        );
        assert_eq!(index_room(10.0), 3);
        let mut b = Book::default();
        b.add(person("A", "", "", &["+37491234567", "091234567"]))
            .unwrap();
        b.add(person("B", "", "", &["+15550142"])).unwrap();
        b.set_my_card(Some(person("Me", "", "", &["+15550199"])));
        let k = known_keys(&b);
        assert_eq!(k.len(), 2);
        assert!(k.windows(2).all(|w| w[0] < w[1]));
        assert!(favourite_keys(&b).is_empty());
        let mut fav = person("C", "", "", &["+15550123", "+1 555 0123"]);
        fav.favourite = true;
        b.add(fav).unwrap();
        assert_eq!(
            favourite_keys(&b),
            [phone_rules::block::known_key("+15550123").unwrap()]
        );
        assert_eq!(block_text(true, true), "Calls and messages");
        assert_eq!(block_text(true, false), "Calls");
        let b = Birthday::new(3, 14, Some(1990)).unwrap();
        assert_eq!(birthday_text(&b, (2026, 11, 26)), "14 March · 36 years");
        assert_eq!(birthday_text(&b, (1991, 3, 14)), "14 March · 1 year");
        assert_eq!(birthday_text(&b, (1990, 12, 1)), "14 March");
        // the clock not set yet (before the year): no age
        assert_eq!(birthday_text(&b, (1980, 1, 1)), "14 March");
        let leap = Birthday::new(2, 29, None).unwrap();
        assert_eq!(birthday_text(&leap, (2026, 11, 26)), "29 February");
    }
}
