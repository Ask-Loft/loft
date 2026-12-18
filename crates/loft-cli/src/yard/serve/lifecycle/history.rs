//! Only fixed categories and numeric metadata enter the shared failure history.
use super::{Failure, Started};
use crate::machine::version::VERSION;
use loft_ports::clock::{Clock as _, SystemClock};
use serde::{Deserialize, Serialize};
use yardlog_store::home::{Home, HomeFile};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Running,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Operation {
    Start,
    Recover,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Category {
    Bind,
    Stop,
    Storage,
    Launch,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    first: u64,
    last: u64,
    count: u64,
    version: String,
    port: u16,
    operation: Operation,
    outcome: Outcome,
    category: Option<Category>,
}

pub(super) struct History(Vec<Entry>);

impl History {
    pub(super) fn read(home: &Home) -> Self {
        Self(
            home.read(HomeFile::History)
                .ok()
                .flatten()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or_default(),
        )
    }

    pub(super) fn delayed(&self) -> bool {
        let Some(last) = self.0.last() else {
            return false;
        };
        let count = self
            .0
            .iter()
            .rev()
            .take_while(|item| item.outcome == Outcome::Error)
            .fold(0_u64, |sum, item| sum.saturating_add(item.count));
        count > 0
            // Retry windows span processes and must advance even in reproducible builds.
            && SystemClock::default()
                .now()
                .is_ok_and(|now| now >= last.last && now < last.last.saturating_add(delay(count)))
    }

    pub(super) fn allow(&self, port: u16, automatic: bool) -> Result<(), Failure> {
        if automatic && self.delayed() {
            return Err(Failure::one(
                "port",
                format!(
                    "Yard startup on port {port} is waiting to retry. Run `loft yard doctor` or `loft yard start` to retry now."
                ),
            ));
        }
        Ok(())
    }

    pub(super) fn launch_failed(self, home: &Home, port: u16, automatic: bool) {
        self.append(home, port, automatic, Some(Category::Launch));
    }

    pub(super) fn record(
        self,
        home: &Home,
        port: u16,
        automatic: bool,
        result: &Result<Started, Failure>,
    ) {
        let category = match result {
            Ok(Started::Stopped) => return,
            Ok(Started::Serving(_, _, fields)) if fields["restored"] == true => {
                Some(Category::Bind)
            }
            Ok(_) => None,
            Err(Failure::Stopped(stop)) => Some(match stop.errors[0]["kind"].as_str() {
                Some("port") => Category::Bind,
                Some("stop") => Category::Stop,
                _ => Category::Storage,
            }),
            Err(_) => Some(Category::Launch),
        };
        self.append(home, port, automatic, category);
    }

    fn append(mut self, home: &Home, port: u16, automatic: bool, category: Option<Category>) {
        let Ok(now) = SystemClock::default().now() else {
            return;
        };
        let operation = if automatic {
            Operation::Recover
        } else {
            Operation::Start
        };
        let outcome = if category.is_some() {
            Outcome::Error
        } else {
            Outcome::Running
        };
        if let Some(last) = self.0.last_mut()
            && last.category == category
            && last.port == port
            && last.version == VERSION
        {
            last.last = now;
            last.count = last.count.saturating_add(1);
        } else {
            self.0.push(Entry {
                first: now,
                last: now,
                count: 1,
                version: VERSION.to_owned(),
                port,
                operation,
                outcome,
                category,
            });
        }
        self.0.drain(..self.0.len().saturating_sub(20));
        if let Ok(bytes) = serde_json::to_vec(&self.0) {
            let _ = home.write(HomeFile::History, &bytes);
        }
    }
}

fn delay(count: u64) -> u64 {
    (5_u64 << count.saturating_sub(1).min(4)).min(60)
}

/// Render only the bounded, typed fields. Never replay a log or an arbitrary version string.
pub(in crate::yard) fn recent_history(home: &Home) -> Option<(bool, String)> {
    let Some(bytes) = home.read(HomeFile::History).ok()? else {
        return Some((false, String::new()));
    };
    let entries: Vec<Entry> = serde_json::from_slice(&bytes).ok()?;
    let failed = entries.last().is_some_and(|e| e.outcome == Outcome::Error);
    let summary = entries
        .iter()
        .rev()
        .take(5)
        .map(|e| {
            let operation = match e.operation {
                Operation::Start => "start",
                Operation::Recover => "recovery",
            };
            let result = match e.category {
                Some(Category::Launch) => "launch failed",
                Some(Category::Bind) => "bind failed",
                Some(Category::Stop) => "stop failed",
                Some(Category::Storage) => "storage failed",
                None => "running",
            };
            format!(
                "{operation} on port {} at {} (Unix seconds), {result} ({} attempts).",
                e.port, e.last, e.count
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some((failed, summary))
}

#[cfg(test)]
mod tests {
    #[test]
    fn consecutive_failures_double_the_delay_up_to_one_minute() {
        assert_eq!(
            [1, 2, 3, 4, 5, 6, u64::MAX].map(super::delay),
            [5, 10, 20, 40, 60, 60, 60]
        );
    }
}
