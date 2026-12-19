# Miss Minutes

A terminal desk for the Time Variance Authority. Miss Minutes answers questions in character, with a clock in the header and a **READ ONLY** stamp on every screen. She can look at a text file you hand her. She cannot create, edit, or delete files, and she cannot run commands.

You bring the key and the model. Any endpoint that speaks OpenAI-style chat completions works: OpenAI, OpenRouter, Groq, Ollama, LM Studio.

## Run

```bash
cargo run
```

The first launch opens Temporal Clearance. Fill in:

- **Base URL** — defaults to `https://api.openai.com/v1`. For a local server, use something like `http://127.0.0.1:11434/v1`.
- **API key** — masked while you type. A local server that ignores the key still needs a non-empty value; `local` is fine.
- **Model** — whatever that endpoint calls it, such as `gpt-4o-mini` or `llama3.2`.

Enter files the clearance. It is stored at `~/.config/miss-minutes/config.toml` (or `$XDG_CONFIG_HOME/miss-minutes/config.toml`) with mode `0600`.

These environment variables override the file when they are non-empty:

- `MISS_MINUTES_API_KEY`
- `MISS_MINUTES_BASE_URL`
- `MISS_MINUTES_MODEL`

Saving from `/setup` or `/model` writes the values currently in use, including a key that arrived through the environment.

## At the desk

Type a question and press Enter. Her portrait sits beside the transcript: the idle pose blinks and the second hand sweeps, and while a reply is streaming she switches to the thinking pose, hands spinning. Page Up and Page Down move through the transcript. The portrait hides when the window is too narrow to keep her round.

| Command | What it does |
| --- | --- |
| `/read <path>` | Attach one text file under the current directory. It goes out with the next question only, then drops. |
| `/read` | Drop the attached file without sending it. |
| `/model <name>` | Switch models and remember the choice. |
| `/setup` | Change the key, base URL, or model. |
| `/clear` | Wipe the transcript. |
| `/help` | Show the command card. |
| `/quit` | Leave the desk. |

Ctrl+C also leaves. Paths that climb out of the working directory with `..`, and symlinks that point outside it, are refused. Files over 64KB, directories, and non-UTF-8 files are refused too.

## Develop

```bash
cargo test
```

The tests cover the clearance file, the path jail, and streamed reply parsing. They do not call a live model.
