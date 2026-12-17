//! The game's message text for the controller in use.
//!
//! The button prompts paint the controller in use over the game's pictures of the Wii Remote's
//! buttons, and the Wii Remote's own picture stands for the spin: "shake [it]" shows the button
//! that spins. A few messages use that picture, or the remote's name, for something else: point
//! it at the screen, tilt it to steer Fluzzard or the Star Ball, another one for a friend, its
//! batteries. Here those messages are given what they should say for a gamepad, the keyboard
//! and mouse, or a headset's controllers: the stick's picture where the stick steers, words for
//! what moves the pointer, a word for the controller where the remote itself was meant.
//!
//! The messages that speak to the second player (the Co-Star Luma's: the pause menu's pages on
//! it, the guide shown as that player joins, a Luma on the Starship) show that player's buttons
//! with the first player's pictures. While there is a second player, they are handed to the game
//! with three other pictures in place of A, B and the remote's own (the shake), which the button
//! prompts paint with what that player plays on (`prompts::Wii::SECOND`), and in the words for
//! that player's kind of controller.
//!
//! Nothing of the game's text is in the program. The messages are found by their files and
//! labels, each checked for the number of remote pictures it should have; what changes in one
//! is given by where it is in the message (the n-th picture, the clause around it, the
//! remote's name, the words of the Nunchuk's stick) and written in our own words, in each of
//! the three languages the game has. The game's text is read from the player's files at start,
//! and the changed messages are only ever held in memory ([`Rewrites`]); the game is handed them
//! as it takes its text (`game/app/src/messages.rs`).

use crate::assets::open_archive;
use crate::gamefiles::GameDir;
use sb4_settings::Prompts;
use std::collections::HashMap;

// ---------------------------------------------------------------------------------------------
// Who the text is for
// ---------------------------------------------------------------------------------------------

/// The kinds of controller other than the Wii's own that the text can differ for. Which pad, and
/// the player's bindings, are left to the pictures, which are painted for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Class {
    Pad,
    Keys,
    Vr,
}

impl Class {
    pub const ALL: [Class; 3] = [Class::Pad, Class::Keys, Class::Vr];

