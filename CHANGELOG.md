# Changelog

## Unreleased

- Cops that rustycop lacks, including your own and those from gems, run in your project's RuboCop 1.93.0 and appear in
  the same report. Results are cached; an unchanged run doesn't start Ruby. Without RuboCop the run exits 2;
  `--no-fallback` skips those cops and lists them. Set `RUSTYCOP_RUBOCOP` to choose the command.
- Custom cops and plugin cops written in Ruby run without Ruby, unchanged, once they have agreed with RuboCop on the
  whole project. RuboCop confirms what they find. `--explain` says who runs a cop and why, and `--profile` lists the
  cops that still needed RuboCop.
- Files that a cop or the parser here can't judge go to RuboCop. `--no-fallback` lists them instead.
- Projects on RuboCop 1.88.0 to 1.92.3 keep their version's behavior and get rustycop's cache: a repeated run doesn't
  start Ruby. Native cops run there only where they were seen to match that version. Releases that weren't compared, and
  options that RuboCop has changed since, still run RuboCop.
- `--explain COP` says what a cop does, without Ruby, and then why it is on or off in this project: the file and line
  that decide, its settings, who runs it, and what to type next. Short names such as `GuardClause` work, and so does a
  broken config. `--explain COP FILE` says whether the cop applies to that file, and what keeps it off.
- `--docs COP` prints the address of a cop's documentation. Short names work here too. RuboCop's spelling,
  `--show-docs-url`, behaves as in RuboCop.
- On a terminal, a run with offenses ends with a line on stderr that names `--explain` for the most frequent cop. `CI`
  and `-f quiet` leave it out.
- Most config errors name the file and line, suggest the nearest cop, parameter or style, and say when a missing gem is
  probably due to the wrong Ruby. These lines start with `  --> `, after RuboCop's own words.
- `--auto-gen-config` and `--regenerate-todo`, with their options, write the same `.rubocop_todo.yml` as RuboCop. A
  repeated run doesn't start Ruby. When something is missing to do it here, RuboCop writes the file and the reason is
  printed.
- Reads RuboCop's config, todo files, directives and command line, and prints its formats. Options that apply
  corrections run RuboCop.
