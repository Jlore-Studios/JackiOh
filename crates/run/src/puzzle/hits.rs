//! §17.4, §17.5: the arithmetic the solver's bound (R8445001) and the tight deals (R8445002) share: how a set
//! of hits can be split over Units to kill and a hero to damage.

/// One attack or spell: its damage, whether a hero may take it, whether it ignores Armor, whether it has
/// Lifesteal.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub(super) n: i32,
    pub(super) hero: bool,
    pub(super) pierce: bool,
    pub(super) drains: bool,
}

impl Hit {
    pub(super) fn on_units(n: i32, pierce: bool) -> Hit {
        Hit {
            n,
            hero: false,
            pierce,
            drains: false,
        }
    }
}

pub(super) const FELLS: i32 = i32::MAX / 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shield {
    Bare,
    Up,
    /// Gone, and what the hit it took would have dealt: in no set order, it took the smallest.
    Took(i32),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    left: i32,
    armor: i32,
    shield: Shield,
}

impl Mark {
    pub(super) fn new(health: i32, armor: i32, shield: bool) -> Mark {
        Mark {
            left: health,
            armor,
            shield: if shield { Shield::Up } else { Shield::Bare },
        }
    }

    /// Whether `hit` changes it: one its Armor soaks whole can still be the one its shield takes.
    fn feels(self, hit: Hit) -> bool {
        self.left > 0 && (self.shield != Shield::Bare || lands(hit, self.armor) > 0)
    }

    /// The least damage that still kills it: a smaller hit may yet be the one its shield took.
    fn owes(self) -> i32 {
        match self.shield {
            _ if self.left <= 0 => 0,
            Shield::Took(least) => (self.left - least).max(0),
            Shield::Bare | Shield::Up => self.left,
        }
    }

    fn hit(self, hit: Hit) -> Mark {
        if hit.n >= FELLS {
            // A Destroy is no damage: a shield does not stop it.
            return Mark { left: 0, ..self };
        }
        let dealt = lands(hit, self.armor);
        let (left, shield) = match self.shield {
            Shield::Bare => (self.left - dealt, Shield::Bare),
            Shield::Up => (self.left, Shield::Took(dealt)),
            Shield::Took(least) => (self.left - least.max(dealt), Shield::Took(least.min(dealt))),
        };
        Mark { left, shield, ..self }
    }
}

pub(super) fn lands(hit: Hit, armor: i32) -> i32 {
    if hit.pierce { hit.n } else { (hit.n - armor).max(0) }
}

/// How many ways `hits` kill every mark and deal a hero `face`, counted up to `most`; leaving a hit out, or
/// spending it past what is owed, is a way of its own.
pub(super) fn ways(hits: &[Hit], marks: &mut [Mark], face: i32, most: u32) -> u32 {
    let Some((hit, rest)) = hits.split_first() else {
        return u32::from(face <= 0 && marks.iter().all(|mark| mark.left <= 0));
    };
    let owed = marks.iter().map(|mark| mark.owes()).sum::<i32>() + face.max(0);
    if owed > hits.iter().map(|hit| hit.n).fold(0, i32::saturating_add) {
        return 0;
    }
    let mut found = 0;
    for at in 0..marks.len() {
        let before = marks[at];
        if !before.feels(*hit) {
            continue;
        }
        marks[at] = before.hit(*hit);
        found += ways(rest, marks, face, most - found);
        marks[at] = before;
        if found >= most {
            return found;
        }
    }
    found
        + ways(
            rest,
            marks,
            if hit.hero { face - hit.n } else { face },
            most - found,
        )
}

/// Whether `hits` kill every mark while those with Lifesteal lose at most `spare` of what they heal at a hero,
/// the Armor and shields they strike into being what they lose.
pub(super) fn drains(hits: &[Hit], marks: &mut [Mark], spare: i32) -> bool {
    if spare < 0 {
        return false;
    }
    if marks.iter().all(|mark| mark.left <= 0) {
        return true;
    }
    let Some((hit, rest)) = hits.split_first() else {
        return false;
    };
    let owed = marks.iter().map(|mark| mark.owes()).sum::<i32>();
    if owed > hits.iter().map(|hit| hit.n).fold(0, i32::saturating_add) {
        return false;
    }
    for at in 0..marks.len() {
        let before = marks[at];
        if before.left <= 0 {
            continue;
        }
        marks[at] = before.hit(*hit);
        let lost = if hit.drains {
            hit.n - lands(*hit, before.armor)
        } else {
            0
        };
        let found = drains(rest, marks, spare - lost);
        marks[at] = before;
        if found {
            return true;
        }
    }
    drains(rest, marks, spare)
}
