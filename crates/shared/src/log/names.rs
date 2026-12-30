//! What the log may call a card, a hero or a seat (SPEC §10.10, R97): names are read off the event's payload
//! and the public board, so an unreadable card is never named; the sentinel names none.

use indexmap::IndexMap;
use jackioh_engine::wire::{
    BackrowView, CardDef, CardType, GameEvent, PlayerId, PlayerView, QuestView, SideView,
};
use serde_json::Value;

use crate::face::chinese::shown_name;
use crate::face::fused::{DORMANT_STARSHIP_ID, DORMANT_STARSHIP_NAME};
use crate::face::live::{HIDDEN_CARD, NamedCard};
use crate::face::types::DefMap;
use crate::face::words::Words;

pub struct Seen<'a> {
    pub def_id: &'a str,
    pub radiant: bool,
    /// R1301: the view shows the card in Chinese.
    pub chinese: bool,
    pub quest: Option<&'a QuestView>,
}

/// The instance the view lists face up anywhere a card is public: the field, the piles (the resolving pile
/// when `resolving`) and the viewer's own hand. None when shown nowhere, as for a hidden card.
pub fn find_card<'a>(view: &'a PlayerView, instance_id: &str, resolving: bool) -> Option<Seen<'a>> {
    if instance_id == HIDDEN_CARD {
        return None;
    }
    for side in [&view.you, &view.opponent] {
        for unit in side.units.iter().flatten().chain(side.rears()) {
            if unit.instance_id == instance_id {
                return Some(Seen {
                    def_id: &unit.def_id,
                    radiant: unit.radiant,
                    chinese: unit.chinese == Some(true),
                    quest: unit.quest.as_ref(),
                });
            }
        }
        for entry in side.backrow.iter().flatten() {
            if let BackrowView::Public(card) = entry
                && card.instance_id == instance_id
            {
                return Some(Seen {
                    def_id: &card.def_id,
                    radiant: card.radiant,
                    chinese: card.chinese == Some(true),
                    quest: card.quest.as_ref(),
                });
            }
        }
        let piles: &[&Vec<_>] = if resolving {
            &[&side.graveyard, &side.exile, &side.resolving]
        } else {
            &[&side.graveyard, &side.exile]
        };
        // R7599000: a card revealed one at a time names itself too.
        let hand = side.face_up_hand();
        for card in piles.iter().flat_map(|pile| pile.iter()).chain(hand) {
            if card.instance_id == instance_id {
                return Some(Seen {
                    def_id: &card.def_id,
                    radiant: card.radiant,
                    chinese: card.chinese == Some(true),
                    quest: card.quest.as_ref(),
                });
            }
        }
    }
    None
}

fn moved_card(event: &GameEvent) -> Option<(&str, &str)> {
    match event {
        GameEvent::CardPlayed {
            instance_id, def_id, ..
        }
        | GameEvent::Summoned {
            instance_id, def_id, ..
        }
        | GameEvent::Destroyed {
            instance_id, def_id, ..
        }
        | GameEvent::EnteredGraveyard {
            instance_id, def_id, ..
        }
        | GameEvent::Exiled {
            instance_id, def_id, ..
        }
        | GameEvent::Bounced {
            instance_id, def_id, ..
        }
        | GameEvent::Burned {
            instance_id, def_id, ..
        }
        | GameEvent::LibraryOverflow {
            instance_id, def_id, ..
        }
        | GameEvent::Discarded {
            instance_id, def_id, ..
        }
        | GameEvent::TrapFired {
            instance_id, def_id, ..
        } => Some((instance_id.as_str(), def_id.as_str())),
        _ => None,
    }
}

/// Instance to definition, from the window's events about public zones, so a unit that left the board is
/// still named. The hand's own events and the sentinel are not read.
pub fn public_names(events: &[GameEvent]) -> IndexMap<String, String> {
    let mut names = IndexMap::new();
    let mut note = |instance_id: &str, def_id: &str| {
        if instance_id != HIDDEN_CARD && def_id != HIDDEN_CARD {
            names.insert(instance_id.to_string(), def_id.to_string());
        }
    };
    for event in events {
        if let Some((instance_id, def_id)) = moved_card(event) {
            note(instance_id, def_id);
            continue;
        }
        match event {
            GameEvent::RadiantSet {
                instance_id, def_id, ..
            }
            | GameEvent::Deradianted {
                instance_id, def_id, ..
            }
            | GameEvent::Held {
                instance_id, def_id, ..
            } => note(instance_id, def_id),
            GameEvent::Fused {
                result_instance_id,
                def_id,
                ..
            } => note(result_instance_id, def_id),
            GameEvent::Transformed {
                instance_id,
                to_def_id,
                ..
            } => note(instance_id, to_def_id),
            _ => {}
        }
    }
    names
}

