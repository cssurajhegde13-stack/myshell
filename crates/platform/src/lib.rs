//! Everything the shell asks of Windows, one module per feature.
//!
//! Slow or blocking calls run on worker threads and report back through a `Post` closure.
//! Nothing here knows about the interface.
pub mod agents;
pub mod answer;
pub mod apps;
pub mod asks;
pub mod audio;
pub mod bubbles;
pub mod buttons;
pub mod calls;
pub mod clipboard;
pub mod console;
pub mod cursor;
pub mod downloads;
pub mod files;
pub mod finder;
pub mod gpu;
mod hush;
pub mod image;
pub mod joins;
pub mod keys;
mod last;
pub mod letters;
pub mod mail;
pub mod media;
pub mod menus;
pub mod names;
pub mod net;
pub mod notify;
pub mod ocr;
pub mod pane;
pub mod picks;
pub mod popups;
pub mod power;
pub mod privacy;
pub mod rooms;
pub mod saving;
pub mod services;
pub mod sqlite;
pub mod startup;
pub mod stats;
pub mod taskbar;
pub mod tray;
pub mod util;
pub mod wallpaper;
pub mod web;
pub mod wins;
pub mod works;

use std::sync::Arc;

/// How a worker thread reports back.
pub type Post<T> = Arc<dyn Fn(T) + Send + Sync>;

pub use windows::core::{Error, Result};