    /// The text for these prompts: None for the game's own.
    pub fn of(prompts: Prompts) -> Option<Class> {
        match prompts {
            Prompts::Wii => None,
            Prompts::KeyboardMouse => Some(Class::Keys),
            Prompts::Gamepad(_) => Some(Class::Pad),
            Prompts::Vr(_) => Some(Class::Vr),
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn name(self) -> &'static str {
        match self {
            Class::Pad => "gamepad",
            Class::Keys => "keyboard",
            Class::Vr => "VR",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    English,
    French,
    Spanish,
}

impl Language {
    /// The language of a folder under `LocalizeData` (`UsEnglish`, `UsFrench`, `UsSpanish`).
    fn of_folder(folder: &str) -> Option<Language> {
        let lower = folder.to_ascii_lowercase();
        [("english", Language::English), ("french", Language::French), ("spanish", Language::Spanish)]
            .into_iter()
            .find(|(name, _)| lower.ends_with(name))
            .map(|(_, language)| language)
    }

    /// What moves the pointer, with its article: the right stick, the mouse, a headset's
    /// controller (pointed at the screen as the remote was).
    fn pointer(self, class: Class) -> &'static str {
        match (self, class) {
            (Language::English, Class::Pad) => "the right stick",
            (Language::English, Class::Keys) => "the mouse",
            (Language::English, Class::Vr) => "the controller",
            (Language::French, Class::Pad) => "le stick droit",
            (Language::French, Class::Keys) => "la souris",
            (Language::French, Class::Vr) => "la manette",
            (Language::Spanish, Class::Pad) => "la palanca derecha",
            (Language::Spanish, Class::Keys) => "el mouse",
            (Language::Spanish, Class::Vr) => "el control",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// What changes
// ---------------------------------------------------------------------------------------------

/// The controllers' names, which the game's text has the same in all three of its languages.
const REMOTE: &str = "Wii Remote";
const NUNCHUK: &str = "Nunchuk";
/// The words before the Nunchuk's name that, with it, name the Nunchuk's stick ("the [stick] of
/// the Nunchuk" is five words in each language).
const STICK_WORDS_BEFORE: usize = 4;

/// One change to a message. Pictures and names are counted from 1, in the message as the game
/// has it. What is put in is a template in the message's language: `{stick}` is the picture of
/// the stick that moves Mario (painted as the player's own), `{cursor}` the pointer's picture,
/// `{pad}` the picture of the controller itself, `{pointer}` the words for what moves the
/// pointer; `[` and `]` put the words between them in the colour the game picks out directions
/// with.
#[derive(Clone, Copy, Debug)]
enum Edit {
    /// The n-th picture of the Wii Remote.
    Picture(usize, &'static str),
    /// The n-th picture of the Wii Remote and the word before it (its article).
    PictureAndWordBefore(usize, &'static str),
    /// The clause around the n-th picture of the Wii Remote, from the punctuation before it to
    /// that after it, and `more` clauses after that one.
    Clause { picture: usize, more: usize, put: &'static str },
    /// The n-th Wii Remote by name; put nothing, it goes with a space beside it.
    Name(usize, &'static str),
    /// The n-th Wii Remote by name and the word before it (its article), as with `Name`.
    NameAndWordBefore(usize, &'static str),
    /// The word before the n-th picture of the Wii Remote (its article), the picture kept; put
    /// nothing, it goes with the space before it.
    WordBeforePicture(usize, &'static str),
    /// The words for the n-th Nunchuk's stick.
    NunchukStick(usize, &'static str),
}

/// What changes in a message in one language: how many pictures of the Wii Remote it has (a
/// message that does not have as many is left as it is), and the edits.
#[derive(Clone, Copy, Debug)]
struct Change {
    pictures: usize,
    edits: &'static [Edit],
}

/// A message, by its archive (under the language's `MessageData`), file and label, and what
/// changes in it in English, French and Spanish.
struct Target {
    archive: &'static str,
    file: &'static str,
    label: &'static str,
    changes: [Change; 3],
}

impl Target {
    fn change(&self, language: Language) -> Change {
        self.changes[language as usize]
    }

    /// Whether it speaks to the second player, whose buttons it shows.
    fn for_second(&self) -> bool {
        SECOND_PLAYER.contains(&(self.file, self.label))
    }
}

/// The messages that tell the second player what to press, by file and label: the pause menu's
/// pages on that player, the guide shown as that player joins, and the Starship Luma's word on
/// what a friend can do ("stop enemies with A, then shake").
const SECOND_PLAYER: [(&str, &str); 7] = [
    ("Layout_P2Manual.msbt", "2PGuidance001"),
    ("Layout_P2Manual.msbt", "2PGuidance002"),
    ("Layout_P2Manual.msbt", "2PGuidance003"),
    ("Layout_P2Manual.msbt", "2PGuidance004"),
    ("Layout_P2Manual.msbt", "2PGuidance005"),
    ("Layout_SupportPlayGuidance.msbt", "SupportPlayGuidance_Text"),
    ("MarioFaceShipZone.msbt", "Tico061"),
];

const fn change(pictures: usize, edits: &'static [Edit]) -> Change {
    Change { pictures, edits }
}

use Edit::{Clause, Name, NameAndWordBefore, NunchukStick, Picture, PictureAndWordBefore, WordBeforePicture};

/// The messages that speak of the Wii Remote in a way the other controllers do not fit. Those
/// of the game's test stages, which are never played, are left out.
const TARGETS: &[Target] = &[
    // Fluzzard (the stick steers it as the remote's tilt did: pushed forward it dives, pulled
    // back it climbs, let go it flies level). The signboard in the Fluzzard race galaxy: turn,
    // then dive.
    Target {
        archive: "ChallengeGliderGalaxy.arc",
        file: "ChallengeGliderGalaxy.msbt",
        label: "SignBoard000",
        changes: [
            change(2, &[Picture(1, "{stick}"), Clause { picture: 2, more: 0, put: "Tilt {stick} [forward] for a nosedive!" }]),
            change(2, &[Picture(1, "{stick}"), Clause { picture: 2, more: 0, put: "Inclinez {stick} [vers l'avant]\npour piquer!" }]),
            change(2, &[Picture(1, "{stick}"), Clause { picture: 2, more: 0, put: "Inclina el {stick}\n[hacia adelante] para bajar en picado." }]),
        ],
    },
    // Fluzzard's lessons in its first galaxy: level, turn, dive, slow down.
    Target {
        archive: "JungleGliderGalaxy.arc",
        file: "JungleGliderGalaxy.msbt",
        label: "GliBirdTutorial_Flow001",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "[Let go] of {stick}!" }]),
            change(1, &[Clause { picture: 1, more: 1, put: "[Lâche] {stick} et vole\nà [plat]!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "¡[Suelta] el {stick}!" }]),
        ],
    },
    Target {
        archive: "JungleGliderGalaxy.arc",
        file: "JungleGliderGalaxy.msbt",
        label: "GliBirdTutorial_Flow003",
        changes: [
            change(1, &[Picture(1, "{stick}")]),
            // With the clause after it, whose pronoun is the remote's gender.
            change(1, &[Clause { picture: 1, more: 1, put: "[incline] {stick} [vers la gauche]!" }]),
            change(1, &[Picture(1, "{stick}")]),
        ],
    },
    Target {
        archive: "JungleGliderGalaxy.arc",
        file: "JungleGliderGalaxy.msbt",
        label: "GliBirdTutorial_Flow005",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "Gently tilt {stick} [forward]\nto dive!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "incline doucement {stick}\n[vers l'avant] pour piquer." }]),
            change(1, &[Clause { picture: 1, more: 0, put: "¡Inclina el {stick}\n[hacia adelante] para bajar\nen picada!" }]),
        ],
    },
    Target {
        archive: "JungleGliderGalaxy.arc",
        file: "JungleGliderGalaxy.msbt",
        label: "GliBirdTutorial_Flow006",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "tilt {stick} [back]!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "incline {stick}\n[vers toi]!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "inclina el {stick} [hacia atrás]!" }]),
        ],
    },
    // On the Starship: a tip for diving with Fluzzard.
    Target {
        archive: "MarioFaceShipZone.arc",
        file: "MarioFaceShipZone.msbt",
        label: "Pichan000_Flow000",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "Tilt {stick} [forward] to dive!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "Incline {stick} [vers l'avant] pour piquer!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "¡Inclina el {stick} [hacia adelante]\npara bajar en picada!" }]),
        ],
    },
    // The Star Ball's lesson (the stick rolls it as the remote's tilt did): hold still, then
    // tilt to roll.
    Target {
        archive: "SceneCommonMessage.arc",
        file: "Tamakoro.msbt",
        label: "TamakoroTutorial_Flow003",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "Now [let go] of {stick},\nlike this." }]),
            change(1, &[Clause { picture: 1, more: 0, put: "[lâchez] {stick}," }]),
            change(1, &[Clause { picture: 1, more: 0, put: "[suelta] el {stick}," }]),
        ],
    },
    Target {
        archive: "SceneCommonMessage.arc",
        file: "Tamakoro.msbt",
        label: "TamakoroTutorial_Flow005",
        changes: [
            change(1, &[Picture(1, "{stick}")]),
            change(1, &[Picture(1, "{stick}")]),
            // The remote's name beside its picture.
            change(1, &[Picture(1, "{stick}"), Name(1, "")]),
        ],
    },
    // The pointer: on the Starship, where a Luma first shows it, and in the castle's courtyard.
    Target {
        archive: "MarioFaceShipZone.arc",
        file: "MarioFaceShipZone.msbt",
        label: "Tico000",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "Move the {cursor} cursor\nwith {pointer}!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "Déplace le curseur {cursor}\navec {pointer}!" }]),
            change(1, &[Clause { picture: 1, more: 0, put: "¡Mueve el cursor {cursor}\ncon {pointer}!" }]),
        ],
    },
    Target {
        archive: "PeachCastle2DZone.arc",
        file: "PeachCastle2DZone.msbt",
        label: "Kinopio004",
        changes: [
            change(1, &[Clause { picture: 1, more: 0, put: "Move the cursor with {pointer} and..." }]),
            change(1, &[Clause { picture: 1, more: 0, put: "Déplace le curseur avec {pointer} et..." }]),
            change(1, &[Clause { picture: 1, more: 0, put: "¡Mueve el cursor con {pointer}!" }]),
        ],
    },
    // The notice shown while the pointer is off the screen.
    Target {
        archive: "LayoutMessage.arc",
        file: "Layout_PointerGuidance.msbt",
        label: "PointerGuidance_Frame1",
        changes: [
            change(1, &[Picture(1, "{pointer}")]),
            change(1, &[Picture(1, "{pointer}")]),
            change(1, &[PictureAndWordBefore(1, "{pointer}")]),
        ],
    },
    // A second player: the pause menu's pages on it, a Luma on the Starship, the Starship's
    // captain. Those of them that speak to that player show that player's buttons (see
    // `SECOND_PLAYER`); the others only change, when at all, for the shake's picture.
    Target {
        archive: "LayoutMessage.arc",
        file: "Layout_P2Manual.msbt",
        label: "2PGuidance001",
        changes: [
            change(1, &[Name(1, "controller"), PictureAndWordBefore(1, "point")]),
            change(0, &[Name(1, "manettes")]),
            change(2, &[Picture(1, "controles"), Picture(2, "control")]),
        ],
    },
    Target { archive: "LayoutMessage.arc", file: "Layout_P2Manual.msbt", label: "2PGuidance002", changes: [change(0, &[]); 3] },
    Target { archive: "LayoutMessage.arc", file: "Layout_P2Manual.msbt", label: "2PGuidance003", changes: [change(0, &[]); 3] },
    // The remote's picture is the shake's.
    Target { archive: "LayoutMessage.arc", file: "Layout_P2Manual.msbt", label: "2PGuidance004", changes: [change(1, &[]); 3] },
    Target { archive: "LayoutMessage.arc", file: "Layout_P2Manual.msbt", label: "2PGuidance005", changes: [change(0, &[]); 3] },
    // The guide shown as the second player joins; the remote's picture is the shake's.
    Target {
        archive: "LayoutMessage.arc",
        file: "Layout_SupportPlayGuidance.msbt",
        label: "SupportPlayGuidance_Text",
        changes: [change(1, &[]); 3],
    },
    Target {
        archive: "MarioFaceShipZone.arc",
        file: "MarioFaceShipZone.msbt",
        label: "Tico061",
        // The second picture is the spin's.
        changes: [change(2, &[Picture(1, "controller")]), change(2, &[Picture(1, "manette")]), change(2, &[Picture(1, "control")])],
    },
    Target {
        archive: "SceneCommonMessage.arc",
        file: "Meister.msbt",
        label: "Meister_10EventTalk_Flow000",
        changes: [change(1, &[Picture(1, "controller")]), change(1, &[Picture(1, "manette")]), change(1, &[Picture(1, "control")])],
    },
    // The captain's warning that the batteries are low, and the picture that goes with it.
    Target {
        archive: "SceneCommonMessage.arc",
        file: "MeisterTalk.msbt",
        label: "Meister_PriorityTalkBatteryEmpty_Flow000",
        changes: [change(1, &[Picture(1, "controller's")]), change(1, &[Picture(1, "ta manette")]), change(1, &[Picture(1, "control")])],
    },
    Target {
        archive: "SceneCommonMessage.arc",
        file: "MeisterTalk.msbt",
        label: "Meister_PriorityTalkBatteryEmpty_Flow001",
        changes: [change(1, &[Picture(1, "{pad}")]), change(1, &[Picture(1, "{pad}")]), change(1, &[Picture(1, "{pad}")])],
    },
    // The notices of a remote that has stopped answering.
    Target {
        archive: "SystemMessage.arc",
        file: "GuideLine.msbt",
        label: "CONT_10",
        changes: [
            change(0, &[Name(1, "controller"), NunchukStick(1, "{stick}")]),
            change(0, &[Name(1, ""), NunchukStick(1, "{stick}")]),
            change(0, &[Name(1, "control"), NunchukStick(1, "{stick}")]),
        ],
    },
    Target {
        archive: "SystemMessage.arc",
        file: "GuideLine.msbt",
        label: "CONT_10_2",
        changes: [
            change(0, &[Name(1, "controller"), NunchukStick(1, "{stick}")]),
            change(0, &[Name(1, ""), NunchukStick(1, "{stick}")]),
            change(0, &[Name(1, "control"), NunchukStick(1, "{stick}")]),
        ],
    },
    // Rock Mario: shake, beside the remote's name. English shakes the picture without an
    // article, as everywhere else in the game; Spanish keeps its article, as it does elsewhere.
    Target {
        archive: "SystemMessage.arc",
        file: "InformationMessage.msbt",
        label: "InformationObserverRock",
        changes: [
            change(1, &[Name(1, ""), WordBeforePicture(1, "")]),
            change(1, &[NameAndWordBefore(1, "")]),
            change(1, &[Name(1, "")]),
        ],
    },
];

// ---------------------------------------------------------------------------------------------
// Text as the game has it
// ---------------------------------------------------------------------------------------------

/// A control code's first unit, and that of the end of a region (two units follow it).
const CODE: u16 = 0x0E;
const REGION_END: u16 = 0x0F;
const NEWLINE: u16 = 0x0A;
const SPACE: u16 = 0x20;
/// The picture font's code group, and the pictures used here: the Wii Remote, the Nunchuk
/// (painted as the controller itself), the pointer and the Nunchuk's stick (painted as the stick
/// that moves Mario).
const PICTURES: u16 = 3;
const REMOTE_PICTURE: u16 = 3;
const PAD_PICTURE: u16 = 4;
const CURSOR_PICTURE: u16 = 10;
const STICK_PICTURE: u16 = 15;
/// The colour code (group 0, type 3), the colour the game picks out directions with in its
/// lessons, and the code's "back to the text's own colour".
const COLOUR: (u16, u16) = (0, 3);
const EMPHASIS: u16 = 0x0003;
const OWN_COLOUR: u16 = 0xFFFF;
/// The page break (group 1, type 1): the next box of text.
const PAGE: (u16, u16) = (1, 1);
/// The player's name (group 5), about as wide as five letters.
const NAME_GROUP: u16 = 5;

/// A letter or a whole control code.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Char(u16),
    Code(Vec<u16>),
}

impl Piece {
    fn picture(number: u16) -> Piece {
        Piece::Code(vec![CODE, PICTURES, number, 2, number])
    }

