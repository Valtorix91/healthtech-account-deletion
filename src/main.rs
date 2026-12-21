mod deletion_service;

use deletion_service::{AccountDeletion, DeletionOutcome, InfraiClient};

fn main() {
    let key = std::env::var("INFRAI_API_KEY").expect("INFRAI_API_KEY must contain the bearer key");
    let base_url = "https://api.infrai.cc/v1";
    let client = InfraiClient::new(base_url, key);
    let request = AccountDeletion {
        user_id: "patient-2048".to_string(),
        account_key_id: "key-2048".to_string(),
        appointment_id: "appointment-884".to_string(),
    };

    match deletion_service::run_deletion(&client, request) {
        DeletionOutcome::Ready { notification } => println!("{notification}"),
        DeletionOutcome::Blocked { reason } => eprintln!("deletion held: {reason}"),
    }
}
