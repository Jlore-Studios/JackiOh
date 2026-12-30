//! What a card face shows, computed once from a catalog def and the live view (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md,
//! Surface B). Pure but for the reader's language (R711000); nothing here is a rule (CLAUDE.md rule 7). A
//! face with no `in_play` is the card as printed (SPEC §10.10); with it, as the view says it stands (R243):
//! its cost, a hand Unit's gained stats (#89 Corpse Eater), `power.rs`'s words, `state.rs`'s states; a
//! match-made def (a Fuse's, R77) prints its own. An Animated Field Spell or Trap that prints attack and
//! health prints the Unit's (B3.1 rule 1; R2280000: it may print none). A copier (Classic #57 Echo, B5 E14,
//! R399, R511) prints the Spell text the view says it has. ME-CN, R1301, R711000: a Chinese card, or any when
//! the reader reads Chinese, prints from `chinese.rs`; a Radiant gold diff compares the Chinese faces
//! (R1302). The English name and text ride along, never printed: art motif and glossary read them.

use indexmap::IndexMap;
use jackioh_engine::catalog::{past_version_of, versioned_name};
use jackioh_engine::config::TRIBAL_TAGS;
use jackioh_engine::resources;
use jackioh_engine::wire::{
    CardCost, CardDef, CardFace, CardType, Keyword, KeywordKind, Param, ParamBetter, PreviewValue, Tag,
    keyword_key,
};

use crate::config::{TAG_SHORT_FROM_CHIPS, TEMPORARY_LAST_COUNT, keyword_line_rank};

use super::chinese::{is_glitch, preview_label, shown_name};
use super::data::ShortForm;
use super::diff::radiant_marks;
use super::fused::{
    DORMANT_STARSHIP_ID, DORMANT_STARSHIP_NAME, Equipped, equipped_of, holds_dormant_starship, is_all_gear,
    with_merged_keyword_lines,
};
use super::glitch::{glitch_def, glitch_words};
use super::glossary::{glossary_for, state_terms};
use super::heroic;
use super::language::Tongue;
use super::long::long_words;
use super::power::{
    HEROIC_POWER_ID, VANILLA_TEXT, concealed_in_play, concealed_text, power_text, printed_values,
    words_a_power,
};
use super::quest::{QuestFace, quest_face_text};
use super::refs::{RADIANT_WORD, RefStyle, Shortened, find_refs};
use super::short::{ascent_level_of, cut_text, in_language, short_form_of, summit_short_text, written_words};
use super::spans::{Dressing, keyword_line, refs_in, rich};
use super::stamped::{stamp_words, stamped_def};
use super::state::{BadgeFacts, state_badges};
use super::text::{Text, copied_text};
use super::tuning::{
    LiveNumbers, MINUS, as_host, face_tuning, filled_face_text, filled_text, filled_text_of,
    with_part_numbers,
};
use super::types::{
    CostTone, DefMap, EquippedFace, FaceCost, FaceCredits, FaceModel, FaceSource, FaceStats, GlossaryEntry,
    Grew, HeroicOption, InPlay, LiveStats, Mention, QuestBox, RichText, StarshipFace, StarshipPieceRef,
    StatTone, TagChip, TuningChip,
};
use super::words::Words;

/// The gem of a card nobody can name.
const UNKNOWN_COST: &str = "?";

/// A card with no def is a Unit.
const UNKNOWN_TYPE: CardType = CardType::Unit;

/// R1382, R1162 (Meditative #87 Tatches the Totem): what the frame prints for a card with every tribal tag
/// (R1424).
pub const ALL_TRIBES: &str = "All Tribes";
/// R3337001: the card whose label names the Anomaly its art draws (Stinkyscape's Anomaly Found!).
pub const ANOMALY_FOUND_ID: &str = "stinkyscape-t-anomaly-found";

/// What the model looks definitions up in: the match's own, then the catalog.
pub struct Lookup<'a> {
    pub defs: &'a DefMap,
}

impl Lookup<'_> {
    /// The definition as it is written, Glitch's uncorrupted.
    fn raw(&self, id: &str) -> Option<&CardDef> {
        jackioh_engine::catalog::find_def(None, id).or_else(|| self.defs.get(id))
    }

    pub fn def(&self, id: &str) -> Option<CardDef> {
        let found = self.raw(id)?;
        Some(if is_glitch(id) {
            glitch_def(found)
        } else {
            found.clone()
        })
    }
}

/// R3045000: the Dormant Starship's catalog name, in the face's language.
fn hull_name(tongue: Tongue<'_>) -> String {
    tongue.name(DORMANT_STARSHIP_ID, DORMANT_STARSHIP_NAME, None)
}

/// The words the card's own text is in (R9596000): the card's (`tongue`), or English, for the whole of it,
/// where a `Language` lacks the face printed: the card's, its host's (R5050000) or the Spell's it copies (R511).
fn text_tongue<'a>(
    tongue: Tongue<'a>,
    source: &FaceSource,
    given: Option<&CardDef>,
    host: Option<&CardDef>,
) -> Tongue<'a> {
    let play = source.in_play.as_ref();
    let own = given.is_none_or(|def| {
        stamp_words(def, play.and_then(|play| play.stamped.as_ref()), tongue)
            .unwrap_or_else(|| tongue.words_face(host.unwrap_or(def), source.radiant))
    });
    let copied = play
        .and_then(|play| play.copies.as_ref())
        .is_none_or(|copies| tongue.words_face(&copies.def, copies.radiant));
    let vanilla = play.is_some_and(|play| play.vanilla == Some(true));
    if vanilla || (own && copied) {
        tongue
    } else {
        Tongue::English
    }
}

/// The face model of a card: `words` is the reader's language.
pub fn face_model(words: Words, source: &FaceSource, lookup: &Lookup<'_>) -> FaceModel {
    face_in(words, source, lookup, words.tongue(source.chinese == Some(true)))
}

