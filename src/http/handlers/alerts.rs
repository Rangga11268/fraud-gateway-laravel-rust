use laravel::model::update;
use laravel::prelude::*;

use crate::models::FraudAlert;

#[laravel::query]
pub struct AlertFilters {
    pub status: Option<String>,
    pub decision: Option<String>,
    pub account_id: Option<String>,
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u32,
    #[default = 20]
    #[validate(min_value(1), max_value(100))]
    pub per_page: u32,
}

#[laravel::input]
#[validate(anyone)]
pub struct UpdateAlertInput {
    #[validate(required, one_of("OPEN", "CONFIRMED_FRAUD", "FALSE_POSITIVE"))]
    pub status: String,
}

pub async fn index(Query(filters): Query<AlertFilters>) -> laravel::Result<impl IntoResponse> {
    let mut query = FraudAlert::query();

    if let Some(status) = filters.status {
        query = query.filter(FraudAlert::status.eq(status));
    }
    if let Some(decision) = filters.decision {
        query = query.filter(FraudAlert::decision.eq(decision));
    }
    if let Some(account_id) = filters.account_id {
        query = query.filter(FraudAlert::account_id.eq(account_id));
    }

    let alerts = query
        .order_by(FraudAlert::created_at.desc())
        .order_by(FraudAlert::id.desc())
        .paginate(filters.per_page as u64)
        .page(filters.page as u64)
        .await?;

    Ok(Json(alerts))
}

pub async fn update(
    Params(id): Params<i64>,
    Valid(input): Valid<UpdateAlertInput>,
) -> laravel::Result<impl IntoResponse> {
    let mut alert = FraudAlert::find_or_fail(id).await?;
    update!(alert { status: input.status }).await?;

    Ok(Json(alert))
}