    fn colour(colour: u16) -> Piece {
        Piece::Code(vec![CODE, COLOUR.0, COLOUR.1, 2, colour])
    }

    /// Group and type of a control code.
    fn code(&self) -> Option<(u16, u16)> {
        match self {
            Piece::Code(units) if units.first() == Some(&CODE) => Some((*units.get(1)?, *units.get(2)?)),
            _ => None,
        }
    }

    fn is_remote(&self) -> bool {
        matches!(self, Piece::Code(units) if units[..] == [CODE, PICTURES, REMOTE_PICTURE, 2, REMOTE_PICTURE])
    }

    fn colour_of(&self) -> Option<u16> {
        match self {
            Piece::Code(units) if self.code() == Some(COLOUR) => units.get(4).copied(),
            _ => None,
        }
    }

    fn is_page(&self) -> bool {
        self.code() == Some(PAGE)
    }

    fn is(&self, c: char) -> bool {
        *self == Piece::Char(c as u16)
    }

    fn is_space(&self) -> bool {
        matches!(self, Piece::Char(SPACE | NEWLINE))
    }

    /// How wide it is drawn, in letters: a picture is about two, the player's name five.
    fn width(&self) -> usize {
        match self {
            Piece::Char(_) => 1,
            Piece::Code(_) => match self.code() {
                Some((PICTURES, _)) => 2,
                Some((NAME_GROUP, _)) => 5,
                _ => 0,
            },
        }
    }
}

fn pieces(units: &[u16]) -> Option<Vec<Piece>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < units.len() {
        let count = match units[i] {
            CODE => 4 + (*units.get(i + 3)? as usize).div_ceil(2),
            REGION_END => 3,
            _ => 1,
        };
        let piece = units.get(i..i + count)?;
        out.push(if count == 1 { Piece::Char(piece[0]) } else { Piece::Code(piece.to_vec()) });
        i += count;
    }
    Some(out)
}