fn face_in<'a>(words: Words<'a>, source: &FaceSource, lookup: &Lookup<'_>, tongue: Tongue<'a>) -> FaceModel {
    let given = source.def.clone().or_else(|| lookup.def(&source.def_id));
    // R5865303: a card made with numbers printed on it words them (`stamped.rs`), in either language.
    let stamp = source.in_play.as_ref().and_then(|play| play.stamped.as_ref());
    let given = given.map(|def| stamped_def(def, stamp, Tongue::English));
    let view_tuning = source.in_play.as_ref().and_then(|play| play.tuning.as_ref());
    let find = |id: &str| lookup.def(id);
    // R1301: a translated face fills its parts' own templates (`Tongue::def`) as the English fills its own.
    let part_numbers =
        |def: CardDef, radiant: bool, values: Option<&IndexMap<String, i32>>, tongue: Tongue<'_>| {
            let def = tongue.def(&def);
            let live = LiveNumbers {
                tuning: view_tuning,
                radiant,
                values,
                tongue,
            };
            with_part_numbers(&def, &find, live).unwrap_or(def)
        };
    // R5050000, R9157000: a card others were fused into prints its own text, theirs listed (`equipped`); a
    // Starship lists its own pieces (R2249000).
    let starship_in_view = source
        .in_play
        .as_ref()
        .is_some_and(|play| play.starship.is_some());
    let equipped: Option<(Equipped, CardDef)> = given
        .as_ref()
        .filter(|_| !starship_in_view)
        .and_then(|def| equipped_of(def, &find))
        .and_then(|held| find(&held.host).map(|host| (held, host)));
    let view_params = source.in_play.as_ref().and_then(|play| play.params.as_ref());
    let filled = with_view_params(
        given
            .clone()
            .map(|def| part_numbers(def, source.radiant, view_params, Tongue::English)),
        view_params,
    );
    let text_tongue = text_tongue(
        tongue,
        source,
        given.as_ref(),
        equipped.as_ref().map(|(_, host)| host),
    );
    // R1301: a translated card's name and texts are its table's; all else stays the definition's.
    let def: Option<CardDef> = match (given, text_tongue.is_english()) {
        (Some(given), false) => with_view_params(
            Some(stamped_def(
                part_numbers(given, source.radiant, view_params, text_tongue),
                stamp,
                text_tongue,
            )),
            view_params,
        ),
        // R3941002: a fused face prints its ingredients' keyword lines as one; a translated face keeps its lines.
        _ => filled.clone().map(with_merged_keyword_lines),
    };
    let def = match (&equipped, def) {
        (Some((_, host)), Some(def)) => Some(as_host(&def, &text_tongue.def(host), view_tuning)),
        (_, def) => def,
    };
    // R9596000: a card whose text reads in English keeps its own name in the reader's language.
    let def = def.map(|mut def| {
        if text_tongue.is_english() {
            let id = equipped.as_ref().map_or(&def.id, |(_, host)| &host.id).clone();
            def.name = tongue.name(&id, &def.name, Some(&def));
        }
        def
    });
    let radiant = source.radiant;
    // R8395000: a Heroic face prints its names and its kept options' lines.
    let kept_keys: Option<&[String]> =
        heroic::kept_keys(source.in_play.as_ref().and_then(|play| play.heroic.as_ref()));
    let english_text: Option<(String, String)> = filled
        .as_ref()
        .map(|filled| (filled.base.text.clone(), filled.radiant.text.clone()));
    let mut heroic_options: Vec<HeroicOption> = Vec::new();
    let def = def.map(|mut def| {
        let Some((english_base, english_radiant)) = &english_text else {
            return def;
        };
        let (own, english) = if radiant {
            (&def.radiant.text, english_radiant)
        } else {
            (&def.base.text, english_base)
        };
        let options = heroic::options_of(own, english, text_tongue);
        if options.is_empty() {
            return def;
        }
        let kept: Vec<usize> = options
            .iter()
            .enumerate()
            .filter(|(_, option)| kept_keys.is_some_and(|keys| keys.contains(&option.key)))
            .map(|(at, _)| at)
            .collect();
        if kept_keys.is_none() {
            let values = source.in_play.as_ref().and_then(|play| play.params.as_ref());
            heroic_options = options
                .into_iter()
                .map(|option| HeroicOption {
                    words: filled_text_of(&def, &option.words, radiant, values).0,
                    ..option
                })
                .collect();
        }
        def.base.text = heroic::shown_text(&def.base.text, &kept, text_tongue);
        def.radiant.text = heroic::shown_text(&def.radiant.text, &kept, text_tongue);
        def
    });
    let printed: Option<&CardFace> = def
        .as_ref()
        .map(|def| if radiant { &def.radiant } else { &def.base });
    // B2.7: a face may carry its own type (Classic+ #22 Blood Moon's Radiant face, §5.2); in play the view's
    // wins.
    let view_type = if source.in_play.is_some() {
        source.type_
    } else {
        None
    };
    let type_ = view_type
        .or(printed.and_then(|face| face.type_))
        .or(def.as_ref().map(|def| def.type_))
        .or(source.type_)
        .unwrap_or(UNKNOWN_TYPE);
    let in_play = source.in_play.as_ref();
    let vanilla = in_play.is_some_and(|play| play.vanilla == Some(true));
    let printed_text = text_of(def.as_ref(), radiant, None);
    // R8393000: added to the marked numbers.
    let spell_damage = in_play.and_then(|play| play.spell_damage);
    let own_text = match (in_play.and_then(|play| play.params.as_ref()), spell_damage) {
        (None, None) => printed_text.clone(),
        (params, _) => raised_text_of(def.as_ref(), radiant, params, spell_damage),
    };
    // B5 E14, R511: a copier's words are the copied Spell's text (Chinese on a Chinese copier, R1301).
    let copies = in_play.and_then(|play| play.copies.as_ref()).map(|copies| {
        let mut copies = copies.clone();
        // R5049000: a gained fused text (a Smoothie's Fruits, R4440006) fills as a fused card's own does.
        let def = part_numbers(
            copies.def.clone(),
            copies.radiant,
            copies.params.as_ref(),
            text_tongue,
        );
        copies.def = with_view_params(Some(def.clone()), copies.params.as_ref()).unwrap_or(def);
        copies
    });
    let live_text = match &copies {
        None => own_text,
        Some(copies) => {
            let sentence: Vec<char> = def
                .as_ref()
                .map_or_else(Vec::new, |def| filled_text(def, false, None).0.chars().collect());
            copied_text(
                &own_text,
                &sentence,
                &raised_text_of(
                    Some(&copies.def),
                    copies.radiant,
                    copies.params.as_ref(),
                    spell_damage,
                ),
            )
        }
    };
    let text = match in_play {
        None => printed_text.clone(),
        Some(play) => text_in_play(words, def.as_ref(), radiant, &live_text, play, tongue),
    };
    // R4747000: live keywords print in one fixed line order (a stable sort), index for index with their
    // words; the gained line and the glossary kinds are computed from it too.
    let mut keywords: Vec<Keyword> = source
        .live
        .as_ref()
        .map(|live| live.keywords.clone())
        .or_else(|| in_play.and_then(|play| play.hand_keywords.clone()))
        .or_else(|| printed.map(|face| face.keywords.clone()))
        .unwrap_or_default();
    keywords.sort_by_key(|keyword| keyword_line_rank(keyword.kind()));
    // The values belong to the card's own words: a formula play does not print has no value to show.
    let prints_its_text = text.full == live_text.full;
    // B3.4, R386: what Degrade and Upgrade changed; the keywords they added stay out of the gained line.
    let tuning = in_play.and_then(|play| {
        face_tuning(
            words,
            def.as_ref(),
            radiant,
            play.tuning.as_ref(),
            play.params.as_ref(),
        )
    });
    let tuned_keys: Vec<String> = tuning
        .iter()
        .flat_map(|tuning| tuning.added.iter().map(keyword_key))
        .collect();
    let preview: &[PreviewValue] = in_play.and_then(|play| play.preview.as_deref()).unwrap_or(&[]);
    let values: Vec<PreviewValue> = match (&filled, text_tongue.is_english()) {
        (Some(filled), false) => {
            // R1301: a flagged card's text is Chinese to every reader, and so are the words in it.
            let text_words = if text_tongue.is_chinese() {
                Words::new(super::types::Locale::ZhCn)
            } else {
                words
            };
            preview
                .iter()
                .map(|entry| PreviewValue {
                    label: preview_label(
                        text_tongue,
                        filled,
                        radiant,
                        &entry.label,
                        in_play.and_then(|play| play.params.as_ref()),
                    ),
                    display: entry
                        .display
                        .as_ref()
                        .map(|display| text_words.said(display).unwrap_or_else(|| display.clone())),
                    ..entry.clone()
                })
                .collect()
        }
        _ => preview.to_vec(),
    };
    let english = if !tongue.is_english() {
        Some(face_in(
            Words::new(super::types::Locale::En),
            source,
            lookup,
            Tongue::English,
        ))
    } else {
        None
    };
    // R8395000: the reminders also cover the words of the options the face does not print.
    let english_option_words: Vec<String> = english
        .as_ref()
        .and_then(|face| face.heroic_options.as_ref())
        .map(|options| options.iter().map(|option| option.words.clone()).collect())
        .unwrap_or_default();
    let glitch = is_glitch(&source.def_id);
    let cost = if glitch {
        FaceCost {
            text: glitch_words().cost,
            ..cost_of(
                def.as_ref(),
                source.live_cost,
                source.live_embiggen_cost,
                source.fixed_x,
            )
        }
        .with_base()
    } else {
        cost_of(
            def.as_ref(),
            source.live_cost,
            source.live_embiggen_cost,
            source.fixed_x,
        )
    };
    let live_for_stats: Option<LiveStats> = source
        .live
        .clone()
        .or_else(|| hand_live(in_play.and_then(|play| play.hand_stats), printed));
    let stats = if lies_on_a_unit_zone(type_, source) {
        None
    } else {
        stats_of(
            type_,
            def.is_some(),
            printed,
            live_for_stats.as_ref(),
            grew_of(def.as_ref(), source),
        )
    };
    let tags: Vec<Tag> = match (&source.in_play, &source.tags) {
        (Some(_), Some(tags)) => tags.clone(),
        _ => def.as_ref().map(|def| def.tags.clone()).unwrap_or_default(),
    };
    let refs: Vec<String> = copies
        .iter()
        .flat_map(|copies| copies.def.refs.clone().unwrap_or_default())
        .chain(def.iter().flat_map(|def| def.refs.clone().unwrap_or_default()))
        .collect();
    let ref_defs: Vec<CardDef> = refs.iter().filter_map(|id| lookup.def(id)).collect();
    let mention_defs: Vec<CardDef> = refs
        .iter()
        .filter(|id| **id != source.def_id)
        .filter_map(|id| lookup.def(id))
        .collect();
    let mut mentions: Vec<Mention> = Vec::new();
    for found in find_refs(&text.full, &mention_defs, RefStyle::exact(RADIANT_WORD)) {
        let mention = Mention {
            def_id: found.id,
            radiant: found.radiant,
        };
        if !mentions.contains(&mention) {
            mentions.push(mention);
        }
    }
    let gained: Vec<Keyword> = match in_play {
        Some(play) if source.live.is_some() || play.hand_keywords.is_some() => {
            let base: &[Keyword] = if vanilla {
                &[]
            } else {
                printed.map_or(&[], |face| face.keywords.as_slice())
            };
            gained_keywords(&keywords, base)
                .into_iter()
                .filter(|keyword| !tuned_keys.contains(&keyword_key(keyword)))
                .collect()
        }
        _ => Vec::new(),
    };
    let concealed = def.as_ref().is_some_and(|def| concealed_in_play(&def.tags));
    let printed_out: Option<&Text> = match in_play {
        Some(_) if text.full != printed_text.full && !concealed => Some(&printed_text),
        _ => None,
    };
    let temporary = if in_play.is_some_and(|play| play.in_hand == Some(true)) {
        temporary_left(&keywords)
    } else {
        None
    };
    let animated = in_play.and_then(|play| play.animated);
    let dormant = in_play.and_then(|play| play.dormant);
    let starship = in_play
        .and_then(|play| play.starship.as_ref())
        .map(|ship| StarshipFace {
            pieces: ship.pieces,
            launched: ship.name.is_some(),
            list: ship.list.clone().unwrap_or_default(),
            term: super::glossary::entry("Starship"),
        });
    let equipped = equipped.map(|(held, host)| (is_all_gear(&held, &find), held, host));
    let equipped = equipped.map(|(gear, held, host)| EquippedFace {
        host: host.id,
        gear,
        term: super::glossary::entry(if gear { "Equip" } else { "Fuse" }),
        list: held
            .list
            .into_iter()
            .map(|piece| StarshipPieceRef {
                def_id: piece.def_id,
                radiant: radiant || piece.radiant,
            })
            .collect(),
    });
    let anomaly = in_play
        .and_then(|play| play.label.clone())
        .filter(|_| source.def_id == ANOMALY_FOUND_ID);
    let enchantments = in_play
        .and_then(|play| play.enchantments.clone())
        .unwrap_or_default();
    let quest = in_play.and_then(|play| play.quest.clone());
    let berserk = in_play.is_some_and(|play| play.berserk == Some(true));
    let frozen = in_play.is_some_and(|play| play.frozen == Some(true));
    let frozen_forever = in_play.is_some_and(|play| play.frozen_forever == Some(true));
    let created = in_play.is_some_and(|play| play.created == Some(true));
    // R8748000: a maker with no definition goes unnamed.
    let maker = in_play
        .and_then(|play| play.maker.as_deref())
        .and_then(|id| lookup.raw(id).map(|def| shown_name(id, Some(def), tongue)));
    let past = past_version_of(&source.def_id)
        .map(str::to_string)
        .or_else(|| in_play.and_then(|play| play.past.clone()));
    let evolved = in_play.is_some_and(|play| play.evolved == Some(true));
    let brittle = in_play.and_then(|play| play.brittle);

    let badges = state_badges(&BadgeFacts {
        words,
        radiant,
        type_,
        tongue,
        brittle,
        temporary,
        quest: quest.as_ref(),
        tuning: tuning.as_ref(),
        enchantments: &enchantments,
        animated: animated.as_ref(),
        berserk,
        frozen,
        frozen_forever,
        dormant: dormant.as_ref(),
        starship: starship.as_ref(),
        created,
        maker: maker.as_deref(),
        past: past.as_deref(),
        evolved,
    });
    let mut english_chars: Vec<char> = english
        .as_ref()
        .map_or_else(|| text.full.clone(), |face| face.text.full.chars().collect());
    let hidden_words = if !tongue.is_english() {
        english_option_words
    } else {
        heroic_options.iter().map(|option| option.words.clone()).collect()
    };
    for words in hidden_words {
        english_chars.push('\n');
        english_chars.extend(words.chars());
    }
    let kinds: Vec<KeywordKind> = keywords.iter().map(Keyword::kind).collect();
    let states = state_terms(
        brittle,
        tuning.as_ref(),
        &enchantments,
        animated.map(|animated| animated.home),
    );
    let mut glossary = glossary_for(&english_chars, &kinds, &states, tongue);
    glossary.extend(heroic_options.iter().map(|option| GlossaryEntry {
        id: format!("Heroic option {}", option.key),
        label: option.name.clone(),
        rule: option.words.clone(),
        section: "§6.3".to_string(),
        row: None,
        tip: true,
    }));

    // The formula values the face prints (R280): only beside its own words.
    let face_values: Vec<PreviewValue> = if prints_its_text { values } else { Vec::new() };
    let dressing = Dressing {
        refs: &ref_defs,
        tongue: text_tongue,
        shortened: None,
        values: &face_values,
    };
    // R10101000: a translated text marks the terms its English marks: that text, or the whole one where the
    // English face has none like it.
    let translates = |part: fn(&FaceModel) -> Option<&RichText>| {
        let face = english.as_ref()?;
        Some(part(face).unwrap_or(&face.text))
    };
    // What the rules box prints in place of its whole text (issues #814, #1017; R2450000).
    let box_words = text_tongue.words(words);
    let box_text = |words: Words| quest_face_text(words, &tags, &text, quest.as_ref());
    let boxed = |found: QuestFace| QuestBox {
        text: rich(
            &found.text,
            &dressing,
            translates(|face| Some(&face.quest_box.as_ref()?.text)),
            words,
        ),
        less: found.less,
    };
    let quest_box = match box_words.tried(box_text) {
        Some(found) => found.map(boxed),
        // R9596000: the box holds the card's own lines too, so all of it is the English face's.
        None if text_tongue.is_other() => english.as_ref().and_then(|face| face.quest_box.clone()),
        None => box_text(Words::new(super::types::Locale::En)).map(boxed),
    };
    let ascent = ascent_level_of(&face_values);
    let summit = summit_short_text(&source.def_id, &text.full, ascent).map(|cut| Text {
        full: cut,
        marks: text.marks.clone(),
        tuned: text.tuned.clone(),
    });
    let form = if text.full.is_empty() || printed_out.is_some() {
        None
    } else {
        short_form_of(&source.def_id, radiant).map(|form| match in_language(form, text_tongue) {
            ShortForm::Written { .. }
                if kept_keys.is_some() || !prints_the_catalog_text(filled.as_ref(), radiant) =>
            {
                ShortForm::Clamp
            }
            form => form,
        })
    };
    let short = match form {
        // R3941001: the written words, filled as the whole text is: numbers the view's (R386), a Radiant
        // face's marks what its base face's written words lack (R277).
        Some(ShortForm::Written { .. }) => def.as_ref().map(|def| {
            raised_text_of(
                Some(&written_def(def, &source.def_id, text_tongue)),
                radiant,
                in_play.and_then(|play| play.params.as_ref()),
                spell_damage,
            )
        }),
        _ => form.and_then(|form| cut_text(&text.full, form)).map(|cut| Text {
            full: cut,
            marks: text.marks.clone(),
            tuned: text.tuned.clone(),
        }),
    };
    // R9650000: written words may name a card in short, and leave out a "Radiant" the whole text says.
    let shortened = match form {
        Some(ShortForm::Written { names, .. }) => {
            Some(Shortened::new(names, &refs_in(&text.full, &dressing)))
        }
        _ => None,
    };
    let short_dressing = Dressing {
        shortened: shortened.as_ref(),
        ..dressing
    };

    // R5693000: a collection face's long description, filled from its declared numbers (R386), a Radiant face
    // marking what its base face's lacks (R277).
    let long = if in_play.is_none() && prints_the_catalog_text(filled.as_ref(), radiant) {
        // R9596000: a `Language` with no words for it reads it in English; Chinese has none then (R5693000).
        let read_in = |tongue: Tongue<'a>| {
            let def = long_def(filled.as_ref()?, &source.def_id, tongue)?;
            Some((text_of(Some(&def), radiant, None), tongue))
        };
        read_in(tongue).or_else(|| tongue.is_other().then(|| read_in(Tongue::English))?)
    } else {
        None
    };

    // The collection's text beside a face that prints something else: no values, no moved numbers (R277,
    // R279).
    let printed_dressing = Dressing {
        refs: &ref_defs,
        tongue: text_tongue,
        shortened: None,
        values: &[],
    };
    // R3045000: a Starship is called the name it launched under, else the Dormant Starship's.
    let holds_hull = in_play.is_some_and(|play| play.starship.is_some())
        || source.def.as_ref().is_some_and(holds_dormant_starship);
    let hull = holds_hull.then(|| hull_name(tongue));
    let name = in_play
        .and_then(|play| play.starship.as_ref())
        .and_then(|ship| ship.name.clone())
        .or(hull)
        .or_else(|| {
            // R9534000: "Grog [v0.6.7b]".
            def.as_ref().map(|def| match &past {
                Some(version) => versioned_name(&def.name, version),
                None => def.name.clone(),
            })
        })
        .or_else(|| source.name.clone())
        .unwrap_or_else(|| source.def_id.clone());

    let keyword_word = |keyword: &Keyword| tongue.keyword(keyword);
    let comma = tongue.comma();
    let gained_words: Vec<(KeywordKind, String)> = gained
        .iter()
        .map(|keyword| (keyword.kind(), keyword_word(keyword)))
        .collect();
    let grants: Vec<String> = in_play.and_then(|play| play.grants.clone()).unwrap_or_default();
    let credits = credits_of(def.as_ref(), radiant);

    let tuning_chips: Vec<TuningChip> = tuning
        .iter()
        .flat_map(|tuning| {
            let added = tuning.added.iter().map(|keyword| {
                let text = keyword_word(keyword);
                TuningChip {
                    sign: "+".to_string(),
                    title: words.say_with("Gained {keyword}", &[("keyword", text.clone())]),
                    text,
                    added: true,
                }
            });
            let removed = tuning.removed.iter().map(|kind| {
                let text = tongue.keyword_kind(*kind).to_string();
                TuningChip {
                    sign: MINUS.to_string(),
                    title: words.say_with("Lost {keyword}", &[("keyword", text.clone())]),
                    text,
                    added: false,
                }
            });
            added.chain(removed).collect::<Vec<_>>()
        })
        .collect();

    let token = def.as_ref().is_some_and(|def| def.token);
    let type_line = if glitch {
        glitch_words().type_
    } else {
        tongue.type_line(type_, token)
    };
    let frame = frame_tags(&tags);
    let crowded = frame.len() >= TAG_SHORT_FROM_CHIPS;
    let tag_chips: Vec<TagChip> = frame
        .into_iter()
        .map(|tag| {
            let full = match &tag {
                FrameTag::AllTribes => tongue.all_tribes().to_string(),
                FrameTag::Tag(tag) => tongue.tag_word(*tag).to_string(),
            };
            let short = match &tag {
                FrameTag::Tag(tag) if crowded => tongue.tag_short(*tag),
                _ => None,
            };
            let text = short.map_or_else(|| full.clone(), str::to_string);
            TagChip {
                tag: tag.name(),
                text,
                full,
            }
        })
        .collect();

    FaceModel {
        def_id: source.def_id.clone(),
        known: def.is_some(),
        name,
        type_,
        tags,
        rarity: def.as_ref().map(|def| def.rarity),
        printed_rarity: def.as_ref().and_then(|def| def.printed_rarity),
        token,
        index: def.as_ref().map(|def| def.index.clone()),
        set: def.as_ref().map(|def| def.set),
        radiant,
        cost,
        stats,
        text: rich(&text, &dressing, translates(|_| None), words),
        short: short.as_ref().map(|cut| {
            rich(
                cut,
                &short_dressing,
                translates(|face| face.short.as_ref()),
                words,
            )
        }),
        summit: summit
            .as_ref()
            .map(|cut| rich(cut, &dressing, translates(|face| face.summit.as_ref()), words)),
        ascent,
        clamp: form == Some(ShortForm::Clamp),
        has_short_form: form.is_some(),
        long: long.as_ref().map(|(text, tongue)| {
            rich(
                text,
                &Dressing {
                    tongue: *tongue,
                    ..printed_dressing
                },
                translates(|face| face.long.as_ref()),
                words,
            )
        }),
        quest_box,
        refs,
        mentions,
        values: face_values,
        keyword_words: keywords.iter().map(keyword_word).collect(),
        keyword_join: comma.to_string(),
        keywords,
        in_play: in_play.is_some(),
        vanilla,
        gained_line: keyword_line(&gained_words, comma, tongue),
        gained,
        grants: grants
            .iter()
            .map(|grant| super::spans::rich_words(&words.say(grant), words))
            .collect(),
        printed: printed_out.map(|text| {
            rich(
                text,
                &printed_dressing,
                translates(|face| face.printed.as_ref()),
                words,
            )
        }),
        brittle,
        temporary,
        element: in_play.and_then(|play| play.element),
        rank: in_play.and_then(|play| play.rank),
        tuning,
        tuning_chips,
        enchantments,
        animated,
        berserk,
        frozen,
        dormant,
        frozen_forever,
        starship,
        equipped,
        anomaly,
        created,
        created_by: in_play.and_then(|play| play.created_by.clone()),
        past,
        loc: def.as_ref().and_then(|def| def.loc),
        complexity: def
            .as_ref()
            .and_then(|def| jackioh_engine::complexity_of(&def.id)),
        credits_line: credits.map_or_else(String::new, |credits| {
            words.say_with(
                "Credits: {min}–{max}",
                &[("min", credits.min.to_string()), ("max", credits.max.to_string())],
            )
        }),
        credits,
        marks: in_play.and_then(|play| play.marks.clone()).unwrap_or_default(),
        copying: copies.as_ref().map(|copies| super::types::Copying {
            def_id: copies.def.id.clone(),
            name: match past_version_of(&copies.def.id) {
                Some(version) => versioned_name(&copies.def.name, version),
                None => copies.def.name.clone(),
            },
            radiant: copies.radiant,
        }),
        quest,
        type_line,
        tag_chips,
        badges,
        glossary,
        heroic_options: (!heroic_options.is_empty()).then_some(heroic_options),
        chinese: tongue.is_chinese().then_some(true),
        flagged: (source.chinese == Some(true)).then_some(true),
        english_name: english.as_ref().map(|face| face.name.clone()),
        english_text: english.as_ref().map(|face| face.text.full.clone()),
        attacks: in_play.and_then(|play| play.attacks),
        attack_reason: in_play.and_then(|play| play.attack_reason.clone()),
        switch_reason: in_play.and_then(|play| play.switch_reason.clone()),
        tallies: in_play.and_then(|play| play.tallies.clone()),
        play_reason: in_play.and_then(|play| play.play_reason.clone()),
    }
}

