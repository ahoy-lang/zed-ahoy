; Vim-mode text objects: [m/]m for functions, [[/]] for types, gc for comments.

(function_declaration
  body: (block) @function.inside) @function.around

(struct_declaration
  body: (struct_body) @class.inside) @class.around

(enum_declaration
  members: (enum_members) @class.inside) @class.around

(sum_declaration
  variants: (sum_variants) @class.inside) @class.around

(contract_declaration
  methods: (contract_methods) @class.inside) @class.around

; Treat adjacent line comments as one comment object.
(comment)+ @comment.around
