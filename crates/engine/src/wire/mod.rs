//! The wire types every layer shares (SURFACE §1, §5): the action and event unions, the view and the card
//! definitions. `--features ts` generates the client's TypeScript types from them (SURFACE §5.1).
//!
//! `actions`, `catalog_types`, `events` and `view` are the type freeze (SURFACE §6.4).

pub mod actions;
pub mod aim;
pub mod catalog_types;
pub mod codes;
pub mod craft;
pub mod duos;
pub mod emotes;
pub mod events;
pub mod replays;
pub mod stats;
pub mod view;

pub use actions::*;
pub use aim::*;
pub use catalog_types::*;
pub use codes::*;
pub use craft::*;
pub use duos::*;
pub use emotes::*;
pub use events::*;
pub use replays::*;
pub use stats::*;
pub use view::*;

/// A TypeScript string-literal union as a Rust enum (SURFACE §4.3, §5.1): a unit variant per literal, with
/// `as_str`, `Display`, `FromStr` and `ALL`, deriving `Copy, Eq, Hash, PartialOrd, Ord` (§5.1).
///
/// ```ignore
/// crate::wire::string_union! {
///     /// §3: a field row.
///     pub enum Row { Units = "units", Backrow = "backrow" }
/// }
/// ```
macro_rules! string_union {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $text:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(
            serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord,
        )]
        #[cfg_attr(
            feature = "ts",
            derive(ts_rs::TS),
            ts(export, export_to = "../../../apps/web/src/wire/generated/")
        )]
        $vis enum $name {
            $( $(#[$vmeta])* #[serde(rename = $text)] $variant ),+
        }

        impl $name {
            /// Every literal of the union, in the TS declaration order.
            pub const ALL: &'static [$name] = &[ $( $name::$variant ),+ ];

            /// The literal as TS writes it (and error messages interpolate it).
            pub fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => $text ),+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                match text {
                    $( $text => Ok($name::$variant), )+
                    other => Err(format!(concat!("not a ", stringify!($name), ": {:?}"), other)),
                }
            }
        }
    };
}

pub(crate) use string_union;
