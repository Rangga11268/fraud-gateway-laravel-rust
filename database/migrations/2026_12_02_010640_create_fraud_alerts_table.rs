use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("fraud_alerts", |table| {
            table.id();
            table
                .foreign_id("transaction_id")
                .constrained()
                .cascade_on_delete();
            table.string("account_id").index();
            table.string("decision").length(16);
            table.jsonb("reason_codes").default("[]");
            table.string("status").length(24).default("OPEN").index();
            table.timestamp("created_at").use_current().index();
            table.timestamp("updated_at").use_current();
        })
        .await
}
