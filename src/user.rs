use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(crate) struct User {
    id: u32,
    name: String,
    email: String,
    height_cm: f32,
    weight_history: Vec<WeightEntry>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct WeightEntry {
    date: NaiveDate,
    weight_kg: f32,
}

impl WeightEntry {
    fn new(date: NaiveDate, weight_kg: f32) -> Self {
        WeightEntry { date, weight_kg }
    }
}

impl User {
    pub(crate) fn new(id: u32, name: String, email: String, height_cm: f32) -> Self {
        User {
            id,
            name,
            email,
            height_cm,
            weight_history: Vec::new(),
        }
    }

    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn height_cm(&self) -> f32 {
        self.height_cm
    }

    pub(crate) fn add_weight_entry(&mut self, date: NaiveDate, weight_kg: f32) {
        let entry = WeightEntry::new(date, weight_kg);
        self.weight_history.push(entry);
    }

    pub(crate) fn get_latest_weight(&self) -> Option<f32> {
        self.weight_history
            .iter()
            .max_by_key(|entry| entry.date)
            .map(|entry| entry.weight_kg)
    }

    pub(crate) fn get_weight_history(&self) -> &[WeightEntry] {
        &self.weight_history
    }
}
