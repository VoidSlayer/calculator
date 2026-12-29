# Rules

Windows. Rust project (calculator: engine, REPL, eframe GUI).

## Where things live
- TODO.md — current status, next task (read first)
- _shared/egui-notes.md — stable egui 0.38 API notes (before GUI work)
- README.md — what the app does (user docs)
- CHANGELOG.md — release history
- _archive/ — finished one-off plans
- src/ — code; engine/ and gui/ are facades over submodules

## Start of a session
- Read TODO.md. Read only the code you need; trim long command output. Keep TODO.md under 40 lines: replace old entries, don't append history.

## Scope
- Small files, small edits. Don't rewrite whole files.

## Bugs
- First write a test that fails, then fix it.
- Test correct values, not only "no error".
- Check edge cases: empty input, wrong argument count, huge numbers, singular matrices, upper/lower case.
- The GUI evaluates while the user types: no input may panic or freeze it.

## Compile errors
- Run cargo check, fix the first error, repeat.
- Same fix failed twice? Try a simpler design.

## Done means
- cargo check has no errors or warnings, and cargo test passes.
- For GUI changes: say exactly what to click and what should happen. Never claim you saw it if you didn't.
- TODO.md updated: done, broken, next.
- Report what changed and what you could not verify.

## Never without asking
These need an explicit "yes" in this session. An earlier permission does not carry over.
- Commit is fine. Push, tag, merge, force or rewrite git history are not.
- Delete files or touch anything outside this project.
- Install software.

## Never
- Commit secrets or .env files.