/// #2437, R2179001: a card's Temporary X, the largest of its Temporary entries (a plain one counts
/// `TEMPORARY_LAST_COUNT`).
fn temporary_left(keywords: &[Keyword]) -> Option<i32> {
    keywords
        .iter()
        .filter(|keyword| keyword.kind() == KeywordKind::Temporary)
        .map(|keyword| keyword.n().unwrap_or(TEMPORARY_LAST_COUNT))
        .max()
}

fn hand_live(stats: Option<super::types::HandStats>, printed: Option<&CardFace>) -> Option<LiveStats> {
    stats.map(|stats| LiveStats {
        attack: stats.attack,
        health: stats.health,
        max_health: stats.health,
        keywords: printed.map(|face| face.keywords.clone()).unwrap_or_default(),
    })
}

/// B3.4: a fused definition (R77, R102) carries no `params` though its text writes `{key}`s:
/// in play the view's values fill them and count as printed.
fn with_view_params(def: Option<CardDef>, values: Option<&IndexMap<String, i32>>) -> Option<CardDef> {
    let mut def = def?;
    let Some(values) = values else { return Some(def) };
    if def.params.is_some() || values.is_empty() {
        return Some(def);
    }
    def.params = Some(
        values
            .iter()
            .map(|(key, value)| Param {
                key: key.clone(),
                base: *value,
                radiant: *value,
                better: ParamBetter::Up,
                step: None,
                min: None,
                max: None,
                tuned_on: None,
                power: None,
                read: None,
                read_on: None,
            })
            .collect(),
    );
    Some(def)
}

