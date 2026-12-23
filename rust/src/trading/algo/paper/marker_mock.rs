    use super::{json, Method, Reply, Value};

    #[derive(Debug, Clone)]
    pub struct Markers {
        /// `(name, created_at)`.
        pub list: Vec<(String, String)>,
        pub get_fails: bool,
        pub post_fails: bool,
        pub posts: usize,
        pub time: String,
    }

    impl Default for Markers {
        fn default() -> Markers {
            Markers { list: vec![], get_fails: false, post_fails: false, posts: 0, time: "16:00:00".into() }
        }
    }

    impl Markers {
        /// The reply of a watchlist call; `None` for any other path.
        pub fn reply(&mut self, method: Method, path: &str, body: Option<&str>) -> Option<Reply> {
            if !path.starts_with("/v2/watchlists") {
                return None;
            }
            let r = |status: u16, body: String| Some(Reply { status, body });
            match method {
                Method::Get if self.get_fails => r(500, "{\"message\":\"internal error\"}".into()),
                Method::Get => r(200, Value::Array(self.list.iter().map(|(n, c)| json!({"id": format!("wl-{n}"), "account_id": "acct-test", "name": n, "created_at": c, "updated_at": c})).collect()).to_string()),
                Method::Post => {
                    self.posts += 1;
                    if self.post_fails {
                        return r(500, "{\"message\":\"internal error\"}".into());
                    }
                    let name = serde_json::from_str::<Value>(body.unwrap_or("{}")).ok().and_then(|v| v["name"].as_str().map(String::from)).unwrap_or_default();
                    if self.list.iter().any(|(n, _)| *n == name) {
                        return r(422, "{\"message\":\"watchlist name already used\"}".into());
                    }
                    let created = format!("{}T{}Z", name.get(name.len().saturating_sub(10)..).unwrap_or(""), self.time);
                    self.list.push((name.clone(), created.clone()));
                    r(200, json!({"id": format!("wl-{name}"), "name": name, "created_at": created}).to_string())
                }
                _ => r(405, "{}".into()),
            }
        }
    }
