use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) const TASKS: [&str; 5] = ["chat", "code", "tools", "long", "vision"];
const LONG: u64 = 16000;
const ANSWER: f64 = 400.;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Tally {
    pub(crate) ok: f64,
    pub(crate) failed: f64,
    pub(crate) liked: f64,
    pub(crate) disliked: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Pace {
    pub(crate) rate: Option<f64>,
    pub(crate) prompt: Option<f64>,
    pub(crate) load: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Learned {
    pub(crate) tasks: BTreeMap<String, BTreeMap<String, Tally>>,
    pub(crate) pace: BTreeMap<String, Pace>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Candidate {
    pub(crate) id: String,
    pub(crate) ready: bool,
    pub(crate) context: Option<u64>,
    pub(crate) size: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choice {
    pub(crate) id: String,
    pub(crate) reason: &'static str,
    pub(crate) seconds: f64,
}

pub(crate) fn blend(old: Option<f64>, new: f64) -> Option<f64> {
    Some(old.map_or(new, |old| old * 0.7 + new * 0.3))
}

fn texts(data: &Value) -> impl Iterator<Item = &str> {
    data["messages"].as_array().into_iter().flatten().flat_map(
        |message| match &message["content"] {
            Value::String(text) => vec![text.as_str()],
            Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
            _ => vec![],
        },
    )
}

pub(crate) fn tokens(data: &Value) -> u64 {
    let text: usize = texts(data).map(str::len).sum();
    let tools = data["tools"]
        .as_array()
        .filter(|t| !t.is_empty())
        .map_or(0, |t| json!(t).to_string().len());
    (text + tools) as u64 / 4
}

pub(crate) fn task(data: &Value) -> &'static str {
    let messages = data["messages"].as_array();
    let image = messages.into_iter().flatten().any(|m| {
        m["content"].as_array().is_some_and(|parts| {
            parts
                .iter()
                .any(|p| matches!(p["type"].as_str(), Some("image_url" | "input_image")))
        })
    });
    if image {
        return "vision";
    }
    if data["tools"].as_array().is_some_and(|t| !t.is_empty()) {
        return "tools";
    }
    if tokens(data) > LONG {
        return "long";
    }
    let last = texts(data).last().unwrap_or_default();
    let signs = [
        "```",
        "();",
        "fn ",
        "def ",
        "class ",
        "#include",
        "SELECT ",
        "Traceback",
    ];
    if signs.iter().any(|sign| last.contains(sign)) {
        "code"
    } else {
        "chat"
    }
}

impl Learned {
    pub(crate) fn tally(&mut self, task: &str, id: &str) -> &mut Tally {
        self.tasks
            .entry(task.into())
            .or_default()
            .entry(id.into())
            .or_default()
    }

    pub(crate) fn prefer(&mut self, task: &str, id: &str, weight: f64) {
        for tally in self.tasks.entry(task.into()).or_default().values_mut() {
            tally.liked *= 0.97;
            tally.disliked *= 0.97;
        }
        let tally = self.tally(task, id);
        if weight > 0. {
            tally.liked += weight;
        } else {
            tally.disliked -= weight;
        }
    }

    pub(crate) fn pace(&mut self, id: &str) -> &mut Pace {
        self.pace.entry(id.into()).or_default()
    }

    fn typical(&self, pick: impl Fn(&Pace) -> Option<f64>) -> Option<f64> {
        let mut known: Vec<_> = self.pace.values().filter_map(pick).collect();
        known.sort_by(f64::total_cmp);
        known.get(known.len() / 2).copied()
    }

    fn seconds(&self, c: &Candidate, input: u64) -> f64 {
        let pace = self.pace.get(&c.id).cloned().unwrap_or_default();
        let rate = pace
            .rate
            .or_else(|| self.typical(|p| p.rate))
            .unwrap_or(20.);
        let prompt = pace
            .prompt
            .or_else(|| self.typical(|p| p.prompt))
            .unwrap_or(500.);
        let load = if c.ready {
            0.
        } else {
            pace.load
                .unwrap_or_else(|| 5. + c.size.unwrap_or(8 << 30) as f64 / 1e9)
        };
        load + input as f64 / prompt.max(1.) + ANSWER / rate.max(0.1)
    }

    fn appeal(&self, task: &str, id: &str) -> f64 {
        let Some(t) = self.tasks.get(task).and_then(|models| models.get(id)) else {
            return 0.;
        };
        ((1. + t.liked) / (1. + t.disliked)).ln() + 2. * ((1. + t.ok) / (1. + t.ok + t.failed)).ln()
    }

    pub(crate) fn rank(
        &self,
        task: &str,
        input: u64,
        answer: u64,
        previous: Option<&str>,
        candidates: &[Candidate],
    ) -> Vec<Choice> {
        let fits = |c: &&Candidate| c.context.is_none_or(|n| input + answer <= n);
        let mut pool: Vec<_> = candidates.iter().filter(fits).collect();
        let narrowed = pool.len() == 1 && candidates.len() > 1;
        if pool.is_empty() {
            pool = candidates.iter().collect();
            pool.sort_by_key(|c| std::cmp::Reverse(c.context));
            pool.truncate(1);
        }
        let quickest = pool
            .iter()
            .map(|c| self.seconds(c, input))
            .fold(f64::INFINITY, f64::min);
        let mut rows: Vec<_> = pool
            .iter()
            .map(|c| {
                let seconds = self.seconds(c, input);
                let appeal = self.appeal(task, &c.id);
                let same = previous == Some(c.id.as_str());
                let score = appeal - (1. + seconds / 10.).ln() + if same { 0.7 } else { 0. };
                let reason = if same {
                    "conversation"
                } else if narrowed {
                    "context"
                } else if appeal > 0.3 {
                    "preferred"
                } else if seconds <= quickest
                    && self.pace.get(&c.id).is_some_and(|p| p.rate.is_some())
                {
                    "fastest"
                } else if c.ready {
                    "ready"
                } else {
                    "available"
                };
                (
                    score,
                    Choice {
                        id: c.id.clone(),
                        reason,
                        seconds,
                    },
                )
            })
            .collect();
        rows.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        rows.into_iter().map(|(_, choice)| choice).collect()
    }
}
