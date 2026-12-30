//! Writes the API's description and the events of the made-up story into a folder. `npm run generate` calls it.

use std::{env, error::Error, fs, path::PathBuf};

use opsfloor_core::{
    description::Description,
    fake::{STORY_LASTS, record, story},
    source::Source,
};
use utoipa::OpenApi as _;

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(env::args_os().nth(1).ok_or("Name the folder to write to")?);
    fs::write(
        folder.join("openapi.json"),
        Description::openapi().to_pretty_json()?,
    )?;

    let start = "2026-01-01T12:00:00Z".parse()?;
    let sources = story(start)
        .into_iter()
        .map(|source| -> Box<dyn Source> { Box::new(source) })
        .collect();
    let events = record(sources, start, STORY_LASTS).await;
    fs::write(
        folder.join("fake-events.json"),
        serde_json::to_string_pretty(&events)?,
    )?;
    Ok(())
}
