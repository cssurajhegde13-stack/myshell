//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod alarm;
pub mod ask;
pub mod awake;
pub mod bubble;
pub mod calc;
pub mod calls;
pub mod cascade;
pub mod chats;
pub mod codes;
pub mod config;
pub mod cursors;
pub mod date;
pub mod downloads;
pub mod dress;
pub mod edit;
pub mod feeds;
pub mod focus;
pub mod folders;
pub mod gone;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod looks;
pub mod lyrics;
pub mod mail;
pub mod meet;
pub mod notes;
pub mod online;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod rss;
pub mod search;
pub mod sets;
pub mod since;
pub mod sketch;
pub mod smart;
pub mod startup;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod term;
pub mod tidy;
pub mod tile;
pub mod toast;
pub mod tray_menu;
pub mod units;
pub mod usage;
pub mod workspace;
pub mod zones;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "MyShell";
/// The program this one is made from. Its name is what the texts and their translations are written with, see `i18n::tr`.
pub const ORIGIN: &str = "Smooth";