/// For each `cardPlayed`, the targets its own announce declared, paired by the play's index. A face-down
/// set (targets read as the sentinel, a fresh play id, R97, R227), a hidden announce and a play whose
/// announce left the window pair with nothing.
pub fn announced_aims(events: &[GameEvent]) -> Vec<Option<&[String]>> {
    let mut declared: IndexMap<&str, &[String]> = IndexMap::new();
    let mut aims = vec![None; events.len()];
    for (at, event) in events.iter().enumerate() {
        match event {
            GameEvent::CardAnnounced {
                instance_id,
                targets,
                face_down,
                ..
            } => {
                if instance_id != HIDDEN_CARD && *face_down != Some(true) {
                    declared.insert(instance_id, targets);
                }
            }
            GameEvent::CardPlayed { instance_id, .. } => {
                aims[at] = declared.shift_remove(instance_id.as_str());
            }
            _ => {}
        }
    }
    aims
}

pub struct Names<'a> {
    pub view: &'a PlayerView,
    pub words: Words<'a>,
    defs: &'a DefMap,
    remembered: IndexMap<String, String>,
}

impl<'a> Names<'a> {
    pub fn new(view: &'a PlayerView, words: Words<'a>, defs: &'a DefMap) -> Names<'a> {
        Names {
            view,
            words,
            defs,
            remembered: public_names(&view.events),
        }
    }

    /// R9596000: whether `line` opens with the name of a card `event` holds the id of, which keeps the letters
    /// its card prints.
    pub fn opens_with_card(&self, event: &GameEvent, line: &str) -> bool {
        serde_json::to_value(event).is_ok_and(|event| self.names_opening(&event, line))
    }

    fn names_opening(&self, value: &Value, line: &str) -> bool {
        match value {
            Value::String(id) if id != HIDDEN_CARD => {
                let def_id = self.def_id_of(id).unwrap_or_else(|| id.clone());
                self.definition(&def_id).is_some() && line.starts_with(&self.name(&def_id, false))
            }
            Value::Array(items) => items.iter().any(|item| self.names_opening(item, line)),
            Value::Object(fields) => fields.values().any(|field| self.names_opening(field, line)),
            _ => false,
        }
    }

    /// R243: the catalog's, else the match's own.
    fn definition(&self, def_id: &str) -> Option<&'a CardDef> {
        jackioh_engine::catalog::find_def(None, def_id).or_else(|| self.defs.get(def_id))
    }

    /// `shown_name` of a card the view flags (R1301) or not. A Starship whose definition has a name of its own, as one
    /// that launched in a fight has (R10317000), goes by it in every language.
    fn name(&self, def_id: &str, flagged: bool) -> String {
        let def = self.definition(def_id);
        let hull = jackioh_engine::catalog::identity_of(def_id) == DORMANT_STARSHIP_ID;
        match def.filter(|def| hull && def.name != DORMANT_STARSHIP_NAME) {
            Some(ship) => ship.name.clone(),
            None => shown_name(def_id, def, self.words.tongue(flagged)),
        }
    }

    pub fn type_of(&self, def_id: &str) -> Option<CardType> {
        self.definition(def_id).map(|def| def.type_)
    }

    pub fn say(&self, english: &str) -> String {
        self.words.say(english)
    }

    pub fn def(&self, def_id: &str) -> String {
        if def_id == HIDDEN_CARD {
            return self.say("a hidden card");
        }
        self.name(def_id, false)
    }

    /// As `def`, but in Chinese while the view shows that instance so (R1301), as the board does (#552).
    pub fn card(&self, instance_id: &str, def_id: &str) -> String {
        if def_id == HIDDEN_CARD || instance_id == HIDDEN_CARD {
            return self.def(def_id);
        }
        let flagged = find_card(self.view, instance_id, true).is_some_and(|seen| seen.chinese);
        self.name(def_id, flagged)
    }

    pub fn def_id_of(&self, instance_id: &str) -> Option<String> {
        if let Some(seen) = find_card(self.view, instance_id, false) {
            return Some(seen.def_id.to_string());
        }
        self.remembered.get(instance_id).cloned()
    }

    pub fn known(&self, instance_id: &str) -> Option<String> {
        if instance_id == format!("hero-{}", self.view.you.player) {
            return Some(self.say("your hero"));
        }
        if instance_id == format!("hero-{}", self.view.opponent.player) {
            return Some(self.say("the opponent's hero"));
        }
        if instance_id == HIDDEN_CARD {
            return None;
        }
        let def_id = self.def_id_of(instance_id)?;
        // ME-CN, R1301, R711000: a card the view shows in Chinese is named in Chinese.
        let flagged = find_card(self.view, instance_id, true).is_some_and(|seen| seen.chinese);
        Some(self.name(&def_id, flagged))
    }

