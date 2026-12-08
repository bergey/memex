mod account;
mod details;
mod library;
mod list;

use crate::prelude::*;
use crate::sync::ToWorker;
use memex_shared::library::{RecordId, TagId};

use leptos::html::*;
use leptos::prelude::*;
use leptos_router::components::*;
use leptos_router::hooks::use_params_map;
use leptos_router::path;
use std::collections::HashSet;

#[component]
pub fn Body(reactive: ReactiveLibrary, tx: BrowserPort<ToWorker>) -> impl IntoView {
  provide_context(reactive.clone());
  provide_context(tx.clone());
  view! {
    <Router>
      <Routes fallback=|| "Not found" >
      <Route path=path!("/") view={
        let tx = tx.clone();
        move || {
          library_page(reactive.clone(), tx.clone())
        }
      } />
      <Route path=path!("/d/:record_id") view=details::Details />
      <Route path=path!("/account") view=account::Account />
      </Routes>
    </Router>
  }
}

fn library_page(reactive: ReactiveLibrary, tx: BrowserPort<ToWorker>) -> impl IntoView {
  (
    search(reactive.clone()),
    list::list_section(reactive.clone(), tx.clone()),
    details::details(tx, reactive.selected),
  )
}

fn search(library: ReactiveLibrary) -> impl IntoView {
  section().id("searches").child((
    h2().child(a().href("/account").child("Account")),
    h1().child("Search"),
    // TODO inidate when search term is invalid / results are out of date
    input().bind(leptos::attr::Value, library.search),
  ))
}

#[derive(Clone, Debug)]
pub struct ReactiveLibrary {
  name: RwSignal<String>,
  records: RwSignal<Vec<Record>>, // Map RecordId Record ?  (removing ID from Record)
  selected: RwSignal<Option<Record>>,
  search: RwSignal<String>,
}

// TODO decide whether leptos Stores are ready; eliminate this boilerplate
// https://book.leptos.dev/view/04b_iteration.html#option-4-stores
#[derive(Clone, Debug, PartialEq)]
struct Record {
  id: RecordId,
  title: RwSignal<String>,
  author: RwSignal<String>,
  url: RwSignal<String>,
  typ: RwSignal<String>,
  date: RwSignal<String>,
  date_added: RwSignal<String>,
  read_last: RwSignal<String>,
  tags: RwSignal<Vec<Tag>>,
  tag_set: Memo<HashSet<String>>,
}

#[derive(Clone, Debug)]
struct Tag {
  id: TagId,
  name: RwSignal<String>,
}

fn use_library() -> ReactiveLibrary {
  use_context().expect("use_library")
}

fn use_worker_channel() -> BrowserPort<ToWorker> {
  use_context().expect("use_worker_channel")
}

fn use_record_id() -> Option<RecordId> {
  let params = use_params_map();
  let o_s = params.read().get("record_id");
  let r_id = o_s.as_ref().map(|s| RecordId::from_str_r(s));
  debug!(?o_s, ?r_id,);
  r_id.map(|r| r.ok()).flatten()
}
