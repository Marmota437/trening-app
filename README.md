# trening-app

A Rust prototype for creating, reviewing, and saving AI-assisted workout plans.

**Early prototype.** The web planner runs locally with individual accounts. Personalized meal planning and automatic adjustments based on workout history are planned.

## What works today

- Generate a 1–7 day workout plan based on experience, goals, available equipment, session length, and the number of exercises per session.
- Choose a workout split or let the AI pick one. The app validates exercise selections against its catalog and checks for duplicates.
- Review a draft, replace individual exercises manually or with AI, and save it to your account. Reopen, update or delete your own plans and review their exercise change history.
- View sample profiles, workout history, and a one-day meal plan with nutrition totals through the CLI.

## Run locally

Install Rust with Cargo and have `curl` available. Run these commands from the repository root.

### Gemini

Create a Gemini API key and add it to a local `.env` file as shown below. [Google AI Studio](https://aistudio.google.com/apikey)

```dotenv
GEMINI_API_KEY=your-key-here
```

```bash
AI_PROVIDER=gemini cargo run -- serve
```

Open the [Workout Planner](http://127.0.0.1:3000). Set `GEMINI_MODEL` to choose another Gemini model. Keep `.env` local. Git ignores it.

### Local model

Start a llama.cpp server on `127.0.0.1:8080` with a GGUF model such as Gym GRPO 2B. [llama.cpp server](https://github.com/ggml-org/llama.cpp/tree/master/tools/server) · [Gym GRPO 2B](https://huggingface.co/riccardoroselli/qwen3.5-2b-gym-grpo-GGUF)

```bash
cargo run -- serve
```

The web server listens on loopback. Set `WORKOUT_PORT` to change its port.

### Using the web planner

1. Open [Workout Planner](http://127.0.0.1:3000) and choose **Create an account**. Registration signs you in. Returning users can sign in with their email and password.
2. Choose your equipment, schedule and goals, then select **Generate draft**. Review the exercises and select **Save plan**.
3. Select a saved plan and choose **Open plan** to edit it. Saving updates that plan. **Delete plan** asks for confirmation and removes the selected plan and its history.

The server creates `trening.sqlite3` in its working directory for accounts, sessions and saved plans. Sessions last 24 hours. **Sign out** ends the current session. Each account has one in-memory draft. Opening another plan, generating a new draft or restarting the server replaces or clears unsaved work.

### CLI

```bash
cargo run
cargo run -- plan --days 3 "Beginner full-body workouts with dumbbells and a bench"
cargo test
```

`cargo run` displays the sample profiles and their data. The `plan` command previews a draft and asks which profile should receive it. The CLI uses the local model by default and also accepts `AI_PROVIDER=gemini`.

The CLI stores demo profiles, workout history, saved plans and sample meals in local JSON and JSON Lines files. These profiles are separate from web accounts.

## Tests

Run `cargo test --locked` on Unix with curl installed. The CLI test checks approval and persistence. The HTTP test starts the server on a temporary loopback port and verifies that two accounts have separate drafts and plans, including after a restart. Both tests use simulated model responses and require no API key.

## Roadmap

- Personal profile management.
- Personalized meal plans based on preferences, ingredients, and nutrition goals.
- Workout logging for completed exercises, sets, reps, and weights.
- Progress tracking for workouts and body weight.
- Adjustments to training plans and meal plans based on logged activity, progress, and changing goals.

## License and data sources

The application code and documentation are licensed under the [MIT License](LICENSE).

- Exercise catalog data comes from Free Exercise DB under The Unlicense. [Free Exercise DB](https://github.com/yuhonas/free-exercise-db) · [The Unlicense](https://github.com/yuhonas/free-exercise-db/blob/main/LICENSE.md)