- Parses Ruby into RuboCop's own tree, and runs cops written on a plugin API over it in parallel.
- Plugins can match RuboCop's NodePattern with `Pattern`, and ask for constants by name with `Interests::consts`.
- Plugins can read a file's local variables with `cx.scopes()`.
- Plugins can read a file's RuboCop directives with `cx.directives()`.
- A crate can add its own cops with `rustycop::cli::main_with`.
- Native cops, each with its correction where RuboCop has one: `Layout/AccessModifierIndentation`,
  `Layout/ArgumentAlignment`, `Layout/ArrayAlignment`, `Layout/AssignmentIndentation`, `Layout/BlockAlignment`,
  `Layout/ClosingParenthesisIndentation`, `Layout/CommentIndentation`, `Layout/DefEndAlignment`, `Layout/DotPosition`,
  `Layout/ElseAlignment`, `Layout/EmptyComment`, `Layout/EmptyLineBetweenDefs`, `Layout/EmptyLines`,
  `Layout/EmptyLinesAroundAccessModifier`, `Layout/EmptyLinesAroundArguments`, `Layout/EmptyLinesAroundBeginBody`,
  `Layout/EmptyLinesAroundBlockBody`, `Layout/EmptyLinesAroundClassBody`,
  `Layout/EmptyLinesAroundExceptionHandlingKeywords`, `Layout/EmptyLinesAroundMethodBody`,
  `Layout/EmptyLinesAroundModuleBody`, `Layout/EndAlignment`, `Layout/EndOfLine`, `Layout/ExtraSpacing`,
  `Layout/FirstArgumentIndentation`, `Layout/FirstArrayElementIndentation`, `Layout/FirstHashElementIndentation`,
  `Layout/HashAlignment`, `Layout/IndentationConsistency`, `Layout/IndentationStyle`, `Layout/IndentationWidth`,
  `Layout/InitialIndentation`, `Layout/LeadingEmptyLines`, `Layout/LineLength`, `Layout/MultilineArrayBraceLayout`,
  `Layout/MultilineHashBraceLayout`, `Layout/MultilineMethodCallBraceLayout`, `Layout/MultilineMethodCallIndentation`,
  `Layout/MultilineMethodDefinitionBraceLayout`, `Layout/MultilineOperationIndentation`, `Layout/RedundantLineBreak`,
  `Layout/RescueEnsureAlignment`, `Layout/SpaceAfterColon`, `Layout/SpaceAfterComma`, `Layout/SpaceAfterSemicolon`,
  `Layout/SpaceAroundBlockParameters`, `Layout/SpaceAroundKeyword`, `Layout/SpaceAroundMethodCallOperator`,
  `Layout/SpaceAroundOperators`, `Layout/SpaceBeforeBlockBraces`, `Layout/SpaceBeforeComma`,
  `Layout/SpaceBeforeComment`, `Layout/SpaceBeforeFirstArg`, `Layout/SpaceBeforeSemicolon`,
  `Layout/SpaceInsideArrayLiteralBrackets`, `Layout/SpaceInsideBlockBraces`, `Layout/SpaceInsideHashLiteralBraces`,
  `Layout/SpaceInsideParens`, `Layout/SpaceInsideStringInterpolation`, `Layout/TrailingEmptyLines`,
  `Layout/TrailingWhitespace`, `Lint/AmbiguousAssignment`, `Lint/AmbiguousBlockAssociation`, `Lint/AmbiguousOperator`,
  `Lint/AmbiguousRegexpLiteral`, `Lint/BooleanSymbol`, `Lint/Debugger`, `Lint/DuplicateHashKey`,
  `Lint/DuplicateMagicComment`, `Lint/DuplicateMethods`, `Lint/DuplicateRequire`, `Lint/InterpolationCheck`,
  `Lint/NextWithoutAccumulator`, `Lint/OrderedMagicComments`, `Lint/ParenthesesAsGroupedExpression`,
  `Lint/RedundantWithIndex`, `Lint/RequireParentheses`, `Lint/SafeNavigationChain`, `Lint/SafeNavigationConsistency`,
  `Lint/SelfAssignment`, `Lint/ShadowedArgument`, `Lint/ShadowingOuterLocalVariable`,
  `Lint/UnderscorePrefixedVariableName`, `Lint/UnreachableCode`, `Lint/UnreachableLoop`, `Lint/UnusedBlockArgument`,
  `Lint/UnusedMethodArgument`, `Lint/UselessAccessModifier`, `Lint/UselessAssignment`, `Lint/Void`, `Metrics/AbcSize`,
  `Metrics/BlockLength`, `Metrics/BlockNesting`, `Metrics/ClassLength`, `Metrics/CyclomaticComplexity`,
  `Metrics/MethodLength`, `Metrics/ModuleLength`, `Metrics/ParameterLists`, `Metrics/PerceivedComplexity`,
  `Naming/AsciiIdentifiers`, `Naming/FileName`, `Naming/MethodName`, `Naming/PredicateMethod`, `Naming/VariableName`,
  `Naming/VariableNumber`, `Style/BarePercentLiterals`, `Style/BlockDelimiters`, `Style/CharacterLiteral`,
  `Style/ColonMethodCall`, `Style/CommentedKeyword`, `Style/ConditionalAssignment`, `Style/DirectiveScope`,
  `Style/EmptyBlockParameter`, `Style/FileNull`, `Style/FrozenStringLiteralComment`, `Style/GlobalStdStream`,
  `Style/GuardClause`, `Style/HashEachMethods`, `Style/HashSyntax`, `Style/HashTransformKeys`,
  `Style/HashTransformValues`, `Style/IfUnlessModifier`, `Style/InfiniteLoop`, `Style/LineEndConcatenation`,
  `Style/MethodCallWithoutArgsParentheses`, `Style/MethodDefParentheses`, `Style/MultilineBlockChain`,
  `Style/NestedParenthesizedCalls`, `Style/NestedTernaryOperator`, `Style/PercentLiteralDelimiters`,
  `Style/PercentQLiterals`, `Style/RedundantArgument`, `Style/RedundantBegin`, `Style/RedundantParentheses`,
  `Style/RedundantPercentQ`, `Style/RedundantSelf`, `Style/RedundantSelfAssignment`, `Style/RedundantStringEscape`,
  `Style/SafeNavigation`, `Style/Semicolon`, `Style/SignalException`, `Style/SoleNestedConditional`,
  `Style/StringLiterals`, `Style/StringLiteralsInInterpolation`, `Style/SymbolLiteral`, `Style/SymbolProc`,
  `Style/TrailingCommaInArguments`, `Style/TrailingCommaInArrayLiteral`, `Style/TrailingCommaInHashLiteral`,
  `Style/TrivialAccessors` and `Style/WhileUntilModifier`.
