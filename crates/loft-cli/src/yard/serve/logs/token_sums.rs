//! Yard Log's token sums as the page shows them, summed from every session's totals file by the
//! rules of Yard Log's model: in all, by stage and within each stage by subagent, under no stage,
//! by session, by agent, model and provider, and by submission, with every other count the hosts
//! reported; and for an Assembly by station and cycle, task, gate and gate round, spec node, and
//! each agent apart. What the sessions spent before Yard Log kept their first event is summed
//! apart, for each agent, and added to no other sum; the requests not counted are summed by their
//! number. A T3 delegate, the main agent of its own totals file, is summed as a subagent. Each
//! totals file is summed as it gives its counts, whatever its host; one of a newer
//! totals format is left out, and makes the sums partial, as requests not counted do.

mod apart;
mod delegates;
pub mod placing;

use std::cmp::Reverse;

use serde_json::{Value, json};
use yardlog::session::others::Others;
use yardlog::session::totals::TotalsFormat;
use yardlog::session::usage::Counts;

/// The model or provider an agent's row names where its host reported none.
const UNKNOWN: &str = "unknown";

/// The sums of `files`, the totals files as JSON, with `activities` the activity files: a session
/// that kept activity and no totals file makes the sums partial.
pub fn sums(files: &[Value], activities: &[Value]) -> Value {
    let mut sums = Sums::default();
    for file in files {
        if TotalsFormat::of(file).is_some_and(TotalsFormat::is_known) {
            sums.add(&delegates::as_subagent(file));
        } else {
            sums.all.get_or_insert_default().add(Counts::unreported());
        }
    }
    for activity in activities {
        let counted = sums.sessions.iter().any(|session| {
            Some(session.host.as_str()) == activity["host"].as_str()
                && Some(session.id.as_str()) == activity["session"].as_str()
        });
        if !counted {
            sums.all.get_or_insert_default().add(Counts::unreported());
        }
    }
    let mut sums = sums.json();
    delegates::name(&mut sums, files);
    sums
}

#[derive(Default)]
struct Sums {
    all: Option<Counts>,
    others: Others,
    no_stage: Option<Counts>,
    stages: Vec<Stage>,
    submissions: Vec<(String, Counts)>,
    agents: Vec<Agent>,
    sessions: Vec<Session>,
    placing: placing::Placing,
    apart: apart::Apart,
    before: apart::Apart,
    not_counted: u64,
}

struct Stage {
    key: String,
    tokens: Counts,
    /// Each subagent that worked for the stage, by its session, its id and its type, with its
    /// counts within the stage's.
    agents: Vec<(Subagent, Counts)>,
}

/// A subagent, by its session, its id and its type.
#[derive(PartialEq, Eq)]
struct Subagent {
    session: String,
    id: String,
    kind: String,
}

struct Agent {
    host: String,
    who: String,
    model: String,
    provider: String,
    tokens: Counts,
    others: Others,
}

struct Session {
    host: String,
    host_version: Option<String>,
    id: String,
    first_ended: Option<String>,
    last_ended: Option<String>,
    tokens: Counts,
}

/// The other counts a totals file's entry holds, none where it holds none.
fn others_of(entry: &Value) -> Others {
    entry
        .get("others")
        .map(Others::from_fields)
        .unwrap_or_default()
}

impl Sums {
    fn add(&mut self, file: &Value) {
        let host = file["host"].as_str().unwrap_or_default();
        let tokens = Counts::from_fields(&file["tokens"]);
        self.all.get_or_insert_default().add(tokens);
        self.others.add(&others_of(file));
        self.placing.add(file);
        self.apart.add(file, "agents");
        self.before.add(file, "before");
        self.not_counted = self
            .not_counted
            .saturating_add(file["notCounted"].as_u64().unwrap_or(0));
        let session = file["session"].as_str().unwrap_or_default();
        // A file that keeps no counts under no stage counted nothing there: a measured zero
        // of each counter it reports.
        let no_stage = match file.get("noStage") {
            Some(value) => Counts::from_fields(value),
            None => Counts::from_fields(&zeros(&tokens.json())),
        };
        self.no_stage.get_or_insert_default().add(no_stage);
        for stage in array(file, "stages") {
            let Some(key) = stage["stage"].as_str() else {
                continue;
            };
            let at = self.stage(key);
            at.tokens.add(Counts::from_fields(stage));
            let subagents = array(stage, "agents").filter(|agent| agent["agent"] != "main");
            for agent in subagents {
                let subagent = Subagent {
                    session: session.to_owned(),
                    id: agent["agent"].as_str().unwrap_or_default().to_owned(),
                    kind: agent["type"].as_str().unwrap_or("subagent").to_owned(),
                };
                let tokens = Counts::from_fields(agent);
                match at.agents.iter_mut().find(|(held, _)| *held == subagent) {
                    Some((_, held)) => held.add(tokens),
                    None => at.agents.push((subagent, tokens)),
                }
            }
        }
        for submission in array(file, "submissions") {
            if let Some(key) = submission["submission"].as_str() {
                add_to(&mut self.submissions, key, Counts::from_fields(submission));
            }
        }
        for agent in array(file, "agents") {
            let who = if agent["agent"] == "main" {
                "main agent"
            } else {
                agent["type"].as_str().unwrap_or("subagent")
            };
            let model = agent["model"].as_str().unwrap_or(UNKNOWN);
            let provider = agent["provider"].as_str().unwrap_or(UNKNOWN);
            let summed = self.agent(host, who, (model, provider));
            summed.tokens.add(Counts::from_fields(agent));
            summed.others.add(&others_of(agent));
        }
        let text = |name: &str| file[name].as_str().map(ToOwned::to_owned);
        self.sessions.push(Session {
            host: host.to_owned(),
            host_version: text("hostVersion"),
            id: file["session"].as_str().unwrap_or_default().to_owned(),
            first_ended: text("firstEnded"),
            last_ended: text("lastEnded"),
            tokens,
        });
    }