fn units(pieces: &[Piece]) -> Vec<u16> {
    let mut out = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Char(c) => out.push(*c),
            Piece::Code(units) => out.extend_from_slice(units),
        }
    }
    out
}

/// Punctuation that ends a clause (and a sentence).
fn ends_clause(piece: &Piece) -> bool {
    ['.', '!', '?', ',', ';', ':', '…'].iter().any(|&c| piece.is(c))
}

/// The pieces of `text` that spell `word` at `at`, ignoring nothing.
fn spells(text: &[Piece], at: usize, word: &str) -> bool {
    let word: Vec<u16> = word.encode_utf16().collect();
    text.get(at..at + word.len()).is_some_and(|p| p.iter().zip(&word).all(|(p, &c)| *p == Piece::Char(c)))
}

// ---------------------------------------------------------------------------------------------
// Making the changes
// ---------------------------------------------------------------------------------------------

/// The n-th remote picture's place.
fn nth_picture(text: &[Piece], n: usize) -> Option<usize> {
    text.iter().enumerate().filter(|(_, p)| p.is_remote()).map(|(i, _)| i).nth(n.checked_sub(1)?)
}

/// The n-th place `word` is spelled.
fn nth_word(text: &[Piece], word: &str, n: usize) -> Option<usize> {
    (0..text.len()).filter(|&i| spells(text, i, word)).nth(n.checked_sub(1)?)
}

/// Where the word before `at` starts, past the spaces and codes between; none across a page
/// break.
fn word_before(text: &[Piece], at: usize) -> Option<usize> {
    let mut i = at;
    while i > 0 && (text[i - 1].is_space() || matches!(text[i - 1], Piece::Code(_))) && !text[i - 1].is_page() {
        i -= 1;
    }
    let end = i;
    while i > 0 && matches!(text[i - 1], Piece::Char(_)) && !text[i - 1].is_space() {
        i -= 1;
    }
    (i < end).then_some(i)
}

/// The clause around `at`: from after the punctuation (or page break) before it and the spaces
/// after that, to the end of the punctuation after it; with `more`, that many clauses further.
fn clause(text: &[Piece], at: usize, more: usize) -> Option<(usize, usize)> {
    let mut start = at;
    while start > 0 && !ends_clause(&text[start - 1]) && !text[start - 1].is_page() {
        start -= 1;
    }
    while start < at && text[start].is_space() {
        start += 1;
    }
    let mut end = at;
    for _ in 0..=more {
        while end < text.len() && text[end].is_space() {
            end += 1;
        }
        while end < text.len() && !ends_clause(&text[end]) {
            if text[end].is_page() {
                return None;
            }
            end += 1;
        }
        if end == text.len() {
            return None;
        }
        while end < text.len() && ends_clause(&text[end]) {
            end += 1;
        }
    }
    Some((start, end))
}

/// The colour in effect after `pieces`: the last colour code's, None if there is none.
fn colour_after(pieces: &[Piece]) -> Option<u16> {
    pieces.iter().rev().find_map(Piece::colour_of)
}

/// A template's pieces. `before` is the colour in effect where it goes, which a `]` goes back to.
fn template(put: &str, language: Language, class: Class, before: Option<u16>) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut rest = put;
    while let Some(c) = rest.chars().next() {
        let marker = ["{stick}", "{cursor}", "{pad}", "{pointer}"].into_iter().find(|m| rest.starts_with(m));
        match marker {
            Some(m) => {
                match m {
                    "{stick}" => out.push(Piece::picture(STICK_PICTURE)),
                    "{cursor}" => out.push(Piece::picture(CURSOR_PICTURE)),
                    "{pad}" => out.push(Piece::picture(PAD_PICTURE)),
                    _ => out.extend(language.pointer(class).encode_utf16().map(Piece::Char)),
                }
                rest = &rest[m.len()..];
            }
            None => {
                match c {
                    '[' => out.push(Piece::colour(EMPHASIS)),
                    ']' => out.push(Piece::colour(before.unwrap_or(OWN_COLOUR))),
                    c => {
                        let mut buf = [0u16; 2];
                        out.extend(c.encode_utf16(&mut buf).iter().map(|&u| Piece::Char(u)));
                    }
                }
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// The game's pictures of the first player's A and B, which the second player's messages use
/// too.
const A_PICTURE: u16 = 0;
const B_PICTURE: u16 = 1;

/// A text for the second player: its A, B and the remote's own picture (the shake) in the
/// pictures the prompts paint with that player's buttons.
fn for_second(text: Vec<Piece>) -> Vec<Piece> {
    use crate::prompts::Wii;
    text.into_iter()
        .map(|piece| match piece.code() {
            Some((PICTURES, A_PICTURE)) => Piece::picture(Wii::SecondA.number()),
            Some((PICTURES, B_PICTURE)) => Piece::picture(Wii::SecondB.number()),
            _ if piece.is_remote() => Piece::picture(Wii::SecondShake.number()),
            _ => piece,
        })
        .collect()
}

/// The text `original` says for `class` in `language` after `change`; None if the message is
/// not as the change expects.
fn rewrite(original: &[Piece], change: Change, language: Language, class: Class) -> Result<Vec<Piece>, &'static str> {
    let pictures = original.iter().filter(|p| p.is_remote()).count();
    if pictures != change.pictures {
        return Err("not the number of remote pictures expected");
    }
    // Every edit's span in the message as the game has it, then all made from the last back.
    let mut spans: Vec<(usize, usize, Vec<Piece>)> = Vec::new();
    for &edit in change.edits {
        let (start, end, put) = match edit {
            Edit::Picture(n, put) => {
                let at = nth_picture(original, n).ok_or("a picture is missing")?;
                (at, at + 1, put)
            }
            Edit::PictureAndWordBefore(n, put) => {
                let at = nth_picture(original, n).ok_or("a picture is missing")?;
                (word_before(original, at).ok_or("no word before a picture")?, at + 1, put)
            }
            Edit::WordBeforePicture(n, put) => {
                let at = nth_picture(original, n).ok_or("a picture is missing")?;
                let start = word_before(original, at).ok_or("no word before a picture")?;
                let mut end = start;
                while matches!(original[end], Piece::Char(_)) && !original[end].is_space() {
                    end += 1;
                }
                if put.is_empty() && start > 0 && original[start - 1].is(' ') {
                    (start - 1, end, put)
                } else {
                    (start, end, put)
                }
            }
            Edit::Clause { picture, more, put } => {
                let at = nth_picture(original, picture).ok_or("a picture is missing")?;
                let (start, end) = clause(original, at, more).ok_or("a clause does not end")?;
                (start, end, put)
            }
            Edit::Name(n, put) | Edit::NameAndWordBefore(n, put) => {
                let mut at = nth_word(original, REMOTE, n).ok_or("the remote's name is missing")?;
                let end = at + REMOTE.encode_utf16().count();
                if matches!(edit, Edit::NameAndWordBefore(..)) {
                    at = word_before(original, at).ok_or("no word before the remote's name")?;
                }
                if put.is_empty() {
                    // With a space beside it: the one after, or else the one before.
                    if original.get(end).is_some_and(|p| p.is(' ')) {
                        (at, end + 1, put)
                    } else if at > 0 && original[at - 1].is(' ') {
                        (at - 1, end, put)
                    } else {
                        (at, end, put)
                    }
                } else {
                    (at, end, put)
                }
            }
            Edit::NunchukStick(n, put) => {
                let at = nth_word(original, NUNCHUK, n).ok_or("the Nunchuk's name is missing")?;
                let mut start = at;
                for _ in 0..STICK_WORDS_BEFORE {
                    start = word_before(original, start).ok_or("too few words before the Nunchuk's name")?;
                }
                (start, at + NUNCHUK.encode_utf16().count(), put)
            }
        };
        let before = colour_after(&original[..start]);
        let mut pieces = template(put, language, class, before);
        // What follows keeps the colour it had.
        if let Some(colour) = colour_after(&original[start..end]) {
            pieces.push(Piece::colour(colour));
        }
        spans.push((start, end, pieces));
    }
    spans.sort_by_key(|s| s.0);
    if spans.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("two changes overlap");
    }
    let mut out = original.to_vec();
    for (start, end, pieces) in spans.into_iter().rev() {
        out.splice(start..end, pieces);
    }
    Ok(wrap(original, out))
}

/// The lines of a text, as ranges of pieces between line breaks and page breaks.
fn lines(text: &[Piece]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, p) in text.iter().enumerate() {
        if p.is(char::from(NEWLINE as u8)) || p.is_page() {
            out.push((start, i));
            start = i + 1;
        }
    }
    out.push((start, text.len()));
    out
}