/// R2521009: a Resource's sale prices as its definition prints them (`CardDef.resource`, R1840000), worked
/// out by nothing (CLAUDE.md rule 7). R5524000: a face that pays Credits though no Resource (`paysCredits`,
/// S #89 Spice) prints the engine's range (`resources::hand_sale_price`).
fn credits_of(def: Option<&CardDef>, radiant: bool) -> Option<FaceCredits> {
    let def = def?;
    let price = match def.resource.as_ref() {
        Some(resource) if radiant => resource.radiant,
        Some(resource) => resource.base,
        None if resources::face_pays_credits(&def.id, radiant) => resources::hand_sale_price(radiant),
        None => return None,
    };
    Some(FaceCredits {
        min: price.sell_min,
        max: price.sell_max,
    })
}

/// The keywords a card has now that its printed face does not, each once, in order. Lucky X is gained when
/// its sum differs from the printed one, as one entry at the sum (R1438).
fn gained_keywords(live: &[Keyword], printed: &[Keyword]) -> Vec<Keyword> {
    let printed_keys: Vec<String> = printed.iter().map(keyword_key).collect();
    let luck = luck_of(live);
    let mut luck_gained = luck != luck_of(printed);
    let mut seen: Vec<String> = Vec::new();
    let mut gained = Vec::new();
    for keyword in live {
        if keyword.kind() == KeywordKind::Lucky {
            if luck_gained {
                gained.push(Keyword::Lucky { n: luck });
            }
            luck_gained = false;
            continue;
        }
        let key = keyword_key(keyword);
        if printed_keys.contains(&key) || seen.contains(&key) {
            continue;
        }
        seen.push(key);
        gained.push(keyword.clone());
    }
    gained
}

fn luck_of(keywords: &[Keyword]) -> i32 {
    keywords
        .iter()
        .map(|keyword| if let Keyword::Lucky { n } = keyword { *n } else { 0 })
        .sum()
}

fn grew_of(def: Option<&CardDef>, source: &FaceSource) -> Option<Grew> {
    let def = def?;
    if !source.radiant
        || source.live.is_some()
        || source
            .in_play
            .as_ref()
            .is_some_and(|play| play.hand_stats.is_some())
    {
        return None;
    }
    Some(Grew {
        attack: def.radiant.attack.unwrap_or(0) > def.base.attack.unwrap_or(0),
        health: def.radiant.health.unwrap_or(0) > def.base.health.unwrap_or(0),
    })
}

