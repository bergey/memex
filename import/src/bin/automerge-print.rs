use memex_cli::postgres::read_postgres;
use memex_shared::LibraryId;

use automerge;
use clap::Parser;
use serde_json;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::{filter::EnvFilter, fmt, prelude::*};

/// read AM document from Postgres
/// for now, assumes the memex / Library PG schema
/// makes no assumptions about the Automerge schema

// TODO support reading bytes from stdin, or hex / base64 encoded

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Cli {
  #[arg(long, short, default_value_t = 0)]
  library_id: u128,
  #[arg(long)]
  limit: Option<i32>,
  #[arg(
    long,
    short,
    default_value = "postgres://memex:memex@localhost:5432/memex-dev"
  )]
  database: String,
}

#[tokio::main()]
async fn main() -> anyhow::Result<()> {
  let args = Cli::parse();
  tracing_subscriber::registry()
    .with(fmt::layer())
    .with(EnvFilter::from_default_env())
    .init();

  let postgres = PgPoolOptions::new()
    .max_connections(1)
    .connect(&args.database)
    .await?;

  // load AM doc from Postgres
  let library_id = LibraryId(args.library_id);
  let mut transaction = postgres.begin().await?;
  let Some(am) = read_postgres(&mut transaction, library_id).await? else {
    anyhow::bail!("no library with id {:?}", library_id);
  };
  let out = std::io::stdout();
  serde_json::to_writer(&out, &automerge::AutoSerde::from(&am))?;
  Ok(())
}
