//! astral's Discord bot: commands about addons and installing, the custom status, and an answer to every ETA question.

pub mod catalog;
pub mod commands;
pub mod eta;
pub mod lease;

/// The failure a command or event handler reports.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// What every command can reach.
pub struct Data {
    pub catalog: catalog::Catalog,
}

/// A command's context.
pub type Context<'a> = poise::Context<'a, Data, Error>;
