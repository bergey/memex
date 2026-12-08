use super::Record;
use crate::prelude::*;
use crate::sync::ToWorker;
use memex_shared::library::action::Action;

use memex_query::*;

use leptos::html::*;
use leptos::prelude::*;
use leptos::tachys::html::event;

pub fn list_section() -> impl IntoView {
  let display = Memo::new(|_| {
    let o_width = use_context::<ReadSignal<super::WindowWidth>>().map(|s| s.get().0).unwrap_or_default();
    let o_record_id = super::use_record_id();
    if let Some(width) = o_width {
      super::Display {
        list: width > 750 || o_record_id.is_none(),
        details: width > 750 || o_record_id.is_some(),
      }
    } else {
      super::Display::default()
    }
  });
  provide_context(display.clone());
  let library = super::use_library();
  let filtered = Memo::new(move |old| {
    let search = library.search.get();
    if search.is_empty() {
      library.records.get()
    } else {
      match parse_query(&*search) {
        Err(e) => {
          warn!("valid prefix of search: {e}");
          old.cloned().unwrap_or_else(|| library.records.get())
        }
        Ok(query) => filter_library(query, &library.records),
      }
    }
  });

  (
    if display.get().list {
      Some(section().id("list").child((menu(), list_table(filtered))))
    } else {
      None
    },
    leptos_router::nested_router::Outlet(),
  )
}

fn menu() -> impl IntoView {
  let library = super::use_library();
  let mut tx = super::use_worker_channel();

  div().class("menu").child((
    button()
      .on(event::click, move |_| {
        tx.send(&ToWorker::Library(Action::AddRecord));
      })
      .child("Add"),
    input().bind(leptos::attr::Value, library.search),
  ))
}

fn list_table(filtered: Memo<Vec<Record>>) -> impl IntoView {
  table().child((
    thead().child(tr().child((th().child("Title"), th().child("Author")))),
    For(ForProps {
      each: move || filtered.get(),
      key: |record| record.id.clone(),
      children: move |record| {
        tr()
          .class(("selected", {
            let id = Some(record.id.clone());
            let selected_id = super::use_record_id();
            move || id == selected_id
          }))
          .on(event::click, {
            // TODO <a> links accessible, but whole row should be click target
            let navigate = leptos_router::hooks::use_navigate();
            let id = format!("/d/{}", record.id.to_string());
            move |_| {
              navigate(&id, Default::default());
            }
          })
          .child((
            td().child(move || record.title.get()),
            td().child(move || record.author.get()),
          ))
      },
    }),
  ))
}

fn filter_library(query: Query<String>, records: &RwSignal<Vec<Record>>) -> Vec<Record> {
  let mut ret = Vec::new();
  records.with(|records| {
    for r in records {
      r.tag_set.with(|tag_set| {
        if match_tags(&query, &tag_set) {
          ret.push(r.clone());
        }
      })
    }
  });
  ret
}
