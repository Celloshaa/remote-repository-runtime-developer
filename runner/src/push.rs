use serde::Serialize;
use std::time::Duration;

const CHANNEL_TOKEN_FILE: &str = "server-channel.token";
const TRANSPORT_TOKEN_HEADER: &str = "X-Developer-Transport-Token";

#[derive(Clone, Copy)]
pub(crate) enum PushKind {
    TurnStarted,
    TurnCompleted,
    OwnerInputRequired,
    ModelResponded,
}

impl PushKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::TurnStarted => "turn.started",
            Self::TurnCompleted => "turn.completed",
            Self::OwnerInputRequired => "owner.input_required",
            Self::ModelResponded => "model.responded",
        }
    }
}

#[derive(Serialize)]
struct PushEvent<'a> {
    event_id: &'a str,
    kind: &'a str,
    project: &'a str,
    summary: &'a str,
    branch: Option<&'a str>,
    conversation_id: &'a str,
    turn_id: &'a str,
}

pub(crate) fn review_event_id(kind: PushKind, turn_id: &str, review_of: &str) -> String {
    format!(
        "{}:{turn_id}:{}",
        kind.as_str(),
        crate::activity::hash(review_of.as_bytes())
    )
}

pub(crate) fn turn_event_id(kind: PushKind, turn_id: &str, suffix: Option<&str>) -> String {
    match suffix {
        Some(value) => format!("{}:{turn_id}:{value}", kind.as_str()),
        None => format!("{}:{turn_id}", kind.as_str()),
    }
}

pub(crate) fn publish(
    runner: &crate::server::Runner,
    project: &str,
    conversation_id: &str,
    turn_id: &str,
    kind: PushKind,
    event_id: String,
    summary: &str,
    branch: Option<&str>,
) {
    let Some(origin) = runner.public_origin() else {
        return;
    };
    let slug = runner.slug.clone();
    let config_dir = runner.config_dir.clone();
    let project = if project.trim().is_empty() {
        "workspace".to_owned()
    } else {
        project.chars().take(200).collect()
    };
    let summary: String = summary.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(360).collect();
    let branch = branch.map(str::to_owned);
    let conversation_id = conversation_id.to_owned();
    let turn_id = turn_id.to_owned();
    let kind = kind.as_str();

    tokio::spawn(async move {
        let token = match tokio::fs::read_to_string(config_dir.join(CHANNEL_TOKEN_FILE)).await {
            Ok(value) if !value.trim().is_empty() => value.trim().to_owned(),
            _ => return,
        };
        let builder = match crate::network::client_builder(&config_dir) {
            Ok(builder) => builder,
            Err(error) => {
                eprintln!("Developer push publisher unavailable: {error:#}");
                return;
            }
        };
        let client = match builder
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()
        {
            Ok(client) => client,
            Err(error) => {
                eprintln!("Developer push HTTP client could not be built: {error}");
                return;
            }
        };
        let event = PushEvent {
            event_id: &event_id,
            kind,
            project: &project,
            summary: &summary,
            branch: branch.as_deref(),
            conversation_id: &conversation_id,
            turn_id: &turn_id,
        };
        let url = format!("{}/r/{slug}/push/event", origin.trim_end_matches('/'));
        match client
            .post(url)
            .header(TRANSPORT_TOKEN_HEADER, token)
            .json(&event)
            .send()
            .await
        {
            Ok(response) if response.status().is_success() => {}
            Ok(response) => eprintln!(
                "Developer push publisher rejected by Edge with status {}",
                response.status()
            ),
            Err(error) => eprintln!("Developer push publisher delivery failed: {error}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_event_ids_are_deterministic_and_bounded() {
        let first = review_event_id(PushKind::OwnerInputRequired, "turn-id", "request:abc");
        let second = review_event_id(PushKind::OwnerInputRequired, "turn-id", "request:abc");
        assert_eq!(first, second);
        assert!(first.starts_with("owner.input_required:turn-id:"));
        assert!(first.len() < 160);

        assert_eq!(
            turn_event_id(PushKind::TurnStarted, "turn-id", None),
            "turn.started:turn-id"
        );
        assert_eq!(
            turn_event_id(PushKind::TurnCompleted, "turn-id", Some("completed")),
            "turn.completed:turn-id:completed"
        );
    }
}
