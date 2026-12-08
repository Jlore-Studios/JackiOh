//! SPEC §8.16 VS #68 Lightstick Ocean (R6063100).
//! STUB (#6063): the foundation's placeholder, which its card part replaces with the script and its tests.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-068";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;

    #[test]
    fn the_stub_names_its_entry() {
        assert_eq!(crate::card_def(ID).id, ID);
    }
}
