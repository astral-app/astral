use astral_bot::{Data, Error, catalog::Catalog, commands, eta, lease};
use poise::{Framework, FrameworkOptions};
use serenity::all::{
    ActivityData, ClientBuilder, Context, FullEvent, GatewayIntents, OnlineStatus,
};

const STATUS: &str = "astral.llc/studio";
const TOKEN: &str = "DISCORD_BOT_TOKEN";

async fn heard(context: &Context, event: &FullEvent) -> Result<(), Error> {
    if let FullEvent::Message { new_message } = event
        && eta::deserves_answer(new_message)
    {
        eta::answer(context, new_message).await?;
    }

    Ok(())
}

fn framework(token: String) -> Framework<Data, Error> {
    let options = FrameworkOptions {
        commands: commands::all(),
        event_handler: |framework, event| Box::pin(heard(framework.serenity_context, event)),
        ..FrameworkOptions::default()
    };

    Framework::builder()
        .options(options)
        .setup(|context, ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(context, &framework.options().commands).await?;
                println!("Online as {}.", ready.user.name);
                tokio::spawn(lease::hold(token));

                Ok(Data {
                    catalog: Catalog::default(),
                })
            })
        })
        .build()
}

async fn stopped() {
    let mut asked = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("a process can listen for SIGTERM");

    tokio::select! {
        _ = asked.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let token = std::env::var(TOKEN).map_err(|_| format!("Set {TOKEN}."))?;
    let intents =
        GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
    let mut client = ClientBuilder::new(&token, intents)
        .framework(framework(token.clone()))
        .activity(ActivityData::custom(STATUS))
        .status(OnlineStatus::Online)
        .await?;
    let shards = client.shard_manager.clone();

    tokio::spawn(async move {
        stopped().await;
        shards.shutdown_all().await;
    });
    let ended = client.start().await;
    lease::release(&token).await;

    Ok(ended?)
}
