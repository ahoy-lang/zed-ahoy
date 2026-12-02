; Program declaration - main entry point
((program_declaration
  name: (identifier) @run
)
(#set! tag ahoy-program))

; Whole-file script runnable. A file without a `program` declaration still
; compiles and runs: top-level statements are emitted into main(). Capture the
; first statement (the run button lands on it) but skip files that start with
; a program declaration, which already has its own runnable.
((source_file
  . (_) @run)
 (#not-match? @run "^program ")
 (#set! tag ahoy-script))

; Function declarations. Ahoy has no per-function entry point, so the run
; button compiles and runs the enclosing file via the `ahoy-function` task.
((function_declaration
  name: (identifier) @run)
(#set! tag ahoy-function))

((function_declaration
  method_name: (identifier) @run)
(#set! tag ahoy-function))
