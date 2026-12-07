use super::{ConnStatus, WebsocketBackoff};
use crate::prelude::*;
use memex_shared::{AuthToken, LibraryId, message::ToClient};

use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{MessageEvent, SharedWorkerGlobalScope, WebSocket};

impl super::ServerSync {
  pub async fn connect(&mut self) {
    // TODO pass token into this method?
    match crate::auth::load_auth_token().await {
      None => {
        debug!("skipping WS connect because we have no auth token");
      } // TODO refresh, or login if user ID is known
      Some(auth_token) => {
        while let WebsocketBackoff::Backoff(exponent) = self.ws {
          match WebSocket::new(&self.url) {
            Ok(mut ws) => {
              info!(url = self.url, "connected WS");
              ws.set_binary_type(web_sys::BinaryType::Arraybuffer);
              let cb = onmessage_callback(self.tx.clone());
              ws.set_onmessage(Some(cb.as_ref().unchecked_ref()));
              cb.forget();
              while ws.ready_state() == 0 {
                sleep(30).await;
              }
              // TODO unique library ID for each new browser / session
              self.finish_connect(&mut ws, auth_token, LibraryId(0));
              debug!(ws_state = ws.ready_state());
            }
            Err(err) => {
              warn!(?err, "could not open websocket");
              self.ws = WebsocketBackoff::Backoff(exponent + 1);
              // max_exponent ~ 68 minutes
              let timeout = exponential_backoff(500, exponent, 14);
              debug!(exponent, timeout, "sleeping");
              sleep(timeout).await;
            }
          }
        }
      }
    }
  }
  fn finish_connect(&mut self, ws: &mut WebSocket, auth_token: AuthToken, library_id: LibraryId) {
    if let Err(e) = ws.send_with_u8_array(&memex_shared::ToServer::Authorize(auth_token).encode()) {
      error!(?e);
      self.disconnected();
      return;
    }
    if let Err(e) = ws.send_with_u8_array(&memex_shared::ToServer::LibraryId(library_id).encode()) {
      error!(?e);
      self.disconnected();
      return;
    }
    self.ws = WebsocketBackoff::Connected(ws.clone());
    self.tx_c.send(ConnStatus::Connected);
  }
}

// exponential backoff with jitter;
// uniform distribution between min_ms*2^exponent and min_ms*2^(exponent+1)
fn exponential_backoff(min_ms: u32, exponent: u32, max_exponent: u32) -> i32 {
  let min = (min_ms * 2_u32.pow(std::cmp::min(max_exponent, exponent))) as f64;
  (min + js_sys::Math::random() * min) as i32
}

// https://users.rust-lang.org/t/async-sleep-in-rust-wasm32/78218/4
pub async fn sleep(delay_ms: i32) {
  let mut cb = |resolve: js_sys::Function, _reject: js_sys::Function| {
    SharedWorkerGlobalScope::from((*js_sys::global()).clone())
      .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, delay_ms)
      .unwrap();
  };

  let p = js_sys::Promise::new(&mut cb);
  wasm_bindgen_futures::JsFuture::from(p).await.unwrap();
}

fn onmessage_callback(mut tx: Sender<ToClient>) -> Closure<dyn FnMut(MessageEvent)> {
  Closure::new(move |ev: MessageEvent| {
    on_message_callback_inner(&mut tx, ev);
  })
}

fn on_message_callback_inner(tx: &mut Sender<ToClient>, ev: MessageEvent) -> Option<()> {
  let abuf = ev.data().dyn_into::<js_sys::ArrayBuffer>().log_error()?;
  let vec = js_sys::Uint8Array::new(&abuf).to_vec();
  let message = ToClient::decode(vec.as_ref()).log_error()?;
  tx.send(message);
  Some(())
}
