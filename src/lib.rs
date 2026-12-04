#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects
    )
)]

mod cli;
mod color;
mod commands;
mod error;
mod graph;
mod guides;
mod init;
mod jj;
mod message;
mod views;

pub use cli::Cli;
pub use cli::Command;
pub use cli::run;
pub use color::ColorWhen;
pub use color::color_enabled;
pub use error::Error;
pub use error::Names;
pub use error::Result;
pub use graph::State;
pub use guides::Role;
pub use guides::guide;
pub use message::created_commit;
pub use message::finished_message;
pub use message::short;
pub use views::WatchView;
