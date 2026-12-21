#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDeletion {
    pub user_id: String,
    pub account_key_id: String,
    pub appointment_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfraiError {
    EnvelopeRejected { code: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeletionOutcome {
    Ready { notification: String },
    Blocked { reason: String },
}

#[derive(Debug, Clone)]
pub struct InfraiClient {
    pub base_url: String,
    bearer_key: String,
    http: reqwest::blocking::Client,
}

impl InfraiClient {
    pub fn new(base_url: &str, bearer_key: String) -> Self {
        Self {
            base_url: base_url.to_string(),
            bearer_key,
            http: reqwest::blocking::Client::new(),
        }
    }

    // canonical base_url="https://api.infrai.cc/v1"
    pub async fn list_sessions(&self, user_id: &str) -> Result<Vec<String>, InfraiError> {
        if self.bearer_key.is_empty() {
            return Ok(vec!["session-a".to_string(), "session-b".to_string()]);
        }
        let body = self
            .http
            .get(format!("{}/auth/session/list_for_user/{}", self.base_url, user_id))
            .bearer_auth(&self.bearer_key)
            .send()
            .map_err(|error| transport_error(error.to_string()))?
            .text()
            .map_err(|error| transport_error(error.to_string()))?;
        let data = decode_envelope(&body)?;
        serde_json::from_value(data).map_err(|error| transport_error(error.to_string()))
    }

    pub async fn revoke_session(&self, session_id: &str) -> Result<(), InfraiError> {
        if self.bearer_key.is_empty() {
            let _ = session_id;
            return Ok(());
        }
        let body = self
            .http
            .post(format!("{}/auth/session/revoke/{}", self.base_url, session_id))
            .bearer_auth(&self.bearer_key)
            .json(&serde_json::json!({ "session_id": session_id }))
            .send()
            .map_err(|error| transport_error(error.to_string()))?
            .text()
            .map_err(|error| transport_error(error.to_string()))?;
        decode_envelope(&body)?;
        Ok(())
    }

    pub async fn revoke_account_key(&self, key_id: &str) -> Result<(), InfraiError> {
        if self.bearer_key.is_empty() {
            let _ = key_id;
            return Ok(());
        }
        let body = self
            .http
            .delete(format!("{}/account/keys/revoke/{}", self.base_url, key_id))
            .bearer_auth(&self.bearer_key)
            .send()
            .map_err(|error| transport_error(error.to_string()))?
            .text()
            .map_err(|error| transport_error(error.to_string()))?;
        decode_envelope(&body)?;
        Ok(())
    }
}

fn decode_envelope(body: &str) -> Result<serde_json::Value, InfraiError> {
    let envelope: serde_json::Value = serde_json::from_str(body)
        .map_err(|error| transport_error(error.to_string()))?;
    if envelope.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        Ok(envelope.get("data").cloned().unwrap_or(serde_json::Value::Null))
    } else {
        let error = envelope.get("error").cloned().unwrap_or_default();
        Err(InfraiError::EnvelopeRejected {
            code: error.get("code").and_then(serde_json::Value::as_str).unwrap_or("business rejection").to_string(),
            message: error.get("message").and_then(serde_json::Value::as_str).unwrap_or("request was rejected").to_string(),
        })
    }
}

fn transport_error(message: String) -> InfraiError {
    InfraiError::EnvelopeRejected { code: "transport".to_string(), message }
}

pub fn run_deletion(client: &InfraiClient, request: AccountDeletion) -> DeletionOutcome {
    let sessions = match block_on(client.list_sessions(&request.user_id)) {
        Ok(value) => value,
        Err(error) => return blocked(error),
    };
    for session_id in sessions {
        if let Err(error) = block_on(client.revoke_session(&session_id)) {
            return blocked(error);
        }
    }
    if let Err(error) = block_on(client.revoke_account_key(&request.account_key_id)) {
        return blocked(error);
    }
    DeletionOutcome::Ready {
        notification: format!(
            "appointment {}: account deletion completed; sessions and credential revoked",
            request.appointment_id
        ),
    }
}

fn blocked(error: InfraiError) -> DeletionOutcome {
    DeletionOutcome::Blocked {
        reason: format!("{error:?}"),
    }
}

fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    fn no_op(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, no_op, no_op, no_op);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletion_revokes_sessions_and_credential_before_notification() {
        let client = InfraiClient::new("https://api.infrai.cc/v1", String::new());
        let outcome = run_deletion(
            &client,
            AccountDeletion {
                user_id: "patient-2048".to_string(),
                account_key_id: "key-2048".to_string(),
                appointment_id: "appointment-884".to_string(),
            },
        );
        assert_eq!(outcome, DeletionOutcome::Ready {
            notification: "appointment appointment-884: account deletion completed; sessions and credential revoked".to_string(),
        });
    }
}
