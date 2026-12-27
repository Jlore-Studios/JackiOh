//! R8395000: a Heroic face prints its `Heroic:` line and the lines of the options a field card kept
//! (R5865403); the words of the others are `heroicOptions`. A key is the English name in lower camel case.

use jackioh_engine::wire::HeroicView;

use super::language::Tongue;
use super::types::HeroicOption;

/// How a text writes its Heroic line: its label, its full stop and what splits its names.
#[derive(Clone, Debug)]
pub struct HeroicForm<'a> {
    pub label: &'a str,
    pub stop: &'a str,
    pub split: Vec<&'a str>,
}

/// The forms a text may be in: English, Chinese (R1301), and a `Language`'s own (R9596000).
fn forms(own: Option<HeroicForm<'_>>) -> Vec<HeroicForm<'_>> {
    let mut forms = vec![
        HeroicForm {
            label: "Heroic: ",
            stop: ".",
            split: vec![", ", " or "],
        },
        HeroicForm {
            label: "英勇：",
            stop: "。",
            split: vec!["、", "或"],
        },
    ];
    forms.extend(own);
    forms
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionLine {
    pub name: String,
    pub words: String,
    pub line: usize,
}

/// The options a text names; none when a name lacks its line, so a text is never half hidden.
pub fn option_lines(text: &str, tongue: Tongue<'_>) -> Vec<OptionLine> {
    let forms = forms(tongue.heroic_form());
    let lines: Vec<&str> = text.split('\n').collect();
    let Some((at, names)) = lines
        .iter()
        .enumerate()
        .find_map(|(at, line)| heroic_names(line, &forms).map(|names| (at, names)))
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for name in names {
        let colon = format!("{name}: ");
        let wide = format!("{name}：");
        let hit = lines.iter().enumerate().skip(at + 1).find_map(|(line, text)| {
            text.strip_prefix(&colon)
                .or_else(|| text.strip_prefix(&wide))
                .map(|words| OptionLine {
                    name: name.clone(),
                    words: words.to_string(),
                    line,
                })
        });
        match hit {
            Some(option) => found.push(option),
            None => return Vec::new(),
        }
    }
    found
}

fn heroic_names(line: &str, forms: &[HeroicForm<'_>]) -> Option<Vec<String>> {
    let (rest, split) = forms.iter().find_map(|form| {
        let rest = line.strip_prefix(form.label)?;
        let rest = if form.stop.is_empty() {
            rest
        } else {
            rest.trim_end_matches(form.stop)
        };
        Some((rest, &form.split))
    })?;
    let mut names = vec![rest.to_string()];
    for separator in split {
        names = names
            .iter()
            .flat_map(|part| part.split(separator).map(str::to_string).collect::<Vec<_>>())
            .collect();
    }
    let names: Vec<String> = names.into_iter().filter(|name| !name.is_empty()).collect();
    (!names.is_empty()).then_some(names)
}

pub fn option_key(english_name: &str) -> String {
    let mut key = String::new();
    let cleaned: String = english_name
        .chars()
        .filter(|c| !matches!(c, '\'' | '’'))
        .collect();
    for (at, word) in cleaned
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .enumerate()
    {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            if at == 0 {
                key.extend(first.to_lowercase());
            } else {
                key.extend(first.to_uppercase());
            }
            key.push_str(&chars.as_str().to_lowercase());
        }
    }
    key
}

pub fn kept_keys(heroic: Option<&HeroicView>) -> Option<&[String]> {
    heroic
        .and_then(|view| view.options.as_deref())
        .filter(|options| !options.is_empty())
}

/// `text` without the lines of the options not in `kept` (by place on the Heroic line).
pub fn shown_text(text: &str, kept: &[usize], tongue: Tongue<'_>) -> String {
    let options = option_lines(text, tongue);
    if options.is_empty() {
        return text.to_string();
    }
    text.split('\n')
        .enumerate()
        .filter(|(line, _)| {
            options
                .iter()
                .position(|option| option.line == *line)
                .is_none_or(|at| kept.contains(&at))
        })
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn options_of(text: &str, english_text: &str, tongue: Tongue<'_>) -> Vec<HeroicOption> {
    let english = option_lines(english_text, Tongue::English);
    option_lines(text, tongue)
        .into_iter()
        .zip(english)
        .map(|(option, english)| HeroicOption {
            key: option_key(&english.name),
            name: option.name,
            words: option.words,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATHERINE: &str = "Heroic: Captain of the Guard, Merciless Pursuit, Stormguard or Blast Tremor.\nMighty: Tribute {tribute}.\nWhen this attacks, Freeze and Vanilla its target.\nCaptain of the Guard: Gain +1 Armor.\nMerciless Pursuit: Gain Rush.\nStormguard: Gain Immune to Spells.\nBlast Tremor: Vanilla all enemies.";

    #[test]
    fn the_names_come_off_the_heroic_line_with_their_words() {
        let options = option_lines(CATHERINE, Tongue::English);
        let names: Vec<&str> = options.iter().map(|option| option.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Captain of the Guard",
                "Merciless Pursuit",
                "Stormguard",
                "Blast Tremor"
            ]
        );
        assert_eq!(options[0].words, "Gain +1 Armor.");
        assert_eq!(options[3].line, 6);
    }

    #[test]
    fn a_key_is_the_name_in_lower_camel_case() {
        assert_eq!(option_key("Captain of the Guard"), "captainOfTheGuard");
        assert_eq!(option_key("Wolf's Maw"), "wolfsMaw");
        assert_eq!(option_key("Discord"), "discord");
    }

    #[test]
    fn a_chinese_text_splits_on_its_own_marks() {
        let text = "英勇：卫队长、无情追击、风暴守卫或爆裂震荡。\n强力：献祭{tribute}。\n卫队长：甲\n无情追击：乙\n风暴守卫：丙\n爆裂震荡：丁";
        let names: Vec<String> = option_lines(text, Tongue::English)
            .into_iter()
            .map(|option| option.name)
            .collect();
        assert_eq!(names, ["卫队长", "无情追击", "风暴守卫", "爆裂震荡"]);
    }

    #[test]
    fn the_shown_text_keeps_the_kept_options_lines_only() {
        assert_eq!(
            shown_text(CATHERINE, &[], Tongue::English),
            "Heroic: Captain of the Guard, Merciless Pursuit, Stormguard or Blast Tremor.\nMighty: Tribute {tribute}.\nWhen this attacks, Freeze and Vanilla its target."
        );
        let kept = shown_text(CATHERINE, &[1], Tongue::English);
        assert!(kept.ends_with("\nMerciless Pursuit: Gain Rush."));
        assert!(!kept.contains("Stormguard:"));
        assert_eq!(shown_text(CATHERINE, &[0, 1, 2, 3], Tongue::English), CATHERINE);
    }

    #[test]
    fn a_text_without_a_heroic_line_is_whole() {
        let text = "Choose one: Deal 1.\nDeal: 1 damage.";
        assert_eq!(shown_text(text, &[], Tongue::English), text);
        assert!(option_lines(text, Tongue::English).is_empty());
    }
}
