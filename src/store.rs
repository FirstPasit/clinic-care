use gloo::storage::{LocalStorage, Storage};
use crate::models::{Patient, TreatmentRecord, DrugItem, ClinicSettings, Expense, DrugPurchase, Appointment};

const KEY_PATIENTS: &str = "clinic_patients";
const KEY_RECORDS: &str = "clinic_records";
#[allow(dead_code)]
const KEY_LAST_HN: &str = "clinic_last_hn";
const KEY_DRUGS: &str = "clinic_drugs";
const KEY_SETTINGS: &str = "clinic_settings";
const KEY_EXPENSES: &str = "clinic_expenses";
const KEY_DRUG_PURCHASES: &str = "clinic_drug_purchases";
const KEY_APPOINTMENTS: &str = "clinic_appointments";


pub struct Store;

impl Store {
    // ========== Patients ==========
    pub fn get_patients() -> Vec<Patient> {
        LocalStorage::get(KEY_PATIENTS).unwrap_or_else(|_| Vec::new())
    }

    pub fn save_patient(patient: Patient) {
        let mut patients = Self::get_patients();
        patients.push(patient);
        let _ = LocalStorage::set(KEY_PATIENTS, patients);
    }
    
    pub fn delete_patient(patient_id: &str) {
        // 1. Delete Patient
        let patients: Vec<Patient> = Self::get_patients()
            .into_iter()
            .filter(|p| p.id != patient_id)
            .collect();
        let _ = LocalStorage::set(KEY_PATIENTS, patients);

        // 2. Delete Related Treatment Records
        let records: Vec<TreatmentRecord> = Self::get_records()
            .into_iter()
            .filter(|r| r.patient_id != patient_id)
            .collect();
        let _ = LocalStorage::set(KEY_RECORDS, records);

        // 3. Delete Related Appointments (avoid orphaned records)
        let appointments: Vec<Appointment> = Self::get_appointments()
            .into_iter()
            .filter(|a| a.patient_id != patient_id)
            .collect();
        let _ = LocalStorage::set(KEY_APPOINTMENTS, appointments);
    }
    
    pub fn update_patient(updated: Patient) {
        let mut patients = Self::get_patients();
        if let Some(pos) = patients.iter().position(|p| p.id == updated.id) {
            patients[pos] = updated;
            let _ = LocalStorage::set(KEY_PATIENTS, patients);
        }
    }
    


    // ========== Treatment Records ==========
    pub fn get_records() -> Vec<TreatmentRecord> {
        LocalStorage::get(KEY_RECORDS).unwrap_or_else(|_| Vec::new())
    }
    
    pub fn get_records_by_patient(patient_id: &str) -> Vec<TreatmentRecord> {
        Self::get_records()
            .into_iter()
            .filter(|r| r.patient_id == patient_id)
            .collect()
    }

    pub fn save_record(record: TreatmentRecord) {
        // Reduce drug stock for each prescription
        for rx in &record.prescriptions {
            Self::reduce_drug_stock_by_name(&rx.name, &rx.amount);
        }
        
        let mut records = Self::get_records();
        records.push(record);
        let _ = LocalStorage::set(KEY_RECORDS, records);
    }
    
    pub fn delete_record(record_id: &str) -> bool {
        let mut records = Self::get_records();
        if let Some(pos) = records.iter().position(|r| r.id == record_id) {
            let record = records.remove(pos);
            // Restore drug stock for each prescription
            for rx in &record.prescriptions {
                Self::increase_drug_stock_by_name(&rx.name, &rx.amount);
            }
            let _ = LocalStorage::set(KEY_RECORDS, records);
            true
        } else {
            false
        }
    }
    

    fn parse_drug_amount(amount_str: &str) -> u32 {
        let trimmed = amount_str.trim();
        let num_str: String = trimmed
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if let Ok(val) = num_str.parse::<f64>() {
            if val.is_finite() && val > 0.0 {
                return val.ceil() as u32;
            }
        }
        0
    }

