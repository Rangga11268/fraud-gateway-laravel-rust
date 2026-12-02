use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("transactions", |table| {
            table.id();
            table.string("external_tx_id").unique();
            table.string("account_id").index();
            table.big_integer("amount_cents");
            table.string("currency").length(8);
            table.string("merchant_category");
            table.string("country_code").length(8);
            table.string("device_id");
            table.string("ip_address").length(45);
            table.double("risk_score");
            table.big_integer("expected_loss_approve_cents");
            table.big_integer("expected_loss_block_cents");
            table.string("decision").length(16).index();
            table.big_integer("latency_us");
            table.timestamp("created_at").use_current().index();
        })
        .await
}
