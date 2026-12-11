use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::Value;

/// A listing row's `caller` (`hrafnar man tree`, "Who sent a launch").
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Caller {
    /// Absent or null: hrafnar does not know.
    #[default]
    Unknown,
    /// The session's main conversation.
    Main {
        session: String,
        agent_type: Option<String>,
    },
    /// An Agent-tool subagent; `agent_id` is its stream's handle.
    Agent {
        session: String,
        agent_id: String,
        agent_type: Option<String>,
        /// The stream's description, when the queried session has it.
        description: Option<String>,
    },
    /// More than one Bash call named the launch's id.
    Ambiguous { session: String },
}

impl Caller {
    /// Strict: an unknown kind or a missing required field fails, like any
    /// other malformed hrafnar JSON.
    pub(crate) fn parse(row: &Value) -> Result<Caller> {
        let c = match row.get("caller") {
            None | Some(Value::Null) => return Ok(Caller::Unknown),
            Some(c) => c,
        };
        let need = |k: &str| {
            c.get(k)
                .and_then(Value::as_str)
                .map(str::to_string)
                .with_context(|| format!("hrafnar listed a caller without `{k}`: {row}"))
        };
        let optional = |k: &str| match c.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(_) => bail!("hrafnar listed a caller whose `{k}` is not a string: {row}"),
        };
        Ok(match need("kind")?.as_str() {
            "main" => Caller::Main {
                session: need("session")?,
                agent_type: optional("agent_type")?,
            },
            "agent" => Caller::Agent {
                session: need("session")?,
                agent_id: need("agent_id")?,
                agent_type: optional("agent_type")?,
                description: None,
            },
            "ambiguous" => Caller::Ambiguous {
                session: need("session")?,
            },
            k => bail!("hrafnar listed a caller of unknown kind {k:?}: {row}"),
        })
    }

    fn session(&self) -> Option<&str> {
        match self {
            Caller::Unknown => None,
            Caller::Main { session, .. }
            | Caller::Agent { session, .. }
            | Caller::Ambiguous { session } => Some(session),
        }
    }

    /// The group heading for a root run of `queried`.
    pub(crate) fn heading(&self, queried: &str) -> String {
        let elsewhere = match self.session() {
            Some(s) if s != queried => format!(" in another Claude Code session, {s}"),
            _ => String::new(),
        };
        match self {
            Caller::Unknown => {
                "from the session or a subagent of it (launcher not recorded)".to_string()
            }
            Caller::Main { .. } => format!("from the session's main conversation{elsewhere}"),
            Caller::Agent {
                agent_id,
                description,
                ..
            } => match description {
                Some(d) => format!("from subagent {agent_id} ({d}){elsewhere}"),
                None => format!("from subagent {agent_id}{elsewhere}"),
            },
            Caller::Ambiguous { .. } => {
                format!("from the session, launch id named by several Bash calls{elsewhere}")
            }
        }
    }
}
