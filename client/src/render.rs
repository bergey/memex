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
use wasm_bindgen::JsCast;

#[component]
pub fn Body(reactive: ReactiveLibrary, tx: BrowserPort<ToWorker>) -> impl IntoView {
  // TODO library ID in URL
  provide_context(reactive.clone());
  provide_context(tx.clone());
  provide_context(setup_width_signal());
  view! {
    <Router>
      <Routes fallback=|| "Not found" >
      <ParentRoute path=path!("/") view=list::list_section>
        <Route path=path!("d/:record_id") view=details::details />
        <Route path=path!("") view=details::fallback />
      </ParentRoute>
      <Route path=path!("/account") view=account::Account />
      </Routes>
    </Router>
  }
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

fn use_window_display() -> WindowDisplay {
  use_context().unwrap_or_default()
}

/// type tag for provide_context
#[derive(PartialEq, Eq, Clone, Debug)]
struct WindowDisplay {
  width: i32,
  list: bool,
  details: bool,
}

impl Default for WindowDisplay {
  fn default() -> Self {
    WindowDisplay {
      width: -1,
      list: true,
      details: true,
    }
  }
}

fn setup_width_signal() -> ReadSignal<WindowDisplay> {
  let (width, mut set_width) = signal(WindowDisplay::default());
  set_window_display(&mut set_width);
  let cb = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(move |_event| {
    set_window_display(&mut set_width);
  });
  if let Some(win) = web_sys::window() {
    win.set_onresize(Some(cb.as_ref().unchecked_ref()));
  }
  width
}

// not sure if the Option is worth the hassle; might be fine to error if called from bad context
fn client_width() -> Option<i32> {
  Some(web_sys::window()?.document()?.body()?.client_width())
}

fn set_window_display(set_width: &mut WriteSignal<WindowDisplay>) {
  // BUG FIXME cannot use_params_map outside of route
  let o_record_id = use_record_id();
  debug!(?o_record_id);
  if let Some(width) = client_width() {
    set_width.set(WindowDisplay {
      width,
      list: width > 750 || o_record_id.is_none(),
      details: width > 750 || o_record_id.is_some(),
    })
  }
}