fn width(pieces: &[Piece]) -> usize {
    pieces.iter().map(Piece::width).sum()
}

/// The most lines a page may be given: the game's talk balloons take four, and French has many
/// pages of four.
const MOST_LINES: usize = 4;

/// How many lines each page of a text has.
fn page_lines(text: &[Piece]) -> Vec<usize> {
    text.split(Piece::is_page).map(|page| lines(page).len()).collect()
}

/// `changed` with its lines kept as wide as the widest of `original`'s at most: a line that is
/// wider has its last words moved to the start of the next line of its page, or to a new line.
/// A message of one line is left as it is (the game's own boxes of one line are sized to fit),
/// and so is one where a page would get more than [`MOST_LINES`] lines (and more than it had):
/// wider lines are better than a box that runs over.
fn wrap(original: &[Piece], changed: Vec<Piece>) -> Vec<Piece> {
    let wrapped = wrap_lines(original, changed.clone());
    let (before, after) = (page_lines(original), page_lines(&wrapped));
    let too_many = before.len() != after.len() || after.iter().zip(&before).any(|(&a, &b)| a > b.max(MOST_LINES));
    if too_many { changed } else { wrapped }
}

fn wrap_lines(original: &[Piece], mut changed: Vec<Piece>) -> Vec<Piece> {
    let original_lines = lines(original);
    if original_lines.len() < 2 {
        return changed;
    }
    let most = original_lines.iter().map(|&(s, e)| width(&original[s..e])).max().unwrap_or(0);
    let mut line = 0;
    loop {
        let all = lines(&changed);
        let Some(&(start, end)) = all.get(line) else { break };
        if width(&changed[start..end]) <= most {
            line += 1;
            continue;
        }
        // The last space before which the line fits.
        let mut fits = None;
        let mut w = 0;
        for i in start..end {
            if changed[i].is(' ') && w <= most {
                fits = Some(i);
            }
            w += changed[i].width();
        }
        let Some(space) = fits.filter(|&s| s > start) else {
            line += 1;
            continue;
        };
        // Onto the next line of the page if there is one, else a line of their own.
        if changed.get(end).is_some_and(|p| p.is(char::from(NEWLINE as u8))) {
            changed[end] = Piece::Char(SPACE);
        }
        changed[space] = Piece::Char(NEWLINE);
        line += 1;
    }
    changed
}

// ---------------------------------------------------------------------------------------------
// The player's messages
// ---------------------------------------------------------------------------------------------

/// One message that changes: what the game has, and what it says for each kind of controller
/// (None where that is the same); for one that speaks to the second player, also what it says
/// to that player on each kind.
struct Rewritten {
    language: String,
    place: String,
    original: Vec<u16>,
    variants: [Option<Vec<u16>>; 3],
    second: Option<[Option<Vec<u16>>; 3]>,
}

/// The messages that change, read from the player's files: what the game has, to know them by
/// when it takes them, and what they say for each kind of controller.
#[derive(Default)]
pub struct Rewrites {
    texts: Vec<Rewritten>,
    by_hash: HashMap<u64, Vec<usize>>,
    longest: usize,
    skipped: Vec<String>,
}