    fn find_drug_index(drugs: &[DrugItem], drug_name: &str) -> Option<usize> {
        let target = drug_name.trim();
        if target.is_empty() {
            return None;
        }
        // Exact trimmed match first, fallback to case-insensitive match
        drugs
            .iter()
            .position(|d| d.name.trim() == target)
            .or_else(|| {
                let target_lower = target.to_lowercase();
                drugs.iter().position(|d| d.name.trim().to_lowercase() == target_lower)
            })
    }

    pub fn reduce_drug_stock_by_name(drug_name: &str, amount_str: &str) {
        let amount = Self::parse_drug_amount(amount_str);
        if amount == 0 { return; }
        
        let mut drugs = Self::get_drugs();
        if let Some(pos) = Self::find_drug_index(&drugs, drug_name) {
            // Use saturating_sub to prevent underflow
            drugs[pos].stock = drugs[pos].stock.saturating_sub(amount);
            let _ = LocalStorage::set(KEY_DRUGS, drugs);
        }
    }

    /// Increase drug stock by name and amount string (e.g., "10 เม็ด")
    pub fn increase_drug_stock_by_name(drug_name: &str, amount_str: &str) {
        let amount = Self::parse_drug_amount(amount_str);
        if amount == 0 { return; }
        
        let mut drugs = Self::get_drugs();
        if let Some(pos) = Self::find_drug_index(&drugs, drug_name) {
            drugs[pos].stock = drugs[pos].stock.saturating_add(amount);
            let _ = LocalStorage::set(KEY_DRUGS, drugs);
        }
    }

    


    #[allow(dead_code)]
    pub fn get_last_hn() -> u32 {
        LocalStorage::get(KEY_LAST_HN).unwrap_or(0)
    }

    pub fn set_last_hn(val: u32) {
        let _ = LocalStorage::set(KEY_LAST_HN, val);
    }

    pub fn next_hn() -> String {
        let next = Self::get_last_hn() + 1;
        Self::set_last_hn(next);
        format!("HN-{:05}", next)
    }

    // ========== Drug Inventory ==========
    pub fn get_drugs() -> Vec<DrugItem> {
        LocalStorage::get(KEY_DRUGS).unwrap_or_else(|_| Vec::new())
    }

    pub fn save_drug(drug: DrugItem) {
        let mut drugs = Self::get_drugs();
        drugs.push(drug);
        let _ = LocalStorage::set(KEY_DRUGS, drugs);
    }
    
    pub fn update_drug(updated: DrugItem) {
        let mut drugs = Self::get_drugs();
        if let Some(pos) = drugs.iter().position(|d| d.id == updated.id) {
            drugs[pos] = updated;
            let _ = LocalStorage::set(KEY_DRUGS, drugs);
        }
    }
    
    pub fn delete_drug(drug_id: &str) {
        let drugs: Vec<DrugItem> = Self::get_drugs()
            .into_iter()
            .filter(|d| d.id != drug_id)
            .collect();
        let _ = LocalStorage::set(KEY_DRUGS, drugs);
    }
    
    pub fn get_low_stock_drugs() -> Vec<DrugItem> {
        Self::get_drugs()
            .into_iter()
            .filter(|d| d.stock <= d.min_stock)
            .collect()
    }
    
    pub fn get_expiring_drugs() -> Vec<DrugItem> {
        use chrono::{Local, Duration};
        let warning_date = Local::now().naive_local().date() + Duration::days(30);
        Self::get_drugs()
            .into_iter()
            .filter(|d| {
                if let Some(exp) = d.expiry_date {
                    exp <= warning_date
                } else {
                    false
                }
            })
            .collect()
    }

    // ========== Settings ==========
    pub fn get_settings() -> ClinicSettings {
        LocalStorage::get(KEY_SETTINGS).unwrap_or_else(|_| ClinicSettings::default())
    }
    
    pub fn save_settings(settings: ClinicSettings) {
        let _ = LocalStorage::set(KEY_SETTINGS, settings);
    }

