use laravel::db::Json;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::Transaction;

#[model]
pub struct FraudAlert {
    pub id: i64,
    pub transaction_id: i64,
    pub account_id: String,
    pub decision: String,
    #[default]
    pub reason_codes: Json<Vec<String>>,
    #[default]
    pub status: String,
    #[default]
    pub created_at: Timestamp,
    #[default]
    pub updated_at: Timestamp,

    #[belongs_to]
    pub transaction: BelongsTo<Transaction>,
}
