# Changelog

## Unreleased

- Reads RuboCop's config, directives and command line, and prints its formats. Cops that aren't ported yet are
  listed on stderr and not run. Options that apply corrections run RuboCop.
- Parses Ruby into RuboCop's own tree, and runs cops written on a plugin API over it in parallel.
- Plugins can read a file's local variables with `cx.scopes()`.
- A crate can add its own cops with `rustycop::cli::main_with`.
- Native cops, each with its correction: `Layout/ArrayAlignment`, `Layout/IndentationWidth`,
  `Layout/SpaceInsideParens`, `Lint/UnusedBlockArgument`, `Lint/UselessAssignment`, `Style/GuardClause`,
  `Style/NestedTernaryOperator`, `Style/RedundantParentheses`, `Style/StringLiterals`,
  `Style/TrailingCommaInArguments` and `Style/WhileUntilModifier`.