    // ========== Receipt Number ==========

    
    // ========== Statistics ==========
    pub fn get_today_revenue() -> f64 {
        use chrono::Local;
        let today = Local::now().date_naive();
        let sum: f64 = Self::get_records()
            .into_iter()
            .filter(|r| r.date.with_timezone(&Local).date_naive() == today)
            .map(|r| r.price)
            .sum();
        if sum == 0.0 || !sum.is_finite() { 0.0 } else { sum }
    }
    

    
    pub fn get_today_patient_count() -> usize {
        use chrono::Local;
        let today = Local::now().date_naive();
        Self::get_records()
            .into_iter()
            .filter(|r| r.date.with_timezone(&Local).date_naive() == today)
            .count()
    }
    
    // ========== Expenses ==========
    pub fn get_expenses() -> Vec<Expense> {
        LocalStorage::get(KEY_EXPENSES).unwrap_or_else(|_| Vec::new())
    }
    
    pub fn save_expense(expense: Expense) {
        let mut expenses = Self::get_expenses();
        expenses.push(expense);
        let _ = LocalStorage::set(KEY_EXPENSES, expenses);
    }
    
    pub fn delete_expense(expense_id: &str) {
        let expenses: Vec<Expense> = Self::get_expenses()
            .into_iter()
            .filter(|e| e.id != expense_id)
            .collect();
        let _ = LocalStorage::set(KEY_EXPENSES, expenses);
    }
    
    pub fn get_monthly_expenses(year: i32, month: u32) -> Vec<Expense> {
        use chrono::Datelike;
        Self::get_expenses()
            .into_iter()
            .filter(|e| {
                let d = e.date.with_timezone(&chrono::Local);
                d.year() == year && d.month() == month
            })
            .collect()
    }
    
    // ========== Drug Purchases ==========
    pub fn get_drug_purchases() -> Vec<DrugPurchase> {
        LocalStorage::get(KEY_DRUG_PURCHASES).unwrap_or_else(|_| Vec::new())
    }
    
    pub fn save_drug_purchase(purchase: DrugPurchase) {
        // Also increase drug stock
        let mut drugs = Self::get_drugs();
        if let Some(pos) = drugs.iter().position(|d| d.id == purchase.drug_id) {
            drugs[pos].stock += purchase.quantity;
            // Update expiry date if provided
            if purchase.expiry_date.is_some() {
                drugs[pos].expiry_date = purchase.expiry_date;
            }
            let _ = LocalStorage::set(KEY_DRUGS, drugs);
        }
        
        let mut purchases = Self::get_drug_purchases();
        purchases.push(purchase);
        let _ = LocalStorage::set(KEY_DRUG_PURCHASES, purchases);
    }
    
    pub fn get_purchases_by_drug(drug_id: &str) -> Vec<DrugPurchase> {
        Self::get_drug_purchases()
            .into_iter()
            .filter(|p| p.drug_id == drug_id)
            .collect()
    }
    
    // ========== Appointments ==========
    pub fn get_appointments() -> Vec<Appointment> {
        LocalStorage::get(KEY_APPOINTMENTS).unwrap_or_else(|_| Vec::new())
    }

    pub fn save_appointment(appointment: Appointment) {
        let mut appointments = Self::get_appointments();
        appointments.push(appointment);
        let _ = LocalStorage::set(KEY_APPOINTMENTS, appointments);
    }

    pub fn save_all_patients(patients: Vec<Patient>) {
        let _ = LocalStorage::set(KEY_PATIENTS, patients);
    }

    pub fn save_all_records(records: Vec<TreatmentRecord>) {
        let _ = LocalStorage::set(KEY_RECORDS, records);
    }

    pub fn save_all_drugs(drugs: Vec<DrugItem>) {
        let _ = LocalStorage::set(KEY_DRUGS, drugs);
    }

    pub fn save_all_expenses(expenses: Vec<Expense>) {
        let _ = LocalStorage::set(KEY_EXPENSES, expenses);
    }

    pub fn save_all_appointments(appointments: Vec<Appointment>) {
        let _ = LocalStorage::set(KEY_APPOINTMENTS, appointments);
    }

    pub fn save_all_purchases(purchases: Vec<DrugPurchase>) {
        let _ = LocalStorage::set(KEY_DRUG_PURCHASES, purchases);
    }

