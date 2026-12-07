use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::io;

pub(crate) struct Food {
    pub(crate) id: u32,
    pub(crate) name: &'static str,
    pub(crate) per_100_g: Nutrition,
}

#[derive(Default)]
pub(crate) struct Nutrition {
    pub(crate) kcal: f64,
    pub(crate) protein_g: f64,
    pub(crate) carbs_g: f64,
    pub(crate) fat_g: f64,
}

impl Nutrition {
    fn add_portion(&mut self, nutrition: &Self, factor: f64) {
        self.kcal += nutrition.kcal * factor;
        self.protein_g += nutrition.protein_g * factor;
        self.carbs_g += nutrition.carbs_g * factor;
        self.fat_g += nutrition.fat_g * factor;
    }

    fn display(&self, label: &str) {
        println!(
            "    {label}: {:.1} kcal | protein {:.1} g | carbohydrates {:.1} g | fat {:.1} g",
            self.kcal, self.protein_g, self.carbs_g, self.fat_g
        );
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Ingredient {
    pub(crate) food_id: u32,
    pub(crate) grams: f64,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct PlannedMeal {
    pub(crate) name: String,
    pub(crate) ingredients: Vec<Ingredient>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct MealPlan {
    pub(crate) user_id: u32,
    pub(crate) date: NaiveDate,
    pub(crate) meals: Vec<PlannedMeal>,
}

impl MealPlan {
    pub(crate) fn display(&self, foods: &[Food]) -> io::Result<()> {
        println!("  Meal plan for {}", self.date);
        let mut daily_total = Nutrition::default();

        for meal in &self.meals {
            println!("    {}", meal.name);
            let mut meal_total = Nutrition::default();

            for ingredient in &meal.ingredients {
                let food = foods
                    .iter()
                    .find(|food| food.id == ingredient.food_id)
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Food not found for ID {}", ingredient.food_id),
                        )
                    })?;
                if !ingredient.grams.is_finite() || ingredient.grams <= 0.0 {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid quantity for {}", food.name),
                    ));
                }
                println!("      {} — {} g", food.name, ingredient.grams);
                meal_total.add_portion(&food.per_100_g, ingredient.grams / 100.0);
            }

            meal_total.display("Meal total");
            daily_total.add_portion(&meal_total, 1.0);
        }

        daily_total.display("Daily total");
        Ok(())
    }
}
