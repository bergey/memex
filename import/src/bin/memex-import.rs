use memex_shared::*;
use memex_cli::postgres::*;

use automerge::ActorId;
use clap::Parser;
use futures_util::TryStreamExt;
use sqlx::postgres::PgPoolOptions;
use sqlx::sqlite::SqlitePool;
use sqlx::*;
use tracing_subscriber::{filter::EnvFilter, fmt, prelude::*};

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
  let actor_id = ActorId::random(); // TODO stable ID for multiple imports
  let mut transaction = postgres.begin().await?;
  let mut library = {
    let o_document = read_postgres(&mut transaction, library_id).await?;
    match o_document {
      Some(mut document) => {
        document.set_actor(actor_id);
        Library {
          id: library_id,
          replicated: document,
        }
      }
      None => Library::new(actor_id),
    }
  };

  // Zotero IDs so we do not introduce duplicates
  let mut zids = std::collections::HashSet::new();
  for r in library.records() {
    for eid in r.external_ids {
      zids.insert(eid);
    }
  }

  // import docs into AM / memex schema
  let zots = load_zotero(args.limit).await?; // load docs from Zotero
  for (i, z) in zots.iter().enumerate() {
    if zids.contains(&z.link) {
      continue // TODO support merge
    }
    let r_id = library.add_record();
    library.add_external_id(&r_id, &z.link)?;
    library.set_title(&r_id, &z.title)?;
    library.set_url(&r_id, &z.url)?;
    for t in &z.tags {
      library.add_tag(&r_id, t)?;
    }
    if i % 100 == 0 {
      tracing::info!("{i} records");
    }
  }

  save_postgres(&mut transaction, library_id, &mut library.replicated).await?;
  transaction.commit().await?;
  tracing::info!("imported {} records", zots.len());

  Ok(())
}

pub struct ZoteroItem {
  pub id: i32,
  link: String,
  pub title: String,
  pub url: String,
  // TODO typ, date, date_added
  // TODO collection name (into memex tag)
  // TODO zotero URI (or library_id & key)
  pub tags: Vec<String>,
}

pub async fn load_zotero(limit: Option<i32>) -> anyhow::Result<Vec<ZoteroItem>> {
  let home = std::env::var("HOME")?;
  let path = format!("{home}/Zotero/zotero.sqlite");
  let pool = SqlitePool::connect(&*path).await?;
  let mut conn = pool.acquire().await?;

  // subquery for each of title, url, joining fieldData
  // subquery for creators, firstName & lastName (only one for now?)
  // let rows = sqlx::query_file_as!(ZoteroItem, "sql/zotero.sql")
  let mut rows = sqlx::query(r#"with
titles as ( select itemID, value as title from itemData join fieldsCombined using (fieldID) join itemDataValues using (valueID) where fieldName = 'title'),
urls as ( select itemID, value as url from itemData join fieldsCombined using (fieldID) join itemDataValues using (valueID) where fieldName = 'url'),
tags_comma as ( select itemID, group_concat(name) as tags from itemTags join tags using (tagID) group by itemID ),
collections_comma as (select itemID, group_concat(collectionName) as collections from collectionItems join collections using (collectionID) group by itemID)

select itemID, libraryID, key, title, url, tags, collections
from items join titles using (itemID) join urls using (itemID) join tags_comma using (itemID) join collections_comma using (itemID)
limit $1
"#).bind(limit.unwrap_or(100_000))
        .fetch(&mut *conn);
  let mut items = Vec::new();
  // might be nicer to expose the stream, materialize only one ZoteroItem at a time
  // Could likely borrow &str in that case, maybe expose an iterator over tags also
  while let Some(row) = rows.try_next().await? {
    let id = row.try_get("itemID")?;
    let library_id: i64 = row.try_get("libraryID")?;
    let key: String = row.try_get("key")?;
    let title = row.try_get("title")?;
    let url = row.try_get("url")?;
    let tags_comma: &str = row.try_get("tags")?;
    let collections_comma: &str = row.try_get("collections")?;
    let mut tags : Vec<String> = tags_comma.split(',').map(|s| s.to_string()).collect();
    // represent collections as tags
    // I do not like having two systems for organizing
    // saved searches (not yet implemented) should be sufficient to make certain tags single-click, like collections
    for c in collections_comma.split(',') {
      tags.push(c.to_string());
    }
    items.push(ZoteroItem {
      id,
      link: format!("zotero://select/items/{library_id}_{key}"),
      title,
      url,
      tags,
    })
  }
  Ok(items)
}