    #[allow(dead_code)]
    pub fn clear_all_data() {
        let _ = LocalStorage::delete(KEY_PATIENTS);
        let _ = LocalStorage::delete(KEY_RECORDS);
        let _ = LocalStorage::delete(KEY_DRUGS);
        let _ = LocalStorage::delete(KEY_SETTINGS);
        let _ = LocalStorage::delete(KEY_EXPENSES);
        let _ = LocalStorage::delete(KEY_DRUG_PURCHASES);
        let _ = LocalStorage::delete(KEY_APPOINTMENTS);
        let _ = LocalStorage::delete(KEY_LAST_HN);
    }
    
    pub fn update_appointment(updated: Appointment) {
        let mut appointments = Self::get_appointments();
        if let Some(pos) = appointments.iter().position(|a| a.id == updated.id) {
            appointments[pos] = updated;
            let _ = LocalStorage::set(KEY_APPOINTMENTS, appointments);
        }
    }
    
    pub fn delete_appointment(appointment_id: &str) {
        let appointments: Vec<Appointment> = Self::get_appointments()
            .into_iter()
            .filter(|a| a.id != appointment_id)
            .collect();
        let _ = LocalStorage::set(KEY_APPOINTMENTS, appointments);
    }
    
    pub fn get_today_appointments() -> Vec<Appointment> {
        let today = chrono::Local::now().date_naive();
        Self::get_appointments()
            .into_iter()
            .filter(|a| a.date == today && a.status == "pending")
            .collect()
    }
    
    pub fn get_appointments_by_date(date: chrono::NaiveDate) -> Vec<Appointment> {
        Self::get_appointments()
            .into_iter()
            .filter(|a| a.date == date)
            .collect()
    }
    
    // ========== Records by Date Range ==========
    pub fn get_records_by_date_range(start: chrono::NaiveDate, end: chrono::NaiveDate) -> Vec<TreatmentRecord> {
        use chrono::Local;
        Self::get_records()
            .into_iter()
            .filter(|r| {
                let d = r.date.with_timezone(&Local).date_naive();
                d >= start && d <= end
            })
            .collect()
    }
    
    pub fn get_monthly_revenue(year: i32, month: u32) -> f64 {
        use chrono::Datelike;
        let sum: f64 = Self::get_records()
            .into_iter()
            .filter(|r| {
                let d = r.date.with_timezone(&chrono::Local);
                d.year() == year && d.month() == month
            })
            .map(|r| r.price)
            .sum();
        if sum == 0.0 || !sum.is_finite() { 0.0 } else { sum }
    }
    
    pub fn get_monthly_patient_count(year: i32, month: u32) -> usize {
        use chrono::Datelike;
        Self::get_records()
            .into_iter()
            .filter(|r| {
                let d = r.date.with_timezone(&chrono::Local);
                d.year() == year && d.month() == month
            })
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_drug_amount() {
        assert_eq!(Store::parse_drug_amount("10"), 10);
        assert_eq!(Store::parse_drug_amount(" 5 เม็ด"), 5);
        assert_eq!(Store::parse_drug_amount("100ml"), 100);
        assert_eq!(Store::parse_drug_amount("1.5 ขวด"), 2);
        assert_eq!(Store::parse_drug_amount("0.2"), 1);
        assert_eq!(Store::parse_drug_amount("0 เม็ด"), 0);
        assert_eq!(Store::parse_drug_amount(""), 0);
        assert_eq!(Store::parse_drug_amount("abc"), 0);
    }

    #[test]
    fn test_find_drug_index() {
        let drugs = vec![
            DrugItem { name: "Paracetamol".to_string(), ..DrugItem::default() },
            DrugItem { name: " Amoxicillin ".to_string(), ..DrugItem::default() },
        ];
        assert_eq!(Store::find_drug_index(&drugs, "Paracetamol"), Some(0));
        assert_eq!(Store::find_drug_index(&drugs, "paracetamol"), Some(0));
        assert_eq!(Store::find_drug_index(&drugs, "AMOXICILLIN"), Some(1));
        assert_eq!(Store::find_drug_index(&drugs, "  "), None);
        assert_eq!(Store::find_drug_index(&drugs, "Ibuprofen"), None);
    }

    #[test]
    fn test_hn_format() {
        let next = 16;
        assert_eq!(format!("HN-{:05}", next), "HN-00016");
    }
}
