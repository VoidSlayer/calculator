Rules
Windows. Rust project.
Keep it minimal: no extra features or crates unless asked.
Small files, small edits. Don't rewrite whole files.
Read only what you need; trim long command output.
Don't theorize about compile errors: run cargo check, fix the first one, repeat.
Triage: cargo check 2>&1 | grep -E '^error|-->' | head -60 (trim output).
Same fix failed twice? Try a simpler design.
Done means cargo check and cargo test pass.
Keep TODO.md updated: done, broken, next. Read it when resuming.
Never without asking
Push, merge, force or rewrite git history.
Delete files or touch anything outside this project.
Install software.
Commit secrets or .env files.
