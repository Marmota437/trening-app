use chrono::{NaiveDate, Local};
use std::fmt;
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use serde::{Deserialize, Serialize};
use serde_json;

#[derive(Serialize, Deserialize)]
struct SetEntry {
    exercise: String,
    weight_kg: u8,
    reps: u8,
    date: NaiveDate,
}

impl fmt::Debug for SetEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SetEntry {{ exercise: {}, weight_kg: {}, reps: {}, date: {} }}",
            self.exercise, self.weight_kg, self.reps, self.date
        )
    }
}

impl SetEntry {
    fn new(exercise: String, weight_kg: u8, reps: u8, date: NaiveDate) -> Self {
        SetEntry {
            exercise,
            weight_kg,
            reps,
            date,
        }
    }

    fn add(&self, file_path: &str) -> std::io::Result<()> {
        let line = serde_json::to_string(self)?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file_path)?;
        writeln!(file,"{line}")
    }

    fn history(&self,file_path: &str) -> std::io::Result<Vec<SetEntry>> {
        let file = OpenOptions::new()
            .read(true)
            .open(file_path)?;
        let reader = io::BufReader::new(file);
        let mut entries = Vec::new();
        for line in reader.lines() {
            let line = line?;
            let entry: SetEntry = serde_json::from_str(&line)?;
            entries.push(entry);
        }
        Ok(entries)
    }
    fn remove_history(&self, file_path: &str) -> std::io::Result<()> {
        let file = OpenOptions::new()
            .read(true)
            .open(file_path)?;
        let reader = io::BufReader::new(file);
        let mut entries = Vec::new();
        for line in reader.lines() {
            let line = line?;
            let entry: SetEntry = serde_json::from_str(&line)?;
            entries.push(entry);
        }
        entries.retain(|e| e.exercise != self.exercise || e.date != self.date);
        let mut file = OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(file_path)?;
        for entry in entries {
            let line = serde_json::to_string(&entry)?;
            writeln!(file, "{line}")?;
        }
        Ok(())
    }

}

fn main() {
    let today: NaiveDate = Local::now().date_naive();
    let entry: SetEntry = SetEntry::new(
        String::from("Bench Press"),
        80,
        10,
        today,
    );
    // println!("{:?}", entry);
    entry.add("entries.json").unwrap();
    // entry.remove_history("entries.json").unwrap();
    entry.history("entries.json").unwrap().iter().for_each(|e| println!("{:?}", e));
}
