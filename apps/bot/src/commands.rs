use poise::CreateReply;
use serenity::all::{
    AutocompleteChoice, CreateActionRow, CreateAutocompleteResponse, CreateButton, CreateEmbed,
    Timestamp,
};

use crate::catalog::{Addon, search};
use crate::{Context, Data, Error};

const PURPLE: u32 = 0x00A7_8BFA;
const MOST_CHOICES: usize = 25;
const LONGEST_CHOICE: usize = 100;

fn links(buttons: &[(&str, &str)]) -> Vec<CreateActionRow> {
    let buttons = buttons
        .iter()
        .map(|(label, address)| CreateButton::new_link(*address).label(*label))
        .collect();

    vec![CreateActionRow::Buttons(buttons)]
}

fn card(title: &str, text: &str) -> CreateEmbed {
    CreateEmbed::new()
        .title(title)
        .description(text)
        .colour(PURPLE)
}

async fn suggest(context: Context<'_>, typed: &str) -> CreateAutocompleteResponse {
    let Ok(addons) = context.data().catalog.addons().await else {
        return CreateAutocompleteResponse::new();
    };

    let choices = search(&addons, typed)
        .into_iter()
        .take(MOST_CHOICES)
        .map(|addon| {
            let label: String = format!("{} · {}", addon.name, addon.kind)
                .chars()
                .take(LONGEST_CHOICE)
                .collect();

            AutocompleteChoice::new(label, addon.id.clone())
        })
        .collect();

    CreateAutocompleteResponse::new().set_choices(choices)
}

fn addon_card(addon: &Addon) -> CreateEmbed {
    let card = card(&addon.name, &addon.description)
        .url(addon.page())
        .field("Type", addon.kind, true)
        .field("Version", &addon.version, true)
        .field("By", addon.makers(), true);

    match Timestamp::from_unix_timestamp(addon.updated) {
        Ok(updated) if addon.updated > 0 => card.timestamp(updated),
        _ => card,
    }
}

/// Look up an addon from the marketplace
#[poise::command(slash_command)]
pub async fn addon(
    context: Context<'_>,
    #[description = "The addon's name"]
    #[autocomplete = "suggest"]
    name: String,
) -> Result<(), Error> {
    let addons = context.data().catalog.addons().await?;

    let Some(addon) = search(&addons, &name).into_iter().next() else {
        let reply = CreateReply::default()
            .content("No addon has that name.")
            .ephemeral(true);
        context.send(reply).await?;

        return Ok(());
    };

    let page = addon.page();
    let reply = CreateReply::default()
        .embed(addon_card(addon))
        .components(links(&[("Open", &page)]));
    context.send(reply).await?;

    Ok(())
}

/// How to install astral
#[poise::command(slash_command)]
pub async fn install(context: Context<'_>) -> Result<(), Error> {
    let reply = CreateReply::default()
        .embed(card(
            "Install astral",
            "The install page picks the right way for your phone, with every step.",
        ))
        .components(links(&[
            ("Install", "https://astral.llc/install"),
            (
                "Newest release",
                "https://github.com/astral-app/astral/releases",
            ),
        ]));
    context.send(reply).await?;

    Ok(())
}

/// Make your own addon in the browser
#[poise::command(slash_command)]
pub async fn studio(context: Context<'_>) -> Result<(), Error> {
    let reply = CreateReply::default()
        .embed(card(
            "Addon studio",
            "Write plugins, themes, shaders and packs next to a phone that shows them while you type.",
        ))
        .components(links(&[
            ("Open the studio", "https://astral.llc/studio"),
            ("Docs", "https://astral.llc/docs"),
        ]));
    context.send(reply).await?;

    Ok(())
}

/// When is it done?
#[poise::command(slash_command)]
pub async fn eta(context: Context<'_>) -> Result<(), Error> {
    context.say("no").await?;

    Ok(())
}

/// Every command the bot has.
pub fn all() -> Vec<poise::Command<Data, Error>> {
    vec![addon(), install(), studio(), eta()]
}
