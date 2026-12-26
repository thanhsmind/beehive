Code questions: `.bee/bin/bee nav` reads TypeScript, JavaScript, Python, Rust, Go. A language with no server answers `unsupported`: read and search then.
- What a file holds: `.bee/bin/bee nav overview --file <f>`.
- One declaration and its text: `.bee/bin/bee nav definition --file <f> --symbol <s>`.
- Who uses a symbol: `.bee/bin/bee nav references --file <f> --symbol <s>`.
Use one only when it fits; else search. `partial` or `fallback` needs a text search too. A use is no proof of behavior. Names made by macros, build scripts or `getattr` are unseen.
