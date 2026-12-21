// Copyright © 2026 9hao.maker. See LICENSE.txt.
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
#[derive(Default)]
pub struct Delivery {
    receipts: VecDeque<(String, bool)>,
    last: Option<(usize, String, Instant, String)>,
}

impl Delivery {
    pub fn handle(&mut self, v: Value) -> Value {
        self.process(v, target(), write)
    }
    fn process(
        &mut self,
        v: Value,
        window: usize,
        send: impl FnOnce(usize, bool, usize, &str, bool) -> bool,
    ) -> Value {
        let kind = v["type"].as_str().unwrap_or_default();
        match kind {
            "ping" => return json!({"type":"pong","sync_enabled":true}),
            "press_enter" | "input_delete" => {
                self.last = None;
                let del = kind == "input_delete";
                let ok = send(window, del && v["mode"] == "clear", del as usize, "", !del);
                return json!({"type":"ack","success":ok});
            }
            _ => {}
        }
        let id = v["request_id"].as_str().unwrap_or_default();
        if kind != "text" || id.is_empty() || id.len() > 128 {
            return json!({"type":"error","message":"不支持此请求"});
        }
        let ack = |ok: bool| json!({"type":"ack","request_id":id,"success":ok});
        if let Some((_, ok)) = self.receipts.iter().find(|(key, _)| key == id) {
            return ack(*ok);
        }
        let body = v["content"].as_str().unwrap_or_default();
        let enter = v["auto_enter"] == true;
        let mode = v["send_mode"].as_str().unwrap_or_default();
        let prior = self.last.as_ref().filter(|(h, _, t, previous)| {
            *h == window
                && t.elapsed() < Duration::from_secs(8)
                && v.get("base_id")
                    .is_none_or(|requested| requested == previous)
        });
        let mut ok = false;
        if mode == "commit" {
            if prior.is_some() && enter {
                ok = send(window, false, 0, "", true);
                if ok {
                    self.last = None;
                }
            }
        } else if !body.is_empty() && body.chars().count() <= 16384 && !body.contains('\0') {
            let back = match mode {
                "submit" | "shadow" => Some(0),
                "sync" => prior
                    .filter(|(_, s, _, _)| v["undo_text"] == *s)
                    .map(|(_, s, _, _)| delete_count(s)),
                _ => Some(0),
            };
            if let Some(n) = back {
                ok = send(window, false, n, body, mode == "submit" && enter);
                if ok {
                    self.last = Some((window, body.into(), Instant::now(), id.into()));
                }
            }
        }
        if self.receipts.len() == 512 {
            self.receipts.pop_front();
        }
        self.receipts.push_back((id.into(), ok));
        ack(ok)
    }
}
#[test]
fn receipt_and_focus() {
    let mut d = Delivery::default();
    let v = json!({"type":"text","request_id":"a","send_mode":"shadow","content":"早"});
    assert_eq!(
        d.process(v.clone(), 1, |_, _, n, s, e| n == 0 && s == "早" && !e)["success"],
        true
    );
    assert_eq!(d.process(v, 1, |_, _, _, _, _| panic!())["success"], true);
    let mut edit = json!({"type":"text","request_id":"b","send_mode":"sync","content":"早安","undo_text":"早"});
    assert_eq!(
        d.process(edit.clone(), 2, |_, _, _, _, _| panic!())["success"],
        false
    );
    edit["request_id"] = json!("c");
    assert_eq!(
        d.process(edit, 1, |_, _, n, s, _| n == 1 && s == "早安")["success"],
        true
    );
}

#[test]
fn edits_require_the_original_delivery() {
    let mut d = Delivery::default();
    let draft =
        json!({"type":"text","content":"同样的字","send_mode":"shadow","request_id":"latest"});
    assert_eq!(d.process(draft, 7, |_, _, _, _, _| true)["success"], true);
    for mode in ["sync", "commit"] {
        let stale = json!({"type":"text","request_id":mode,"base_id":"older","content":"错字","undo_text":"同样的字","auto_enter":true,"send_mode":mode});
        assert_eq!(
            d.process(stale, 7, |_, _, _, _, _| panic!())["success"],
            false
        );
    }
    let commit = json!({"type":"text","request_id":"ok","base_id":"latest","auto_enter":true,"send_mode":"commit"});
    assert_eq!(d.process(commit, 7, |_, _, _, _, e| e)["success"], true);
}
