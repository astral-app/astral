use serenity::all::{Context, CreateAllowedMentions, CreateMessage, GuildId, Message, MessageType};

const ANSWER: &str = "no";
const WORDS: [&str; 2] = ["eta", "etas"];

/// astral's own server, the only one the bot answers messages in.
pub const SERVER: GuildId = GuildId::new(1_575_508_337_838_006_282);

/// Whether a text asks for an ETA. Words inside links don't count.
pub fn asks(content: &str) -> bool {
    content
        .split_whitespace()
        .filter(|word| !word.contains("://"))
        .flat_map(|word| word.split(|character: char| !character.is_alphanumeric()))
        .any(|word| WORDS.contains(&word.to_lowercase().as_str()))
}

/// Whether a message is a person asking for an ETA in astral's server.
pub fn deserves_answer(message: &Message) -> bool {
    message.guild_id == Some(SERVER)
        && !message.author.bot
        && message.webhook_id.is_none()
        && matches!(
            message.kind,
            MessageType::Regular | MessageType::InlineReply
        )
        && asks(&message.content)
}

/// Answers a message that asks for an ETA, without a ping.
pub async fn answer(context: &Context, message: &Message) -> serenity::Result<()> {
    let reply = CreateMessage::new()
        .content(ANSWER)
        .reference_message(message)
        .allowed_mentions(CreateAllowedMentions::new());

    message.channel_id.send_message(context, reply).await?;

    Ok(())
}