    pub fn instance(&self, instance_id: &str, unknown: Option<&str>) -> String {
        self.known(instance_id)
            .unwrap_or_else(|| self.say(unknown.unwrap_or("a Unit")))
    }

    pub fn named(&self, def_id: &str) -> String {
        if def_id == HIDDEN_CARD {
            self.say("a card")
        } else {
            self.def(def_id)
        }
    }

    pub fn named_card(&self, instance_id: &str, def_id: &str) -> String {
        if def_id == HIDDEN_CARD {
            self.say("a card")
        } else {
            self.card(instance_id, def_id)
        }
    }

    pub fn seat(&self, player: PlayerId) -> String {
        if self.is_you(player) {
            self.say("You")
        } else {
            self.say("Opponent")
        }
    }

    pub fn whose(&self, player: PlayerId) -> String {
        if self.is_you(player) {
            self.say("your")
        } else {
            self.say("the opponent's")
        }
    }

    /// R1843000: the player a vote would remove.
    pub fn removed(&self, player: PlayerId) -> String {
        if self.is_you(player) {
            self.say("you")
        } else {
            self.say("your opponent")
        }
    }

    pub fn is_you(&self, player: PlayerId) -> bool {
        player == self.view.viewer
    }

    /// R370: the face-down card's cost in `player`'s backrow lane `lane`, while one stands.
    pub fn face_down_cost(&self, player: PlayerId, lane: i32) -> Option<i32> {
        let side: &SideView = if self.is_you(player) {
            &self.view.you
        } else {
            &self.view.opponent
        };
        let at = usize::try_from(lane.checked_sub(1)?).ok()?;
        match side.backrow.get(at)? {
            Some(BackrowView::FaceDown(card)) => card.cost,
            _ => None,
        }
    }

    /// The card the line about `event` opens, if any; it never opens a card the line does not print (R97).
    pub fn card_of(&self, event: &GameEvent) -> Option<NamedCard> {
        let by_def = |def_id: &str, instance_id: Option<&str>| -> Option<NamedCard> {
            if def_id == HIDDEN_CARD {
                return None;
            }
            let radiant = instance_id
                .and_then(|id| find_card(self.view, id, true))
                .is_some_and(|seen| seen.radiant);
            Some(NamedCard {
                def_id: def_id.to_string(),
                radiant,
                instance_id: instance_id.filter(|id| *id != HIDDEN_CARD).map(str::to_string),
                cost: None,
            })
        };
        let by_instance = |instance_id: &str| -> Option<NamedCard> {
            if instance_id == HIDDEN_CARD {
                return None;
            }
            let def_id = self.def_id_of(instance_id)?;
            by_def(&def_id, Some(instance_id))
        };
        if let Some((instance_id, def_id)) = moved_card(event) {
            return if instance_id == HIDDEN_CARD {
                None
            } else {
                by_def(def_id, Some(instance_id))
            };
        }
        match event {
            GameEvent::RadiantSet {
                instance_id, def_id, ..
            } => {
                if instance_id == HIDDEN_CARD {
                    return None;
                }
                by_def(def_id, Some(instance_id)).map(|card| NamedCard {
                    radiant: true,
                    ..card
                })
            }
            GameEvent::Deradianted {
                instance_id, def_id, ..
            } => {
                if instance_id == HIDDEN_CARD {
                    return None;
                }
                by_def(def_id, Some(instance_id)).map(|card| NamedCard {
                    radiant: false,
                    ..card
                })
            }
            GameEvent::Transformed {
                to_def_id,
                new_instance_id,
                ..
            } => by_def(to_def_id, Some(new_instance_id)),
            GameEvent::Fused {
                def_id,
                result_instance_id,
                ..
            } => by_def(def_id, Some(result_instance_id)),
            GameEvent::Damage { target_id, .. }
            | GameEvent::DamageAbsorbed { target_id, .. }
            | GameEvent::Healed { target_id, .. } => by_instance(target_id),
            // R5045000
            GameEvent::DamageNullified { instance_id, .. } => by_instance(instance_id),
            GameEvent::DivineShieldLost { instance_id }
            | GameEvent::Buffed { instance_id, .. }
            | GameEvent::KeywordGranted { instance_id, .. }
            | GameEvent::CounterChanged { instance_id, .. }
            | GameEvent::CostChanged { instance_id, .. }
            | GameEvent::PositionSwitched { instance_id, .. }
            | GameEvent::ControlChanged { instance_id, .. }
            | GameEvent::QuestProgressed { instance_id, .. }
            | GameEvent::QuestCompleted { instance_id, .. } => by_instance(instance_id),
            GameEvent::AttackDeclared { attacker_id, .. }
            | GameEvent::AttackCancelled { attacker_id, .. } => by_instance(attacker_id),
            _ => None,
        }
    }
}