    fn stage(&mut self, key: &str) -> &mut Stage {
        let at = self.stages.iter().position(|stage| stage.key == key);
        let at = at.unwrap_or_else(|| {
            self.stages.push(Stage {
                key: key.to_owned(),
                tokens: Counts::default(),
                agents: Vec::new(),
            });
            self.stages.len() - 1
        });
        &mut self.stages[at]
    }

    /// The row of the agent `who` of `host` on a model with its provider.
    fn agent(&mut self, host: &str, who: &str, (model, provider): (&str, &str)) -> &mut Agent {
        let at = self.agents.iter().position(|agent| {
            agent.host == host
                && agent.who == who
                && agent.model == model
                && agent.provider == provider
        });
        let at = at.unwrap_or_else(|| {
            self.agents.push(Agent {
                host: host.to_owned(),
                who: who.to_owned(),
                model: model.to_owned(),
                provider: provider.to_owned(),
                tokens: Counts::default(),
                others: Others::default(),
            });
            self.agents.len() - 1
        });
        &mut self.agents[at]
    }

    fn json(mut self) -> Value {
        let named = |list: &[(String, Counts)], name: &str| -> Vec<Value> {
            list.iter()
                .map(|(key, counts)| json!({ name: key, "tokens": counts.json() }))
                .collect()
        };
        for stage in &mut self.stages {
            stage
                .agents
                .sort_by_key(|(_, counts)| Reverse(counts.total()));
        }
        // The Claude Code main agent first, then the most tokens first.
        let main = |agent: &Agent| {
            agent.host == yardlog::actor::act::CLAUDE_CODE && agent.who == "main agent"
        };
        self.agents.sort_by(|a, b| {
            main(b)
                .cmp(&main(a))
                .then(b.tokens.total().cmp(&a.tokens.total()))
        });
        self.sessions
            .sort_by(|a, b| a.first_ended.cmp(&b.first_ended));
        let stages: Vec<_> = self
            .stages
            .iter()
            .map(|stage| {
                let agents = stage.agents.iter().map(|(subagent, tokens)| {
                    json!({
                        "session": subagent.session,
                        "agent": subagent.id,
                        "type": subagent.kind,
                        "tokens": tokens.json(),
                    })
                });
                json!({
                    "stage": stage.key,
                    "tokens": stage.tokens.json(),
                    "agents": agents.collect::<Vec<_>>(),
                })
            })
            .collect();
        let agents: Vec<_> = self
            .agents
            .iter()
            .map(|agent| {
                let who = if agent.host == yardlog::actor::act::CLAUDE_CODE {
                    agent.who.clone()
                } else {
                    format!("{} {}", agent.host, agent.who)
                };
                json!({
                    "who": who,
                    "model": agent.model,
                    "provider": agent.provider,
                    "tokens": agent.tokens.json(),
                    "others": agent.others.json(),
                })
            })
            .collect();
        let sessions: Vec<_> = self.sessions.iter().map(Session::json).collect();
        let sum = |counts: Option<Counts>| counts.map_or_else(|| json!({}), Counts::json);
        let mut sums = json!({
            "all": sum(self.all),
            "others": self.others.json(),
            "noStage": sum(self.no_stage),
            "stages": stages,
            "submissions": named(&self.submissions, "submission"),
            "agents": agents,
            "sessions": sessions,
            "partial": self.all.is_some_and(Counts::partial) || self.not_counted > 0,
            "counted": self.all.is_some_and(Counts::measured),
            "agentsApart": self.apart.json(),
            "before": self.before.json(),
            "notCounted": self.not_counted,
        });
        self.placing.json(&mut sums);
        sums
    }
}

impl Session {
    fn json(&self) -> Value {
        let mut session = json!({
            "host": self.host,
            "session": self.id,
            "tokens": self.tokens.json(),
        });
        if let Some(at) = &self.first_ended {
            session["firstEnded"] = json!(at);
        }
        if let Some(at) = &self.last_ended {
            session["lastEnded"] = json!(at);
        }
        if let Some(version) = &self.host_version {
            session["hostVersion"] = json!(version);
        }
        session
    }
}

/// A measured zero of each counter `counts` holds.
fn zeros(counts: &Value) -> Value {
    let fields = counts.as_object().into_iter().flatten();
    let zeros = fields
        .filter(|(name, _)| yardlog::session::usage::COUNTERS.contains(&name.as_str()))
        .map(|(name, _)| (name.clone(), json!(0)));
    Value::Object(zeros.collect())
}

fn array<'a>(value: &'a Value, name: &str) -> impl Iterator<Item = &'a Value> {
    value[name].as_array().into_iter().flatten()
}

fn add_to(list: &mut Vec<(String, Counts)>, key: &str, counts: Counts) {
    if let Some((_, held)) = list.iter_mut().find(|(held, _)| held == key) {
        held.add(counts);
        return;
    }
    let mut sum = Counts::default();
    sum.add(counts);
    list.push((key.to_owned(), sum));
}

#[cfg(test)]
mod tests;
