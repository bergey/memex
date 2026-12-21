use super::Library;
pub use super::ids::*;

use automerge::{self, ObjType, ReadDoc, ObjId::Root, transaction::Transactable};

// This should all be derived by macros, but write a few out to see the pattern
impl Library {
  pub fn add_record(&mut self) -> RecordId {
    let r_id = self.add_to_set(&self.records_id(), ObjType::Map);
    RecordId(r_id)
  }

  pub fn title(&self, r_id: &RecordId) -> String {
    self.get_string(&r_id.0, "title")
  }

  pub fn set_title(&mut self, r_id: &RecordId, s: &str) -> anyhow::Result<()> {
    self.replicated.put(&r_id.0, "title", s)?;
    Ok(())
  }

  pub fn author(&self, r_id: &RecordId) -> String {
    self.get_string(&r_id.0, "author")
  }

  pub fn set_author(&mut self, r_id: &RecordId, s: &str) -> anyhow::Result<()> {
    self.replicated.put(&r_id.0, "author", s)?;
    Ok(())
  }

  pub fn set_url(&mut self, r_id: &RecordId, s: &str) -> anyhow::Result<()> {
    self.replicated.put(&r_id.0, "url", s)?;
    Ok(())
  }

  pub fn add_tag(&mut self, r_id: &RecordId, s: &str) -> anyhow::Result<TagId> {
    let tags = self.ensure_set(&r_id.0, "tags")?;
    let len = self.replicated.length(&tags);
    self.replicated.insert(&tags, len, s)?;
    let (_, tag_id) = self
      .replicated
      .get(&tags, len)?
      .ok_or(anyhow::anyhow!("missing tag we just inserted"))?;
    Ok(TagId(tag_id))
  }

  pub fn add_external_id(&mut self, r_id: &RecordId, s: &str) -> anyhow::Result<()> {
    let eids = self.ensure_set(&r_id.0, "eids")?;
    let len = self.replicated.length(&eids);
    self.replicated.insert(&eids, len, s)?;
    Ok(())
  }

  pub fn add_saved_search(&mut self) -> anyhow::Result<SearchId> {
    let searches_id = &self.ensure_set(&Root, "searches")?;
    let id = self.add_to_set(searches_id, ObjType::Map);
    Ok(SearchId(id))
  }

  pub fn delete_saved_search(&mut self, index: usize) -> anyhow::Result<()> {
    let searches_id = &self.ensure_set(&Root, "searches")?;
    self.replicated.splice(searches_id, index, 1, std::iter::empty::<&str>())?;
    Ok(())
  }

  pub fn set_search_name(&mut self, s_id: &SearchId, s: &str) -> anyhow::Result<()> {
    self.replicated.put(&s_id.0, "name", s)?;
    Ok(())
  }

  pub fn search_name(&self, s_id: &SearchId) -> String {
    self.get_string(&s_id.0, "name")
  }

  // TODO Query or String?
  pub fn set_search_query(&mut self, s_id: &SearchId, s: &str) -> anyhow::Result<()> {
    self.replicated.put(&s_id.0, "query", s)?;
    Ok(())
  }

  pub fn search_query(&self, s_id: &SearchId) -> String {
    self.get_string(&s_id.0, "query")
  }


}

#[cfg(test)]
pub mod tests {
  use super::*;
  use crate::library::Library;

  use automerge::ActorId;

  fn make_library() -> (Library, RecordId) {
    let nil_actor_id = ActorId::from(&[0u8; 8]);
    let mut lib = Library::new(nil_actor_id);
    let r_id = lib.add_record();
    (lib, r_id)
  }

  #[test]
  fn title() {
    let (mut lib, r_id) = make_library();
    lib.set_title(&r_id, "TEST").unwrap();
    assert_eq!(&lib.title(&r_id), "TEST");
  }

  #[test]
  fn author() {
    let (mut lib, r_id) = make_library();
    lib.set_author(&r_id, "TEST").unwrap();
    assert_eq!(&lib.author(&r_id), "TEST");
  }
}