fn text_in_play(
    words: Words,
    def: Option<&CardDef>,
    radiant: bool,
    printed_text: &Text,
    in_play: &InPlay,
    tongue: Tongue<'_>,
) -> Text {
    // R711000: a face drawn in the reader's own language says it in the reader's words; the English
    // face (`english_text`, for the glossary) keeps the English.
    let reader = !tongue.is_english() && (tongue.is_other() || words.tongue(false).is_chinese());
    if in_play.vanilla == Some(true) {
        return Text::plain(&if reader {
            words.say(VANILLA_TEXT)
        } else {
            VANILLA_TEXT.to_string()
        });
    }
    let Some(def) = def else {
        return printed_text.clone();
    };
    if concealed_in_play(&def.tags) {
        return Text::plain(concealed_text(&def.id, radiant));
    }
    // R2247000: a card that holds a label (Anomaly Found!'s "FO") prints it as its text.
    if let Some(label) = &in_play.label {
        return Text::plain(label);
    }
    if in_play.starship.is_some() {
        return Text::plain("");
    }
    if let Some(power) = &in_play.power
        && def.id == HEROIC_POWER_ID
    {
        let face = if radiant { &def.radiant } else { &def.base };
        let values = in_play
            .params
            .clone()
            .unwrap_or_else(|| printed_values(def, radiant));
        let translate = words_a_power(words, power).then_some(words).filter(|_| reader);
        let reader = translate.is_some();
        // R4747000: the power text reads the printed def's unsorted keywords, so it sorts them first.
        let kinds = |list: &[Keyword]| -> String {
            let mut ordered: Vec<&Keyword> = list.iter().collect();
            ordered.sort_by_key(|keyword| keyword_line_rank(keyword.kind()));
            if reader {
                ordered
                    .iter()
                    .map(|keyword| tongue.keyword(keyword))
                    .collect::<Vec<_>>()
                    .join(tongue.comma())
            } else {
                ordered
                    .iter()
                    .map(|keyword| keyword_key(keyword))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        if let Some(power_words) = power_text(power, radiant, &kinds(&face.keywords), &values, translate) {
            let base_words = if radiant {
                power_text(
                    power,
                    false,
                    &kinds(&def.base.keywords),
                    &printed_values(def, false),
                    translate,
                )
            } else {
                None
            };
            let full: Vec<char> = power_words.chars().collect();
            let marks = base_words.map_or_else(Vec::new, |base| {
                radiant_marks(&base.chars().collect::<Vec<_>>(), &full)
            });
            return Text {
                full,
                marks,
                tuned: Vec::new(),
            };
        }
    }
    // R8566010: a card holding one effect of several, fixed as it was made, prints that one alone.
    if let Some(one) = in_play
        .fixed_effect
        .and_then(|index| fixed_effect_text(&printed_text.string(), index))
    {
        return Text::plain(&one);
    }
    printed_text.clone()
}

/// R8566010: the ways a face says its effect is one of several fixed as it was made (the catalog's text and
/// its written words, `short.rs`).
const FIXED_EFFECT_OPENINGS: [&str; 3] = [
    "One of these, fixed at random when made: ",
    // The same line on a shipped patch's face (R767000), before R8716000.
    "One of these, fixed at random when it is made: ",
    "One fixed at random: ",
];

/// R8566010: the `index`th of the effects `text` lists after its opening ("A; B; C; or D."), as a sentence;
/// `None` for a text without the opening or an index it does not list.
fn fixed_effect_text(text: &str, index: i32) -> Option<String> {
    let listed = FIXED_EFFECT_OPENINGS
        .iter()
        .find_map(|opening| text.strip_prefix(opening))?;
    let listed = listed.trim_end().trim_end_matches('.');
    let one = listed.split("; ").nth(usize::try_from(index).ok()?)?;
    let one = one.strip_prefix("or ").unwrap_or(one);
    let mut letters = one.chars();
    let first = letters.next()?;
    Some(format!("{}{}.", first.to_uppercase(), letters.as_str()))
}

/// R3941001: whether `def` prints the build's own catalog text on the face, the text its written words were
/// written for. An older face (a shipped patch's, a replay under an older catalog) clamps.
fn prints_the_catalog_text(def: Option<&CardDef>, radiant: bool) -> bool {
    let Some(def) = def else { return false };
    jackioh_engine::catalog::find_def(None, &def.id).is_some_and(|current| {
        if radiant {
            current.radiant.text == def.radiant.text
        } else {
            current.base.text == def.base.text
        }
    })
}

/// R3941001: `def` printing each face's written words (`short.rs`) where it has them, else its whole text.
fn written_def(def: &CardDef, def_id: &str, tongue: Tongue<'_>) -> CardDef {
    let mut written = def.clone();
    if let Some(words) = written_words(def_id, false, tongue) {
        written.base.text = words.to_string();
    }
    if let Some(words) = written_words(def_id, true, tongue) {
        written.radiant.text = words.to_string();
    }
    written
}

/// R5693000: `def` printing its long descriptions (`long.rs`) as its faces' texts; `None` for a card without one
/// in the reader's language.
fn long_def(def: &CardDef, def_id: &str, tongue: Tongue<'_>) -> Option<CardDef> {
    let base = long_words(def_id, false, tongue)?;
    let radiant = long_words(def_id, true, tongue)?;
    let mut long = def.clone();
    long.base.text = base.to_string();
    long.radiant.text = radiant.to_string();
    Some(long)
}

/// A face's text with its `{key}` numbers filled in (B3.4 rule 5): printed values, or `values` in play. A
/// Radiant face marks what the base text lacks (R277); a fused one's lines, its ingredients' (`diff.rs`).
fn text_of(def: Option<&CardDef>, radiant: bool, values: Option<&IndexMap<String, i32>>) -> Text {
    raised_text_of(def, radiant, values, None)
}

/// R8393000: `text_of` with Spell Damage on the marked numbers.
fn raised_text_of(
    def: Option<&CardDef>,
    radiant: bool,
    values: Option<&IndexMap<String, i32>>,
    spell_damage: Option<i32>,
) -> Text {
    let Some(def) = def else { return Text::default() };
    let (full, tuned) = filled_face_text(def, radiant, values, spell_damage);
    let full: Vec<char> = full.chars().collect();
    if !radiant {
        return Text {
            full,
            marks: Vec::new(),
            tuned,
        };
    }
    let base: Vec<char> = filled_text(def, false, None).0.chars().collect();
    let marks = radiant_marks(&base, &full);
    Text { full, marks, tuned }
}

fn cost_tone(live: Option<i32>, printed: i32) -> CostTone {
    match live {
        Some(live) if live < printed => CostTone::Down,
        Some(live) if live > printed => CostTone::Up,
        _ => CostTone::Base,
    }
}

fn cost_of(
    def: Option<&CardDef>,
    live_cost: Option<i32>,
    live_embiggen_cost: Option<i32>,
    fixed_x: Option<i32>,
) -> FaceCost {
    let live = live_cost.map(|cost| cost.to_string());
    let Some(def) = def else {
        let text = live.unwrap_or_else(|| UNKNOWN_COST.to_string());
        return FaceCost {
            value: text.clone(),
            text,
            tone: CostTone::Base,
            alt: None,
        };
    };
    match def.cost {
        CardCost::X => match fixed_x {
            // R1848003: an X card whose X is set costs that X.
            Some(x) => FaceCost {
                text: x.to_string(),
                value: live.unwrap_or_else(|| x.to_string()),
                tone: CostTone::Base,
                alt: None,
            },
            None => FaceCost {
                text: "X".to_string(),
                value: live.unwrap_or_else(|| "X".to_string()),
                tone: CostTone::Base,
                alt: None,
            },
        },
        CardCost::Fixed(printed) => {
            let text = live.unwrap_or_else(|| printed.to_string());
            FaceCost {
                value: text.clone(),
                text,
                tone: cost_tone(live_cost, printed),
                alt: None,
            }
        }
        // "A embiggen B": with no live number, or the live number at A, the gem shows A with B (the view's
        // `embiggenCost` where it has one, R1181003) beside it. Otherwise it shows the view's number and
        // beside it the view's `embiggenCost` where it has one (R5109001: the Embiggened version's realized
        // price), else nothing: the client never works out a discounted embiggen price (CLAUDE.md rule 7). A
        // card whose live cost is B was paid B, its printed price, so the tone is base.
        CardCost::Embiggen { base, embiggen } => match live_cost {
            None => FaceCost {
                text: base.to_string(),
                value: base.to_string(),
                tone: CostTone::Base,
                alt: Some(live_embiggen_cost.unwrap_or(embiggen).to_string()),
            },
            Some(cost) if cost == base => FaceCost {
                text: base.to_string(),
                value: base.to_string(),
                tone: CostTone::Base,
                alt: Some(live_embiggen_cost.unwrap_or(embiggen).to_string()),
            },
            Some(cost) => FaceCost {
                text: cost.to_string(),
                value: cost.to_string(),
                tone: if cost == embiggen {
                    CostTone::Base
                } else {
                    cost_tone(Some(cost), base)
                },
                alt: live_embiggen_cost.map(|price| price.to_string()),
            },
        },
    }
}

impl FaceCost {
    fn with_base(self) -> FaceCost {
        FaceCost {
            tone: CostTone::Base,
            alt: None,
            ..self
        }
    }
}

fn stat_tone(value: i32, printed: Option<i32>) -> StatTone {
    match printed {
        Some(printed) if value > printed => StatTone::Buffed,
        Some(printed) if value < printed => StatTone::Reduced,
        _ => StatTone::Base,
    }
}

/// R10014000: a non-Unit card on a unit zone, not Animated, that is Flexible or has no Health at all, has no
/// stats to draw.
fn lies_on_a_unit_zone(type_: CardType, source: &FaceSource) -> bool {
    type_ != CardType::Unit
        && source.live.as_ref().is_some_and(|live| {
            live.max_health == 0
                || live
                    .keywords
                    .iter()
                    .any(|keyword| keyword.kind() == KeywordKind::Flexible)
        })
        && source
            .in_play
            .as_ref()
            .is_some_and(|play| play.animated.is_none())
}

fn stats_of(
    type_: CardType,
    known: bool,
    printed: Option<&CardFace>,
    live: Option<&LiveStats>,
    grew: Option<Grew>,
) -> Option<FaceStats> {
    if let Some(live) = live {
        if !known {
            return Some(FaceStats {
                attack: live.attack,
                health: live.health,
                max_health: live.max_health,
                attack_tone: StatTone::Base,
                health_tone: StatTone::Base,
                grew: None,
            });
        }
        return Some(FaceStats {
            attack: live.attack,
            health: live.health,
            max_health: live.max_health,
            attack_tone: stat_tone(live.attack, printed.and_then(|face| face.attack)),
            health_tone: if live.health < live.max_health {
                StatTone::Damaged
            } else {
                stat_tone(live.max_health, printed.and_then(|face| face.health))
            },
            grew: None,
        });
    }
    // B3.1 rule 1: an Animated Field Spell or Trap that prints stats prints those of the Unit it becomes
    // (R2280000: it may print none); no other non-Unit prints any.
    let (attack, health) = (
        printed.and_then(|face| face.attack)?,
        printed.and_then(|face| face.health)?,
    );
    if type_ != CardType::Unit && !prints_unit_stats(printed) {
        return None;
    }
    Some(FaceStats {
        attack,
        health,
        max_health: health,
        attack_tone: StatTone::Base,
        health_tone: StatTone::Base,
        grew,
    })
}

fn prints_unit_stats(printed: Option<&CardFace>) -> bool {
    printed.is_some_and(|face| {
        face.keywords
            .iter()
            .any(|keyword| matches!(keyword, Keyword::Animated | Keyword::AnimatedOnYourTurn))
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameTag {
    AllTribes,
    Tag(Tag),
}

impl FrameTag {
    pub fn name(&self) -> String {
        match self {
            FrameTag::AllTribes => ALL_TRIBES.to_string(),
            FrameTag::Tag(tag) => tag.as_str().to_string(),
        }
    }
}

/// #5375, R5375000: what a tag's chip prints on a frame of `TAG_SHORT_FROM_CHIPS` chips or more, at most
/// `TAG_SHORT_MAX_CHARS` characters and no two alike. "All Tribes" (R1382) has none.
pub fn tag_short(tag: Tag) -> &'static str {
    match tag {
        Tag::Human => "Hmn",
        Tag::Felinor => "Feli",
        Tag::Ky => "KY",
        Tag::Cn => "CN",
        Tag::Fruit => "Frt",
        Tag::CallToChaos => "C2C",
        Tag::Quickdraw => "Qdrw",
        Tag::Jlockeed => "Jlck",
        Tag::Book => "Book",
        Tag::Pancake => "Pnck",
        Tag::Ai => "AI",
        Tag::Plague => "Plag",
        Tag::Catalyst => "Cata",
        Tag::Prime => "Prm",
        Tag::Acclaimed => "Accl",
        Tag::Wincon => "Win",
        Tag::Potion => "Pot",
        Tag::Terminus => "Term",
        Tag::Quest => "Qst",
        Tag::Otherworldly => "Othw",
        Tag::OtherOrigins => "Orig",
        Tag::JellyBean => "Bean",
        Tag::DroneCore => "Drn",
        Tag::Weapon => "Wpn",
        Tag::WarDoctrine => "Doct",
        Tag::Swarm => "Swrm",
        Tag::Legacy => "Lgcy",
        Tag::Resource => "Res",
        Tag::Currency => "Curr",
        Tag::Valor => "Valr",
        Tag::Faction => "Fctn",
        Tag::Starship => "Ship",
        Tag::Mindustrial => "Mind",
        Tag::Mineral => "Mnrl",
        Tag::AutomaAlpha => "α",
        Tag::AutomaBeta => "β",
        Tag::AutomaGamma => "γ",
        Tag::AutomaDelta => "δ",
        Tag::AutomaOmega => "Ω",
        Tag::AutomaZeta => "ζ",
        Tag::Paperclip => "Clip",
        Tag::Hallucination => "Hlcn",
        Tag::Overclock => "OC",
        Tag::Batch => "Bch",
        Tag::Recursion => "Rec",
        Tag::Jailbreak => "Jbrk",
        Tag::Firewall => "Fwl",
        Tag::Scraper => "Scrp",
        Tag::Singularity => "Sing",
        Tag::Commander => "Cmdr",
        Tag::Plagiarized => "Plgz",
        Tag::RobloxTool => "Tool",
        Tag::Golem => "Glm",
        Tag::Losecon => "Lose",
        Tag::Miner => "Minr",
        Tag::Item => "Item",
        Tag::DefenseItem => "Def",
        Tag::PowerItem => "Pwr",
        Tag::CrystalItem => "Crys",
        Tag::UtilityItem => "Util",
        Tag::ConsumableItem => "Cnsm",
        Tag::Heroic => "Hero",
        Tag::Disciple => "Dscp",
        Tag::Minion => "Mnn",
        Tag::Trace => "Trc",
        Tag::RollLock => "Roll",
        Tag::Beast => "Bst",
        Tag::Fleet => "Flt",
        Tag::Token => "Tkn",
    }
}

/// The tags the frame prints, `ALL_TRIBES` in place of every tribal tag. The Token tag is never a chip
/// (R1177001): a token's type line says it ("Token Unit").
pub fn frame_tags(tags: &[Tag]) -> Vec<FrameTag> {
    let printed: Vec<Tag> = tags.iter().copied().filter(|tag| *tag != Tag::Token).collect();
    if !TRIBAL_TAGS.iter().all(|tribe| printed.contains(tribe)) {
        return printed.into_iter().map(FrameTag::Tag).collect();
    }
    std::iter::once(FrameTag::AllTribes)
        .chain(
            printed
                .into_iter()
                .filter(|tag| !TRIBAL_TAGS.contains(tag))
                .map(FrameTag::Tag),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{TAG_ROW_MOST_CHIPS, TAG_SHORT_MAX_CHARS};
    use crate::face::chinese::chinese_name;
    use crate::face::types::{AnimatedFace, HandStats, Locale};

    fn catalog(id: &str) -> CardDef {
        jackioh_cards::register_all();
        jackioh_cards::CATALOG
            .get(id)
            .unwrap_or_else(|| panic!("the catalog's {id}"))
            .clone()
    }

    /// The Created line of a card `maker` made, as `words` reads it.
    fn created_line(words: Words, chinese: bool, maker: Option<&str>, defs: &DefMap) -> String {
        let source = FaceSource {
            def_id: "core-005".to_string(),
            chinese: chinese.then_some(true),
            in_play: Some(InPlay {
                created: Some(true),
                maker: maker.map(str::to_string),
                ..InPlay::default()
            }),
            ..FaceSource::default()
        };
        let badges = face_model(words, &source, &Lookup { defs }).badges;
        let line = badges
            .into_iter()
            .find(|badge| badge.data.contains_key("data-created"));
        line.expect("a Created line").words
    }

    #[test]
    fn r8748000_the_line_and_the_name_are_chinese_for_a_chinese_reader_or_card() {
        let maker = catalog("classicplus-012");
        let defs = DefMap::default();
        let line = |locale, chinese, maker| created_line(Words::new(locale), chinese, maker, &defs);
        let id = Some(maker.id.as_str());
        assert_eq!(line(Locale::En, false, id), format!("Created by {}", maker.name));
        let name = Tongue::Chinese.name(&maker.id, &maker.name, None);
        assert_ne!(name, maker.name, "PREMISE: it has a Chinese name");
        for (locale, flagged) in [(Locale::ZhCn, false), (Locale::ZhCn, true), (Locale::En, true)] {
            assert_eq!(line(locale, flagged, id), format!("由{name}生成"));
            assert_eq!(line(locale, flagged, None), "创造：在对局中生成");
        }
        assert_eq!(line(Locale::En, false, None), "Created: made during the game");
    }

    /// Core #13 as `id`, or under its own id as the version `past` an option says.
    fn core_13(words: Words, id: &str, past: Option<&str>) -> FaceModel {
        jackioh_cards::register_all();
        let source = FaceSource {
            def_id: id.to_string(),
            in_play: Some(InPlay {
                created: Some(true),
                past: past.map(str::to_string),
                ..InPlay::default()
            }),
            ..FaceSource::default()
        };
        let defs = DefMap::default();
        face_model(words, &source, &Lookup { defs: &defs })
    }

    fn past_of(card: &str) -> (String, String) {
        jackioh_cards::register_all();
        let id = jackioh_engine::catalog::past_ids_of(card)
            .pop()
            .expect("the card has a past");
        let version = id.split_once('@').expect("a past id").1.to_string();
        (id, version)
    }

    #[test]
    fn r9534000_a_past_versions_name_ends_with_its_version_in_either_language() {
        let (id, version) = past_of("core-013");
        let card = catalog("core-013");
        let now = core_13(Words::new(Locale::En), "core-013", None);
        assert_eq!((now.name.as_str(), now.past), (card.name.as_str(), None));
        let chinese = chinese_name(&card.id, &card.name, None);
        for (locale, tongue, name) in [
            (Locale::En, Tongue::English, &card.name),
            (Locale::ZhCn, Tongue::Chinese, &chinese),
        ] {
            let words = Words::new(locale);
            for face in [
                core_13(words, &id, None),
                core_13(words, "core-013", Some(&version)),
            ] {
                assert_eq!(face.name, format!("{name} [{version}]"));
                assert_eq!(face.past.as_deref(), Some(version.as_str()));
            }
            // What the log and "Created by" call it.
            let def = jackioh_engine::catalog::find_def(None, &id);
            assert_eq!(shown_name(&id, def, tongue), format!("{name} [{version}]"));
        }
    }

    #[test]
    fn r9534001_the_past_card_line_stands_under_the_created_one() {
        let (id, version) = past_of("core-013");
        let line = |locale, id: &str| -> Vec<String> {
            let badges = core_13(Words::new(locale), id, None).badges;
            badges.into_iter().map(|badge| badge.words).collect()
        };
        let created = "Created: made during the game".to_string();
        assert_eq!(line(Locale::En, "core-013"), vec![created.clone()]);
        assert_eq!(
            line(Locale::En, &id),
            vec![created, format!("Past card: as it was in {version}")]
        );
        assert_eq!(
            line(Locale::ZhCn, &id)[1],
            format!("过去的牌：它在{version}时的样子")
        );
        // Each note's glyph is one character in either language, so none runs into its words.
        for locale in [Locale::En, Locale::ZhCn] {
            let badges = core_13(Words::new(locale), &id, None).badges;
            let glyphs: Vec<String> = badges.into_iter().filter_map(|badge| badge.text).collect();
            assert_eq!(glyphs, ["+", "\u{21BA}\u{FE0E}"]);
        }
    }

    #[test]
    fn r8748000_a_match_made_maker_is_named_by_the_views_definition() {
        let mut def = catalog("core-008");
        def.id = "fused-1".to_string();
        def.name = "Alpha + Beta".to_string();
        let defs = DefMap::from_iter([(def.id.clone(), def)]);
        let line = |defs: &DefMap| created_line(Words::new(Locale::En), false, Some("fused-1"), defs);
        assert_eq!(line(&defs), "Created by Alpha + Beta");
        // Nothing answers for the id: the line says no id.
        assert_eq!(line(&DefMap::default()), "Created: made during the game");
    }

    /// #2437, R2179001: a card's Temporary count is the largest of its Temporary entries.
    #[test]
    fn r2179001_a_temporary_count_is_the_largest_entry() {
        assert_eq!(temporary_left(&[Keyword::Taunt]), None);
        let three = Keyword::Temporary { n: Some(3) };
        let plain = Keyword::Temporary { n: None };
        assert_eq!(temporary_left(&[plain.clone(), Keyword::Taunt, three]), Some(3));
        assert_eq!(temporary_left(&[plain]), Some(TEMPORARY_LAST_COUNT));
    }

    #[test]
    fn r243_a_hand_cards_stats_are_the_views_and_its_keywords_its_faces() {
        let face = catalog("core-020").base;
        let live = hand_live(Some(HandStats { attack: 7, health: 8 }), Some(&face)).expect("hand stats");
        assert_eq!((live.attack, live.health, live.max_health), (7, 8, 8));
        assert_eq!(live.keywords, face.keywords);
        assert!(hand_live(None, Some(&face)).is_none());
    }

    #[test]
    fn r2521009_a_resources_sale_prices_are_its_definitions() {
        let reknite = catalog("stinkyscape-t-reknite");
        let base = credits_of(Some(&reknite), false).expect("a Resource sells");
        let radiant = credits_of(Some(&reknite), true).expect("a Resource sells");
        assert_eq!((base.min, base.max, radiant.min, radiant.max), (1, 3, 2, 6));
        assert!(credits_of(Some(&catalog("core-020")), false).is_none());
    }

    /// R8566010: a Mechanic Break made with its effect fixed prints that effect alone, its numbers filled; the
    /// collection's whole text stays its printed one, and a Radiant one (Choose one) prints them all.
    #[test]
    fn r8566010_a_mechanic_break_in_play_prints_the_one_effect_it_was_made_with() {
        let defs = DefMap::new();
        let text_of_break = |id: &str, radiant: bool, fixed: Option<i32>| {
            let def = catalog(id);
            let source = FaceSource {
                def_id: def.id.clone(),
                def: Some(def),
                radiant,
                in_play: Some(InPlay {
                    fixed_effect: fixed,
                    ..InPlay::default()
                }),
                ..FaceSource::default()
            };
            face_model(Words::new(Locale::En), &source, &Lookup { defs: &defs })
        };
        let armor = text_of_break("vainglorious-080-3", false, Some(2));
        assert_eq!(armor.text.full, "Your hero gains +3 Armor that can't be lowered.");
        assert!(armor.short.is_none(), "the one effect needs no short form");
        assert!(
            armor
                .printed
                .as_ref()
                .is_some_and(|printed| printed.full.starts_with("One of these")),
            "the printed text stays for the inspect sheet"
        );
        assert_eq!(
            text_of_break("vainglorious-080-3", false, Some(0)).text.full,
            "A Unit Ignores Taunt."
        );
        assert_eq!(
            text_of_break("vainglorious-080-4", false, Some(3)).text.full,
            "Gain 200 Credits."
        );
        assert_eq!(
            text_of_break("vainglorious-080-5", false, Some(1)).text.full,
            "Add API Key Fishing and Dice of Doom to your hand and have infinite luck for the rest of the game."
        );
        assert!(
            text_of_break("vainglorious-080-3", false, None)
                .text
                .full
                .starts_with("One of these"),
            "not yet fixed: every effect"
        );
        assert!(
            text_of_break("vainglorious-080-3", true, Some(2))
                .text
                .full
                .starts_with("Choose one"),
            "a Radiant one chooses"
        );
        assert_eq!(
            fixed_effect_text("One of these, fixed at random when it is made: a; b; or c.", 1).as_deref(),
            Some("B."),
            "an older patch's face"
        );
        assert_eq!(
            fixed_effect_text("One fixed at random: a; b; or c.", 2).as_deref(),
            Some("C.")
        );
        assert_eq!(fixed_effect_text("One fixed at random: a; b; or c.", 3), None);
    }

    /// R5524000: Spice, no Resource but `paysCredits`, prints the range its play or discard draws in, 7–21 on
    /// its base face and 14–42 on its Radiant face (R5524001).
    #[test]
    fn r5524000_r5524001_spice_prints_its_credits_like_a_resource() {
        use jackioh_engine::config::{HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE};
        let spice = catalog("stinkyscape-089");
        assert!(spice.resource.is_none(), "Spice is no Resource (R4410000)");
        for (radiant, price) in [(false, HAND_SALE_PRICE), (true, HAND_SALE_RADIANT_PRICE)] {
            let credits = credits_of(Some(&spice), radiant).expect("Spice pays Credits");
            assert_eq!((credits.min, credits.max), (price.sell_min, price.sell_max));
            let source = FaceSource {
                def_id: spice.id.clone(),
                def: Some(spice.clone()),
                radiant,
                ..FaceSource::default()
            };
            let defs = DefMap::new();
            let model = face_model(Words::new(Locale::En), &source, &Lookup { defs: &defs });
            assert_eq!(
                model.credits_line,
                format!("Credits: {}–{}", price.sell_min, price.sell_max)
            );
        }
        let (base, radiant) = (HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE);
        assert_eq!((base.sell_min, base.sell_max), (7, 21));
        assert_eq!((radiant.sell_min, radiant.sell_max), (14, 42));
    }

    /// R1438: a keyword is gained once, only where the printed face lacks it; Lucky at its sum where that
    /// differs from the printed one.
    #[test]
    fn r1438_a_keyword_is_gained_once_and_lucky_at_its_sum() {
        assert_eq!(
            gained_keywords(&[Keyword::Taunt, Keyword::Taunt], &[]),
            vec![Keyword::Taunt]
        );
        assert!(gained_keywords(&[Keyword::Taunt], &[Keyword::Taunt]).is_empty());
        assert!(gained_keywords(&[Keyword::Lucky { n: 2 }], &[Keyword::Lucky { n: 2 }]).is_empty());
        assert_eq!(
            gained_keywords(
                &[Keyword::Lucky { n: 1 }, Keyword::Lucky { n: 2 }],
                &[Keyword::Lucky { n: 1 }]
            ),
            vec![Keyword::Lucky { n: 3 }]
        );
        assert_eq!(
            luck_of(&[Keyword::Lucky { n: 2 }, Keyword::Taunt, Keyword::Lucky { n: 3 }]),
            5
        );
    }

    /// R275: a Radiant face as printed grows where its stats pass the base face's, not where they match; a
    /// face in play is the view's, so none grows.
    #[test]
    fn r275_a_radiant_face_grows_only_past_the_base_faces_stats() {
        let mut def = catalog("core-020");
        def.base.attack = Some(2);
        def.base.health = Some(3);
        def.radiant.attack = Some(2);
        def.radiant.health = Some(4);
        let radiant = FaceSource {
            radiant: true,
            ..FaceSource::default()
        };
        let grew = grew_of(Some(&def), &radiant).expect("a printed Radiant face");
        assert_eq!((grew.attack, grew.health), (false, true));
        def.radiant.attack = Some(3);
        def.radiant.health = Some(3);
        let grew = grew_of(Some(&def), &radiant).expect("a printed Radiant face");
        assert_eq!((grew.attack, grew.health), (true, false));
        let on_the_field = FaceSource {
            live: Some(LiveStats {
                attack: 1,
                health: 1,
                max_health: 1,
                keywords: Vec::new(),
            }),
            ..radiant.clone()
        };
        assert!(grew_of(Some(&def), &on_the_field).is_none());
        let in_hand = FaceSource {
            in_play: Some(InPlay {
                hand_stats: Some(HandStats { attack: 1, health: 1 }),
                ..InPlay::default()
            }),
            ..radiant
        };
        assert!(grew_of(Some(&def), &in_hand).is_none());
        assert!(grew_of(Some(&def), &FaceSource::default()).is_none());
    }

    /// R711000: a card whose text is gone says so in English to a reader of Chinese unless the card is drawn
    /// in Chinese.
    #[test]
    fn r711000_a_vanilla_text_is_in_chinese_only_on_a_chinese_card_for_a_chinese_reader() {
        let zh = Words::new(Locale::ZhCn);
        let vanilla = InPlay {
            vanilla: Some(true),
            ..InPlay::default()
        };
        let printed = Text::plain("printed");
        assert_eq!(
            text_in_play(zh, None, false, &printed, &vanilla, Tongue::English).string(),
            VANILLA_TEXT
        );
        assert_eq!(
            text_in_play(zh, None, false, &printed, &vanilla, Tongue::Chinese).string(),
            zh.say(VANILLA_TEXT)
        );
        assert_ne!(
            zh.say(VANILLA_TEXT),
            VANILLA_TEXT,
            "PREMISE: the table says it in Chinese"
        );
    }

    /// R65: a cost below the printed one is down, above it up, at it base.
    #[test]
    fn r65_a_cost_tone_reads_against_the_printed_cost() {
        assert_eq!(cost_tone(Some(2), 3), CostTone::Down);
        assert_eq!(cost_tone(Some(3), 3), CostTone::Base);
        assert_eq!(cost_tone(Some(4), 3), CostTone::Up);
        assert_eq!(cost_tone(None, 3), CostTone::Base);
    }

    /// R1181003, CLAUDE.md rule 7: "A embiggen B" shows A with B beside it at its base price, else the view's
    /// number alone.
    #[test]
    fn r1181003_an_embiggen_cost_shows_its_second_price_only_at_its_first() {
        let mut def = catalog("core-046");
        def.cost = CardCost::Embiggen { base: 2, embiggen: 5 };
        let at = |live| {
            let cost = cost_of(Some(&def), live, None, None);
            (cost.text, cost.alt, cost.tone)
        };
        assert_eq!(
            at(Some(2)),
            ("2".to_string(), Some("5".to_string()), CostTone::Base)
        );
        assert_eq!(at(Some(5)), ("5".to_string(), None, CostTone::Base));
        assert_eq!(at(Some(4)), ("4".to_string(), None, CostTone::Up));
    }

    /// R5109001, CLAUDE.md rule 7: the badge is the view's `embiggenCost`, wherever the view gives one; under
    /// a discount the gem shows the view's normal price and the badge its Embiggened one.
    #[test]
    fn r5109001_under_a_discount_the_badge_is_the_views_embiggen_cost() {
        let mut def = catalog("core-046");
        def.cost = CardCost::Embiggen { base: 2, embiggen: 4 };
        let at = |live, live_embiggen| {
            let cost = cost_of(Some(&def), live, live_embiggen, None);
            (cost.text, cost.alt, cost.tone)
        };
        assert_eq!(
            at(Some(0), Some(2)),
            ("0".to_string(), Some("2".to_string()), CostTone::Down),
            "a discount of 3: (0) and the premium of 2 on top"
        );
        assert_eq!(
            at(Some(3), Some(5)),
            ("3".to_string(), Some("5".to_string()), CostTone::Up)
        );
        assert_eq!(at(Some(1), None), ("1".to_string(), None, CostTone::Down));
    }

    #[test]
    fn glitchs_cost_is_always_base_and_alone() {
        let cost = FaceCost {
            text: "2".to_string(),
            value: "2".to_string(),
            tone: CostTone::Up,
            alt: Some("5".to_string()),
        }
        .with_base();
        assert_eq!((cost.tone, cost.alt), (CostTone::Base, None));
    }

    #[test]
    fn r386_a_stat_tone_reads_against_the_printed_value() {
        assert_eq!(stat_tone(4, Some(3)), StatTone::Buffed);
        assert_eq!(stat_tone(3, Some(3)), StatTone::Base);
        assert_eq!(stat_tone(2, Some(3)), StatTone::Reduced);
        assert_eq!(stat_tone(3, None), StatTone::Base);
    }

    /// R243, B3.1: a known unit's stats are toned against its printed face; a non-Unit prints stats only
    /// where its face is Animated.
    #[test]
    fn r243_a_known_units_stats_are_toned_and_only_an_animated_face_off_type_prints_them() {
        let mut face = catalog("core-020").base;
        face.attack = Some(2);
        face.health = Some(3);
        let live = |attack, health, max_health| LiveStats {
            attack,
            health,
            max_health,
            keywords: Vec::new(),
        };
        let tones = |stats: Option<FaceStats>| {
            let stats = stats.expect("stats");
            (stats.attack_tone, stats.health_tone)
        };
        let known = stats_of(CardType::Unit, true, Some(&face), Some(&live(4, 3, 3)), None);
        assert_eq!(tones(known), (StatTone::Buffed, StatTone::Base));
        let damaged = stats_of(CardType::Unit, true, Some(&face), Some(&live(2, 2, 3)), None);
        assert_eq!(tones(damaged), (StatTone::Base, StatTone::Damaged));
        let unknown = stats_of(CardType::Unit, false, Some(&face), Some(&live(4, 2, 3)), None);
        assert_eq!(tones(unknown), (StatTone::Base, StatTone::Base));
        face.keywords = vec![Keyword::Taunt];
        assert!(stats_of(CardType::Spell, true, Some(&face), None, None).is_none());
        face.keywords = vec![Keyword::Animated];
        assert!(stats_of(CardType::FieldSpell, true, Some(&face), None, None).is_some());
    }

    /// R10014000: a Field Spell on a unit zone draws no stats; the same card Animated draws its Unit's.
    #[test]
    fn r10014000_a_field_spell_lying_on_a_unit_zone_has_no_stats_on_its_face() {
        let lying = FaceSource {
            live: Some(LiveStats {
                attack: 0,
                health: 0,
                max_health: 0,
                keywords: Vec::new(),
            }),
            in_play: Some(InPlay::default()),
            ..FaceSource::default()
        };
        assert!(lies_on_a_unit_zone(CardType::FieldSpell, &lying));
        assert!(!lies_on_a_unit_zone(CardType::Unit, &lying));
        let printing_stats = |keywords| FaceSource {
            live: Some(LiveStats {
                attack: 2,
                health: 3,
                max_health: 3,
                keywords,
            }),
            in_play: Some(InPlay::default()),
            ..FaceSource::default()
        };
        assert!(lies_on_a_unit_zone(
            CardType::FieldSpell,
            &printing_stats(vec![Keyword::Flexible])
        ));
        assert!(!lies_on_a_unit_zone(
            CardType::FieldSpell,
            &printing_stats(Vec::new())
        ));
        let animated = FaceSource {
            in_play: Some(InPlay {
                animated: Some(AnimatedFace { home: None }),
                ..InPlay::default()
            }),
            ..lying
        };
        assert!(!lies_on_a_unit_zone(CardType::FieldSpell, &animated));
        let elsewhere = FaceSource {
            live: None,
            ..animated
        };
        assert!(!lies_on_a_unit_zone(CardType::FieldSpell, &elsewhere));
    }

    /// R1177001: the frame prints a card's tags, never the Token tag, and "All Tribes" for every tribal tag.
    #[test]
    fn r1177001_the_frame_prints_all_tribes_for_every_tribe_and_never_token() {
        assert_eq!(
            frame_tags(&[Tag::Human, Tag::Token, Tag::Fruit]),
            vec![FrameTag::Tag(Tag::Human), FrameTag::Tag(Tag::Fruit)]
        );
        let every: Vec<Tag> = TRIBAL_TAGS
            .iter()
            .copied()
            .chain([Tag::Fruit, Tag::Token])
            .collect();
        assert_eq!(
            frame_tags(&every),
            vec![FrameTag::AllTribes, FrameTag::Tag(Tag::Fruit)]
        );
        assert_eq!(FrameTag::AllTribes.name(), ALL_TRIBES);
        assert_eq!(FrameTag::Tag(Tag::Fruit).name(), "Fruit");
    }

    fn chips_with(tags: &[Tag], locale: Locale) -> Vec<(String, String)> {
        let mut def = catalog("core-002");
        def.tags = tags.to_vec();
        let source = FaceSource {
            def_id: def.id.clone(),
            def: Some(def),
            ..FaceSource::default()
        };
        let defs = DefMap::new();
        face_model(Words::new(locale), &source, &Lookup { defs: &defs })
            .tag_chips
            .into_iter()
            .map(|chip| (chip.text, chip.full))
            .collect()
    }

    /// #5375, R5375000: a frame of two tag chips or more prints each short, its whole word kept; one chip
    /// prints whole, "All Tribes" never shortens and a Chinese face keeps its words.
    #[test]
    fn r5375000_a_crowded_tag_row_prints_short_forms() {
        let own = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        assert_eq!(chips_with(&[Tag::Human], Locale::En), own(&[("Human", "Human")]));
        assert_eq!(
            chips_with(
                &[Tag::Human, Tag::Felinor, Tag::Catalyst, Tag::Acclaimed],
                Locale::En
            ),
            own(&[
                ("Hmn", "Human"),
                ("Feli", "Felinor"),
                ("Cata", "Catalyst"),
                ("Accl", "Acclaimed")
            ])
        );
        assert_eq!(
            chips_with(
                &[Tag::Mindustrial, Tag::AutomaAlpha, Tag::AutomaDelta],
                Locale::En
            ),
            own(&[("Mind", "Mindustrial"), ("α", "Automa-α"), ("δ", "Automa-δ")])
        );
        assert_eq!(
            chips_with(&[Tag::Ai, Tag::Token], Locale::En),
            own(&[("AI", "AI")])
        );
        let every: Vec<Tag> = TRIBAL_TAGS.iter().copied().chain([Tag::Wincon]).collect();
        assert_eq!(
            chips_with(&every, Locale::En),
            own(&[(ALL_TRIBES, ALL_TRIBES), ("Win", "Wincon")])
        );
        let zh = Words::new(Locale::ZhCn);
        assert!(
            zh.tongue(false).is_chinese(),
            "PREMISE: a reader of Chinese draws every card in Chinese"
        );
        let human = Tongue::Chinese.tag_word(Tag::Human).to_string();
        let ai = Tongue::Chinese.tag_word(Tag::Ai).to_string();
        assert_eq!(
            chips_with(&[Tag::Human, Tag::Ai], Locale::ZhCn),
            vec![(human.clone(), human), (ai.clone(), ai)]
        );
    }

    /// #5375, R5375000: every tag's short form runs to `TAG_SHORT_MAX_CHARS` chars at most, none alike.
    #[test]
    fn r5375000_every_short_form_is_short_and_its_own() {
        let mut seen: Vec<&str> = Vec::new();
        for tag in Tag::ALL.iter().copied() {
            let short = tag_short(tag);
            assert!(!short.is_empty(), "{tag}: a short form");
            assert!(
                short.chars().count() <= TAG_SHORT_MAX_CHARS,
                "{tag}: {short} is too long"
            );
            assert!(
                short.chars().count() <= tag.as_str().chars().count(),
                "{tag}: {short} is no shorter"
            );
            assert!(!seen.contains(&short), "{tag}: {short} is another tag's too");
            seen.push(short);
        }
        jackioh_cards::register_all();
        let most = jackioh_cards::CATALOG
            .values()
            .map(|def| frame_tags(&def.tags).len())
            .max()
            .unwrap_or(0);
        assert!(
            most <= TAG_ROW_MOST_CHIPS,
            "a card prints {most} tag chips, more than the row holds short: check its face and raise TAG_ROW_MOST_CHIPS"
        );
    }
}