/// A hash of a text's units (FNV-1a), to know it by quickly.
fn hash(units: &[u16]) -> u64 {
    units.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &u| (h ^ u as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

impl Rewrites {
    /// Reads the messages from each language's message files in the game folder.
    pub fn read(game: &GameDir) -> Rewrites {
        let mut out = Rewrites::default();
        for folder in game.folders_in("LocalizeData") {
            let Some(language) = Language::of_folder(&folder) else { continue };
            let mut archives: HashMap<&str, Option<crate::formats::archive::Archive>> = HashMap::new();
            for target in TARGETS {
                let place = format!("{folder}/{}/{} {}", target.archive, target.file, target.label);
                let archive = archives
                    .entry(target.archive)
                    .or_insert_with(|| open_archive(game, &format!("LocalizeData/{folder}/MessageData/{}", target.archive)));
                let found = archive.as_ref().and_then(|a| {
                    let file = a.find_suffix(&format!("/{}", target.file)).or_else(|| a.find_suffix(target.file))?;
                    let messages = crate::formats::msbt::decode_units(a.bytes(file))?;
                    messages.into_iter().find(|(label, _)| label == target.label).map(|(_, units)| units)
                });
                let Some(original) = found else {
                    out.skipped.push(format!("{place}: not found"));
                    continue;
                };
                out.add(&folder, place, original, target.change(language), language, target.for_second());
            }
        }
        out
    }

    fn add(&mut self, language_folder: &str, place: String, original: Vec<u16>, change: Change, language: Language, second: bool) {
        let Some(pieces) = pieces(&original) else {
            self.skipped.push(format!("{place}: its codes are cut short"));
            return;
        };
        let mut variants: [Option<Vec<u16>>; 3] = [None, None, None];
        let mut seconds: [Option<Vec<u16>>; 3] = [None, None, None];
        for class in Class::ALL {
            match rewrite(&pieces, change, language, class) {
                Ok(changed) => {
                    if second {
                        let theirs = units(&for_second(changed.clone()));
                        if theirs != original {
                            seconds[class.index()] = Some(theirs);
                        }
                    }
                    let changed = units(&changed);
                    if changed != original {
                        variants[class.index()] = Some(changed);
                    }
                }
                Err(why) => {
                    self.skipped.push(format!("{place}: {why}"));
                    return;
                }
            }
        }
        if variants.iter().chain(&seconds).all(Option::is_none) {
            return;
        }
        let index = self.texts.len();
        self.by_hash.entry(hash(&original)).or_default().push(index);
        self.longest = self.longest.max(original.len());
        let second = second.then_some(seconds);
        self.texts.push(Rewritten { language: language_folder.to_string(), place, original, variants, second });
    }

    /// How many messages change.
    pub fn len(&self) -> usize {
        self.texts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }

    /// The messages left as they are, and why: not in the player's files, or not as expected.
    pub fn skipped(&self) -> &[String] {
        &self.skipped
    }

    /// The most units a message that changes has: a longer text is none of them.
    pub fn longest(&self) -> usize {
        self.longest
    }

    /// Which of the messages that change `text` is (its units up to the terminator).
    pub fn find(&self, text: &[u16]) -> Option<usize> {
        self.by_hash.get(&hash(text))?.iter().copied().find(|&i| self.texts[i].original == text)
    }

    /// What message `index` says for `class`: None where that is what the game has.
    pub fn variant(&self, index: usize, class: Class) -> Option<&[u16]> {
        self.texts.get(index)?.variants[class.index()].as_deref()
    }

    /// Whether message `index` speaks to the second player: while there is one, it is that
    /// player's text ([`Rewrites::second_variant`]) that is shown.
    pub fn for_second(&self, index: usize) -> bool {
        self.texts.get(index).is_some_and(|t| t.second.is_some())
    }

    /// What message `index`, which speaks to the second player, says to that player on `class`
    /// (with that player's pictures): None where that is what the game has.
    pub fn second_variant(&self, index: usize, class: Class) -> Option<&[u16]> {
        self.texts.get(index)?.second.as_ref()?[class.index()].as_deref()
    }

    /// Every message that changes, as the game has it and for each kind of controller, with its
    /// codes written out (a development aid; it holds the game's text).
    pub fn dump(&self) -> String {
        let show = |units: &[u16]| -> String {
            let Some(pieces) = pieces(units) else { return String::from("(cut short)") };
            pieces
                .iter()
                .map(|p| match p {
                    Piece::Char(NEWLINE) => "\n        ".to_string(),
                    Piece::Char(c) => String::from_utf16_lossy(&[*c]),
                    Piece::Code(u) => format!("{{{}}}", u.iter().skip(1).map(|x| format!("{x:x}")).collect::<Vec<_>>().join(".")),
                })
                .collect()
        };
        let mut out = String::new();
        for text in &self.texts {
            out += &format!("{} ({})\n  wii:  {}\n", text.place, text.language, show(&text.original));
            for class in Class::ALL {
                let shown = text.variants[class.index()].as_deref().map_or_else(|| "(the same)".to_string(), show);
                out += &format!("  {:<5} {}\n", format!("{}:", class.name()), shown);
            }
            for class in Class::ALL.into_iter().filter(|_| text.second.is_some()) {
                let theirs = text.second.as_ref().and_then(|s| s[class.index()].as_deref());
                let shown = theirs.map_or_else(|| "(the same)".to_string(), show);
                out += &format!("  {:<12} {}\n", format!("2P {}:", class.name()), shown);
            }
        }
        for skipped in &self.skipped {
            out += &format!("left as it is: {skipped}\n");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A text from a string where `@` is the remote's picture, `%` the page break, `<` a colour
    /// code for colour 1 and `>` one back to the text's own colour.
    fn text(s: &str) -> Vec<Piece> {
        s.chars()
            .flat_map(|c| match c {
                '@' => vec![Piece::picture(REMOTE_PICTURE)],
                '%' => vec![Piece::Code(vec![CODE, PAGE.0, PAGE.1, 0])],
                '<' => vec![Piece::colour(1)],
                '>' => vec![Piece::colour(OWN_COLOUR)],
                c => {
                    let mut buf = [0u16; 2];
                    c.encode_utf16(&mut buf).iter().map(|&u| Piece::Char(u)).collect()
                }
            })
            .collect()
    }

    /// The same written back, with `S` for the stick's picture, `C` the cursor's, `P` the pad's,
    /// `{n}` any other colour and `%` a page break.
    fn show(pieces: &[Piece]) -> String {
        pieces
            .iter()
            .map(|p| match p {
                Piece::Char(c) => String::from_utf16_lossy(&[*c]),
                p if p.is_remote() => "@".into(),
                p if *p == Piece::picture(STICK_PICTURE) => "S".into(),
                p if *p == Piece::picture(CURSOR_PICTURE) => "C".into(),
                p if *p == Piece::picture(PAD_PICTURE) => "P".into(),
                p if p.is_page() => "%".into(),
                p if p.colour_of() == Some(1) => "<".into(),
                p if p.colour_of() == Some(OWN_COLOUR) => ">".into(),
                p => format!("{{{}}}", p.colour_of().unwrap_or(0xDEAD)),
            })
            .collect()
    }

    fn apply(s: &str, change: Change, class: Class) -> Result<String, &'static str> {
        rewrite(&text(s), change, Language::English, class).map(|p| show(&p))
    }

    #[test]
    fn the_second_players_messages_show_that_players_pictures() {
        use crate::prompts::Wii;
        // "Press A, shoot with B, shake the remote", and a remote by name before it all.
        let mut pieces = text("With another @, press ");
        pieces.push(Piece::picture(A_PICTURE));
        pieces.extend(text(", shoot with "));
        pieces.push(Piece::picture(B_PICTURE));
        pieces.extend(text(", shake @."));
        let original = units(&pieces);
        let edits: &'static [Edit] = &[Picture(1, "controller")];
        let mut rewrites = Rewrites::default();
        rewrites.add("UsEnglish", "for two".into(), original.clone(), change(2, edits), Language::English, true);
        rewrites.add("UsEnglish", "for one".into(), original.clone(), change(2, edits), Language::English, false);
        assert_eq!(rewrites.len(), 2);
        let second = rewrites.find(&original).unwrap();
        assert!(rewrites.for_second(second) && !rewrites.for_second(1));
        let picture = |n: u16| Piece::picture(n);
        for class in Class::ALL {
            let theirs = pieces_of(rewrites.second_variant(second, class).unwrap());
            // The edit made, then A, B and the shake in the second player's pictures.
            assert!(show(&theirs).starts_with("With another controller, press "), "{}", show(&theirs));
            assert!(theirs.contains(&picture(Wii::SecondA.number())));
            assert!(theirs.contains(&picture(Wii::SecondB.number())));
            assert!(theirs.contains(&picture(Wii::SecondShake.number())));
            assert!(!theirs.iter().any(|p| p.is_remote() || *p == picture(A_PICTURE) || *p == picture(B_PICTURE)));
            // For the first player (no second player there): the first player's pictures.
            let first = pieces_of(rewrites.variant(second, class).unwrap());
            assert!(first.contains(&picture(A_PICTURE)) && first.iter().filter(|p| p.is_remote()).count() == 1);
            assert_eq!(rewrites.second_variant(1, class), None);
        }
        // One with nothing to change for the first player still changes for the second.
        let mut only_buttons = text("Press ");
        only_buttons.push(Piece::picture(A_PICTURE));
        let mut rewrites = Rewrites::default();
        rewrites.add("UsEnglish", "button".into(), units(&only_buttons), change(0, &[]), Language::English, true);
        assert_eq!(rewrites.len(), 1);
        assert_eq!(rewrites.variant(0, Class::Pad), None);
        assert_eq!(pieces_of(rewrites.second_variant(0, Class::Pad).unwrap()).last(), Some(&picture(Wii::SecondA.number())));
    }

    fn pieces_of(units: &[u16]) -> Vec<Piece> {
        pieces(units).unwrap()
    }

    #[test]
    fn a_picture_becomes_another_picture_or_words() {
        let edits: &'static [Edit] = &[Picture(2, "{stick}")];
        assert_eq!(apply("Wave @ high, then swing @ low!", change(2, edits), Class::Pad).unwrap(), "Wave @ high, then swing S low!");
        let words: &'static [Edit] = &[Picture(1, "{pointer}")];
        assert_eq!(apply("Look up with @.", change(1, words), Class::Pad).unwrap(), "Look up with the right stick.");
        assert_eq!(apply("Look up with @.", change(1, words), Class::Keys).unwrap(), "Look up with the mouse.");
        assert_eq!(apply("Look up with @.", change(1, words), Class::Vr).unwrap(), "Look up with the controller.");
        // The article goes too where asked.
        let article: &'static [Edit] = &[PictureAndWordBefore(1, "{pointer}")];
        assert_eq!(apply("Look up with the @.", change(1, article), Class::Keys).unwrap(), "Look up with the mouse.");
        // Never the last word of the page before.
        assert!(apply("Look up!%@ there.", change(1, article), Class::Keys).is_err());
    }

    #[test]
    fn a_message_not_as_expected_is_left_alone() {
        let edits: &'static [Edit] = &[Picture(1, "{stick}")];
        assert!(apply("No pictures here.", change(1, edits), Class::Pad).is_err());
        assert!(apply("Two @ and @.", change(1, edits), Class::Pad).is_err());
        assert!(apply("A Wii Remot.", change(0, &[Name(1, "x")]), Class::Pad).is_err());
        // Two edits over the same words.
        let overlapping: &'static [Edit] = &[Picture(1, "x"), Clause { picture: 1, more: 0, put: "y" }];
        assert_eq!(apply("Hop @ now!", change(1, overlapping), Class::Pad), Err("two changes overlap"));
    }

    #[test]
    fn a_clause_is_replaced_from_the_punctuation_before_it_to_that_after() {
        let edits: &'static [Edit] = &[Clause { picture: 1, more: 0, put: "Tilt {stick} [up]!" }];
        // From the start, after a sentence, after a comma, after a page break.
        assert_eq!(apply("Raise @ high! Then go.", change(1, edits), Class::Pad).unwrap(), "Tilt S {3}up>! Then go.");
        assert_eq!(apply("Now! Raise @ high!? Go.", change(1, edits), Class::Pad).unwrap(), "Now! Tilt S {3}up>! Go.");
        assert_eq!(apply("So, raise @ high, then go.", change(1, edits), Class::Pad).unwrap(), "So, Tilt S {3}up>! then go.");
        assert_eq!(apply("Hello%\nRaise @ high...", change(1, edits), Class::Pad).unwrap(), "Hello%\nTilt S {3}up>!");
        // A further clause with it.
        let two: &'static [Edit] = &[Clause { picture: 1, more: 1, put: "Drop {stick}!" }];
        assert_eq!(apply("Hold @ up! Hold it there! Up!", change(1, two), Class::Pad).unwrap(), "Drop S! Up!");
        // A clause that runs to the end of the text without punctuation is not taken.
        assert!(apply("Raise @ high", change(1, edits), Class::Pad).is_err());
    }

    #[test]
    fn colours_go_on_as_they_were_around_a_change() {
        let edits: &'static [Edit] = &[Clause { picture: 1, more: 0, put: "Tilt {stick} [up]!" }];
        // The clause ends in colour 1: what follows stays in it.
        assert_eq!(apply("Raise @ <high! More.>", change(1, edits), Class::Pad).unwrap(), "Tilt S {3}up>!< More.>");
        // Begun in colour 1: the emphasis goes back to it.
        assert_eq!(apply("<Now, raise @ high!", change(1, edits), Class::Pad).unwrap(), "<Now, Tilt S {3}up<!");
    }

    #[test]
    fn the_remotes_name_is_replaced_or_taken_out_with_a_space() {
        let named: &'static [Edit] = &[Name(1, "controller")];
        assert_eq!(apply("Two Wii Remotes, two players.", change(0, named), Class::Pad).unwrap(), "Two controllers, two players.");
        let gone: &'static [Edit] = &[Name(1, "")];
        assert_eq!(apply("Shake the @ Wii Remote to go.", change(1, gone), Class::Pad).unwrap(), "Shake the @ to go.");
        assert_eq!(apply("Shake the\nWii Remote @ to go.", change(1, gone), Class::Pad).unwrap(), "Shake the\n@ to go.");
        assert_eq!(apply("Shake the Wii Remote.", change(0, gone), Class::Pad).unwrap(), "Shake the.");
        let with_article: &'static [Edit] = &[NameAndWordBefore(1, "")];
        assert_eq!(apply("Shake <the Wii Remote >@ now.", change(1, with_article), Class::Pad).unwrap(), "Shake <>@ now.");
        let no_article: &'static [Edit] = &[Name(1, ""), WordBeforePicture(1, "")];
        assert_eq!(apply("<Shake the> @ <Wii Remote >to go.", change(1, no_article), Class::Pad).unwrap(), "<Shake> @ <>to go.");
        assert!(apply("@ Wii Remote to go.", change(1, no_article), Class::Pad).is_err());
    }

    #[test]
    fn the_nunchuks_stick_is_its_name_and_the_four_words_before() {
        let edits: &'static [Edit] = &[NunchukStick(1, "{stick}")];
        assert_eq!(apply("Do not touch the Round Knob of\nthe Nunchuk now.", change(0, edits), Class::Pad).unwrap(), "Do not touch the S now.");
        assert!(apply("A Nunchuk.", change(0, edits), Class::Pad).is_err());
    }

    #[test]
    fn lines_made_wider_than_the_widest_go_on_the_next_line() {
        let edits: &'static [Edit] = &[Picture(1, "controller")];
        // The widest line is 18 wide (a picture is two): the second is made 26 wide, so its
        // last words go to the next line, which grows to take them.
        let changed = apply("A friend with\nan @ can come in!\nGo on.", change(1, edits), Class::Pad).unwrap();
        assert_eq!(changed, "A friend with\nan controller can\ncome in! Go on.");
        // The last line of a page gets a new line after it; the next page is not touched.
        let changed = apply("Hey there you\nor @ with others!%\nHey.", change(1, edits), Class::Pad).unwrap();
        assert_eq!(changed, "Hey there you\nor controller with\nothers!%\nHey.");
        // A page is not made longer than four lines: the line is left wider instead.
        let four = "A friend with\nan @ can come\nin here and\nplay with you!";
        assert_eq!(apply(four, change(1, edits), Class::Pad).unwrap(), "A friend with\nan controller can come\nin here and\nplay with you!");
        // A message of one line is never broken.
        assert_eq!(apply("Point @ there.", change(1, edits), Class::Pad).unwrap(), "Point controller there.");
    }

    #[test]
    fn templates_have_pictures_colours_and_the_words_for_the_pointer() {
        let t = template("[Move] {cursor} with {pointer}, {pad}{stick}", Language::French, Class::Keys, Some(1));
        assert_eq!(show(&t), "{3}Move< C with la souris, PS");
        let t = template("ñ", Language::Spanish, Class::Vr, None);
        assert_eq!(t, vec![Piece::Char('ñ' as u16)]);
    }

    #[test]
    fn the_second_players_messages_are_all_targets() {
        for (file, label) in SECOND_PLAYER {
            assert!(TARGETS.iter().any(|t| t.file == file && t.label == label), "{file} {label}");
        }
    }

    #[test]
    fn every_target_has_a_change_that_makes_sense_in_each_language() {
        for target in TARGETS {
            for language in [Language::English, Language::French, Language::Spanish] {
                let change = target.change(language);
                // One with no edits changes only for the second player, and so speaks to that player.
                assert!(!change.edits.is_empty() || target.for_second(), "{} {:?}", target.label, language);
                for edit in change.edits {
                    let picture = match *edit {
                        Picture(n, _) | PictureAndWordBefore(n, _) | WordBeforePicture(n, _) | Clause { picture: n, .. } => Some(n),
                        Name(..) | NameAndWordBefore(..) | NunchukStick(..) => None,
                    };
                    if let Some(n) = picture {
                        assert!(n >= 1 && n <= change.pictures, "{} {:?}: picture {n} of {}", target.label, language, change.pictures);
                    }
                }
            }
        }
    }

    #[test]
    fn the_players_messages_are_read_and_known_by_their_text() {
        use crate::formats::encode::rarc_build;
        use crate::formats::msbt::tests::build_units;
        let root = std::env::temp_dir().join(format!("sb4-look-messages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let put = |rel: &str, bytes: Vec<u8>| {
            let path = root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        };
        let mut boot = vec![0u8; 0x60];
        boot[..6].copy_from_slice(sb4_settings::GAME_ID.as_bytes());
        put("sys/boot.bin", boot);
        put("sys/main.dol", b"x".to_vec());
        for folder in ["LayoutData", "ObjectData"] {
            std::fs::create_dir_all(root.join("files").join(folder)).unwrap();
        }
        // The off-screen notice, made up: one picture, in English and in Spanish; and one with
        // a picture too many, which is left alone.
        let notice = units(&text("Aim at it with @."));
        let notice_es = units(&text("Apunta con el @."));
        let wrong = units(&text("Rock @ and @!"));
        for (folder, notice) in [("UsEnglish", &notice), ("UsSpanish", &notice_es)] {
            let layout = build_units(&[("PointerGuidance_Frame0", vec![0x41]), ("PointerGuidance_Frame1", notice.clone())]);
            put(&format!("files/LocalizeData/{folder}/MessageData/LayoutMessage.arc"), rarc_build("LayoutMessage", &[("Layout_PointerGuidance.msbt", layout)]));
            let system = build_units(&[("InformationObserverRock", wrong.clone())]);
            put(&format!("files/LocalizeData/{folder}/MessageData/SystemMessage.arc"), rarc_build("SystemMessage", &[("InformationMessage.msbt", system)]));
        }
        let game = GameDir::locate(&root).unwrap();
        let rewrites = Rewrites::read(&game);
        assert_eq!(rewrites.len(), 2);
        let index = rewrites.find(&notice).expect("the notice is known by its text");
        let show_units = |u: &[u16]| show(&pieces(u).unwrap());
        assert_eq!(show_units(rewrites.variant(index, Class::Pad).unwrap()), "Aim at it with the right stick.");
        assert_eq!(show_units(rewrites.variant(index, Class::Keys).unwrap()), "Aim at it with the mouse.");
        let spanish = rewrites.find(&notice_es).unwrap();
        assert_eq!(show_units(rewrites.variant(spanish, Class::Vr).unwrap()), "Apunta con el control.");
        assert_eq!(rewrites.longest(), notice.len().max(notice_es.len()));
        // Not one of them: another text, or the same text cut short.
        assert_eq!(rewrites.find(&wrong), None);
        assert_eq!(rewrites.find(&notice[..notice.len() - 1]), None);
        // What was left alone, and why: the rock message's pictures, and every message whose
        // archive the made-up game does not have.
        assert!(rewrites.skipped().iter().any(|s| s.contains("InformationObserverRock: not the number")));
        assert!(rewrites.skipped().iter().any(|s| s.contains("Tico000: not found")));
        assert!(rewrites.dump().contains("gamepad: Aim at it with the right stick."));
        let _ = std::fs::remove_dir_all(&root);
    }
}
