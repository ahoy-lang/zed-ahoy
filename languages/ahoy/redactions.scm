; Values that may contain secrets are hidden when sharing the screen.
(variable_declaration
  value: (expression (string) @redact))

(variable_declaration
  value: (expression (number) @redact))

(object_pair
  value: (expression (string) @redact))

(object_pair
  value: (expression (number) @redact))

(dict_pair
  value: (expression (string) @redact))

(dict_pair
  value: (expression (number) @redact))
