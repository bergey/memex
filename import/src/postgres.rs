use memex_shared::LibraryId;

use sqlx::*;
use automerge::AutoCommit;

// cf server::database

pub async fn read_postgres(
  transaction: &mut Transaction<'_, Postgres>,
  id: LibraryId,
) -> anyhow::Result<Option<AutoCommit>> {
  let row: Option<Vec<u8>> =
    query_scalar!("select value from libraries where id = $1", id.to_uuid())
      .fetch_optional(&mut **transaction)
      .await?
      .flatten(); // TODO null value should be eq new empty Library?

  Ok(row.and_then(|bytes: Vec<u8>| AutoCommit::load(bytes.as_ref()).ok()))
}

pub async fn save_postgres(
  transaction: &mut Transaction<'_, Postgres>,
  id: LibraryId,
  library: &mut AutoCommit,
) -> anyhow::Result<()> {
  let bytes = library.save();
  query!(
    "insert into libraries (id, value) values ($1, $2) \
on conflict (id) do update set value = $2",
    id.to_uuid(),
    bytes
  )
  .execute(&mut **transaction)
  .await?;
  Ok(())
}
