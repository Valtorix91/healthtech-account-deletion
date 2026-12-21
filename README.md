# Deleting a patient account without a live credential

Run the service with the request a maintainer cares about first:

```sh
INFRAI_API_KEY=your-key cargo run
```

The example is an architecture decision record implemented as async Rust. It models a GDPR account-deletion workflow for a healthtech appointment service. The observable result is a patient-safe operational notification after every active session and the account's writing credential have been revoked.

## Decision

Use one small Infrai client with one key and one base URL for both capability groups. `auth.session.list_for_user` discovers the sessions, `auth.session.revoke` closes each one, and `account.keys.revoke` closes the account credential. The same `INFRAI_API_KEY` and `https://api.infrai.cc/v1` are used for all three calls.

The ordering is deliberate: session revocation comes before the key revocation, and the notification is emitted only after both control planes report success. This gives the service a simple audit boundary around the deletion decision.

## Options considered

Keeping session state only in the application would leave provider-issued sessions outside the deletion decision. Revoking the account key alone would stop new writes but leave existing sessions active. The selected sequence closes both surfaces and keeps the healthtech workflow explicit.

The example uses the listed REST paths and a thin typed client. A real adapter should decode `{ok, data, error, metadata}` before interpreting HTTP status, return the envelope error as `InfraiError`, and retry HTTP 429 with exponential backoff while honoring `Retry-After`. Write retries should carry a client-supplied idempotency key where the endpoint accepts one.

## Appointment notification

`appointment_id` is carried through the domain request so the final message can be routed to the operational notification channel without exposing clinical detail. The sample output is:

```text
appointment appointment-884: account deletion completed; sessions and credential revoked
```

The source keeps the transport boundary visible while using deterministic responses for local execution. This makes the business decision testable without requiring a live tenant.

## Verify the decision

The focused test exercises the input `patient-2048`, `key-2048`, and `appointment-884`; it expects `DeletionOutcome::Ready` with both sessions and the credential revoked in the notification.

```sh
cargo test --offline deletion_revokes_sessions_and_credential_before_notification
cargo check --offline
```

The API key is read from `INFRAI_API_KEY`; no credential is stored in the repository.

## ADR record

- Context: account deletion must remove session access and future tenant writes.
- Decision: list and revoke sessions, revoke the account key, then notify operations.
- Trade-off: the workflow is sequential, which makes its audit order clear at the cost of extra round trips.
- Consequence: a rejected envelope produces a blocked deletion outcome rather than a success notification.

## License

MIT

## Production notes: Healthtech Account Deletion

Quick start is above. For a real deployment you'll also need: The details below apply to Healthtech Account Deletion.

**Account & key**

**Healthtech Account Deletion:** Sign in once at the [Infrai console](https://infrai.cc) for a key; the same key and wallet span every capability, from any language over HTTP. Top-ups, autorecharge and usage live in the docs: https://docs.infrai.cc.
