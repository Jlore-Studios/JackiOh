//! IA #35.1 Mirage (SPEC §8.13 row 35.1, §7) (R4577000).
//! Rush is printed on both faces, kept by the token rule: catalog data only.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-035-1";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    #[test]
    fn rush_both_faces_stats_double() {
        crate::register_all();
        let def = jackioh_engine::catalog::def_of(None, ID);
        for face in [&def.base, &def.radiant] {
            assert_eq!(face.keywords, vec![Keyword::Rush], "the designer's printed word");
        }
        assert_eq!((def.base.attack, def.base.health), (Some(2), Some(2)));
        assert_eq!((def.radiant.attack, def.radiant.health), (Some(4), Some(4)));
    }
}
