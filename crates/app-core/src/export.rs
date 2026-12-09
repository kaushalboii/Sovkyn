use crate::models::{CoreError, Expense, SovkynVault};

/// Serializes the entire vault into pretty-printed JSON for local backup.
pub fn export_vault_json(vault: &SovkynVault) -> Result<String, CoreError> {
    Ok(serde_json::to_string_pretty(vault)?)
}

/// Parses and validates a JSON vault backup before restoring.
pub fn import_vault_json(raw_json: &str) -> Result<SovkynVault, CoreError> {
    let mut vault: SovkynVault = serde_json::from_str(raw_json)?;
    if vault.schema_version == 0 {
        vault.schema_version = SovkynVault::CURRENT_SCHEMA_VERSION;
    }
    for exp in &vault.expenses {
        exp.validate()?;
    }
    for todo in &vault.todos {
        todo.validate()?;
    }
    Ok(vault)
}

/// Exports expenses to RFC 4180 CSV with exact rupees formatted to 2 decimal places.
pub fn export_expenses_csv(expenses: &[Expense]) -> String {
    let mut out = String::from("id,date,kind,title,category,payment_method,amount_inr,note\n");
    for exp in expenses {
        let rupees = exp.amount_paise / 100;
        let paise = exp.amount_paise.abs() % 100;
        let row = [
            csv_cell(&exp.id),
            csv_cell(&exp.date),
            csv_cell(exp.kind.as_str()),
            csv_cell(&exp.title),
            csv_cell(&exp.category),
            csv_cell(exp.payment_method.label()),
            format!("{rupees}.{paise:02}"),
            csv_cell(&exp.note),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

/// Exports all to-dos to RFC 4180 CSV.
pub fn export_todos_csv(vault: &SovkynVault) -> String {
    let mut out = String::from("id,title,priority,due_date,completed,recurrence,category,notes\n");
    for t in &vault.todos {
        let row = [
            csv_cell(&t.id),
            csv_cell(&t.title),
            csv_cell(t.priority.as_str()),
            csv_cell(t.due_date.as_deref().unwrap_or("")),
            t.completed.to_string(),
            csv_cell(t.recurrence.as_str()),
            csv_cell(&t.category),
            csv_cell(&t.notes),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn csv_cell(raw: &str) -> String {
    if raw.contains(',') || raw.contains('"') || raw.contains('\n') || raw.contains('\r') {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PaymentMethod, TransactionKind};

    #[test]
    fn json_and_csv_roundtrip_work() {
        let mut vault = SovkynVault::new_default();
        vault.expenses.push(Expense {
            id: "e1".into(),
            title: "Lunch, Masala Dosa".into(),
            amount_paise: 12_550,
            kind: TransactionKind::Expense,
            category: "Food & Tea".into(),
            payment_method: PaymentMethod::Upi,
            date: "2026-12-10".into(),
            note: "With \"extra\" chutney".into(),
            created_at: "".into(),
            updated_at: "".into(),
        });

        let json = export_vault_json(&vault).unwrap();
        let restored = import_vault_json(&json).unwrap();
        assert_eq!(restored.expenses.len(), 1);
        assert_eq!(restored.expenses[0].amount_paise, 12_550);

        let csv = export_expenses_csv(&vault.expenses);
        assert!(csv.contains("\"Lunch, Masala Dosa\""));
        assert!(csv.contains("125.50"));
        assert!(csv.contains("\"With \"\"extra\"\" chutney\""));
    }
}
