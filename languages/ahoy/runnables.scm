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

; Function declarations. The name capture becomes $ZED_CUSTOM_function_name,
; which the ahoy-function task passes to `ahoy-bin -call`.
((function_declaration
  name: (identifier) @run @function_name)
(#set! tag ahoy-function))
