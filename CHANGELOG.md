# Changelog

## Unreleased

### New

- **`--verify`** compares RustyCop with your project's RuboCop on your own code, and says what differs and what it
  couldn't prove. `--verify-report FILE` writes a report for an issue, without anything of your project. See
  [docs/keep-calling-rubocop.md](docs/keep-calling-rubocop.md#check-it-on-your-own-code).

### Native cops

- The 127 other cops that `NewCops: enable` turns on, so that all 163 of them run natively:
  `Gemspec/AddRuntimeDependency`, `Gemspec/AttributeAssignment`, `Gemspec/DeprecatedAttributeAssignment`,
  `Gemspec/DevelopmentDependencies`, `Gemspec/RequireMFA`, `Layout/EmptyLinesAfterModuleInclusion`,
  `Layout/SpaceBeforeBrackets`, `Lint/AmbiguousOperatorPrecedence`, `Lint/AmbiguousRange`, `Lint/ArrayLiteralInRegexp`,
  `Lint/ConstantOverwrittenInRescue`, `Lint/DataDefineOverride`, `Lint/DuplicateMatchPattern`,
  `Lint/DuplicateSetElement`, `Lint/EmptyBlock`, `Lint/EmptyClass`, `Lint/EmptyInPattern`,
  `Lint/HashNewWithKeywordArgumentsAsDefault`, `Lint/IncompatibleIoSelectWithFiberScheduler`,
  `Lint/ItWithoutArgumentsInBlock`, `Lint/LambdaWithoutLiteralBlock`, `Lint/LiteralAssignmentInCondition`,
  `Lint/NoReturnInBeginEndBlocks`, `Lint/NonAtomicFileOperation`, `Lint/NumericOperationWithConstantResult`,
  `Lint/OrAssignmentToConstant`, `Lint/RedundantDirGlobSort`, `Lint/RefinementImportMethods`,
  `Lint/RequireRangeParentheses`, `Lint/RequireRelativeSelfPath`, `Lint/SharedMutableDefault`,
  `Lint/SuppressedExceptionInNumberConversion`, `Lint/ToEnumArguments`, `Lint/TripleQuotes`,
  `Lint/UnexpectedBlockArity`, `Lint/UnmodifiedReduceAccumulator`, `Lint/UnreachablePatternBranch`,
  `Lint/UselessConstantScoping`, `Lint/UselessDefaultValueArgument`, `Lint/UselessDefined`,
  `Lint/UselessNumericOperation`, `Lint/UselessOr`, `Lint/UselessRescue`, `Lint/UselessRuby2Keywords`,
  `Naming/BlockForwarding`, `Security/CompoundHash`, `Security/IoMethods`, `Style/AmbiguousEndlessMethodDefinition`,
  `Style/ArrayIntersect`, `Style/ArrayIntersectWithSingleElement`, `Style/BitwisePredicate`, `Style/CollectionCompact`,
  `Style/CollectionQuerying`, `Style/CombinableDefined`, `Style/ComparableBetween`, `Style/ComparableClamp`,
  `Style/ConcatArrayLiterals`, `Style/DataInheritance`, `Style/DigChain`, `Style/DirEmpty`,
  `Style/DocumentDynamicEvalDefinition`, `Style/EmptyClassDefinition`, `Style/EmptyHeredoc`,
  `Style/EmptyStringInsideInterpolation`, `Style/EndlessMethod`, `Style/EnvHome`, `Style/FetchEnvVar`,
  `Style/FileEmpty`, `Style/FileOpen`, `Style/FileRead`, `Style/FileTouch`, `Style/FileWrite`, `Style/HashConversion`,
  `Style/HashExcept`, `Style/HashFetchChain`, `Style/HashSlice`, `Style/IfWithBooleanLiteralBranches`,
  `Style/InPatternThen`, `Style/ItAssignment`, `Style/ItBlockParameter`, `Style/KeywordArgumentsMerging`,
  `Style/MapCompactWithConditionalBlock`, `Style/MapJoin`, `Style/MapToHash`, `Style/MapToSet`,
  `Style/MinMaxComparison`, `Style/ModuleMemberExistenceCheck`, `Style/MultilineInPatternThen`,
  `Style/NegatedIfElseCondition`, `Style/NegativeArrayIndex`, `Style/NestedFileDirname`, `Style/NilLambda`,
  `Style/NumberedParameters`, `Style/NumberedParametersLimit`, `Style/ObjectThen`, `Style/OpenStructUse`,
  `Style/OperatorMethodCall`, `Style/PartitionInsteadOfDoubleSelect`, `Style/PredicateWithKind`, `Style/QuotedSymbols`,
  `Style/ReduceToHash`, `Style/RedundantArrayConstructor`, `Style/RedundantArrayFlatten`, `Style/RedundantConstantBase`,
  `Style/RedundantCurrentDirectoryInPath`, `Style/RedundantDoubleSplatHashBraces`, `Style/RedundantEach`,
  `Style/RedundantFilterChain`, `Style/RedundantFormat`, `Style/RedundantInterpolationUnfreeze`,
  `Style/RedundantMinMaxBy`, `Style/RedundantRegexpArgument`, `Style/RedundantRegexpConstructor`,
  `Style/RedundantSelfAssignmentBranch`, `Style/ReturnNilInPredicateMethodDefinition`, `Style/ReverseFind`,
  `Style/SafeNavigationChainLength`, `Style/SelectByKind`, `Style/SelectByRange`, `Style/SelectByRegexp`,
  `Style/SendWithLiteralMethodName`, `Style/SingleLineDoEndBlock`, `Style/StringChars`,
  `Style/SuperWithArgsParentheses`, `Style/TallyMethod`, `Style/TimeNow` and `Style/YAMLFileRead`.
- These 9 cops of rubocop-rspec, with its versions 3.11.0 and 3.12.0 and RuboCop 1.92.0 to 1.93.0:
  `RSpec/DescribedClass`, `RSpec/ExcessiveDocstringSpacing`, `RSpec/MessageSpies`, `RSpec/MultipleExpectations`,
  `RSpec/MultipleMemoizedHelpers`, `RSpec/OverwritingSetup`, `RSpec/RepeatedSubjectCall`, `RSpec/ScatteredSetup` and
  `RSpec/VoidExpect`. `ExcessiveDocstringSpacing` and `ScatteredSetup` are for 3.12.0 alone. `MultipleExpectations`,
  `MultipleMemoizedHelpers`, `OverwritingSetup`, `RepeatedSubjectCall` and `VoidExpect` have 3.10.0 too.
- These 5 cops of rubocop-rails: `Rails/ApplicationController`, `Rails/DeprecatedActiveModelErrorsMethods`,
  `Rails/DynamicFindBy`, `Rails/IndexBy` and `Rails/UnknownEnv`, with its versions 2.34.3 to 2.38.0 and RuboCop 1.93.0
  or, except for 2.35.0 to 2.35.4, 1.92.0 to 1.92.3. `UnknownEnv` runs in Ruby with 2.34.3.
- All 52 cops of rubocop-performance, with its version 1.27.0 and RuboCop 1.90.0 to 1.93.0. If a project's other cops
  are ours too, RuboCop only loads the plugin, on the first run, and inspects no file. With 1.24.0 to 1.26.1, the cops
  that have changed since run in Ruby: 3 in 1.26.1, among them `Performance/RegexpMatch`, and 13 in 1.24.0.
  `Performance/CaseWhenSplat` does before RuboCop 1.92.3.
- Of those that are off unless a project turns them on: `Style/InvertibleUnlessCondition`, `Style/Send` and
  `Style/UnlessLogicalOperators`.

### Faster

- With RuboCop 1.88.0 to 1.92.3, native cops run again. In 0.0.3 RuboCop ran every cop if the project's Ruby is above
  2.5. If such a thing happens again, a run and `--verify` say so.

### Closer to RuboCop

- RuboCop reports the syntax error in more files that only the parser gem rejects, for targets below Ruby 3.3: a name
  that starts outside ASCII right after the `?` of a ternary, `(;)` after an operator on the line below its dot, and a
  `=begin` comment right after a heredoc in a call.
- `-a` and `-A` keep two cops from correcting in one round if a project's own code says so, by changing
  `autocorrect_incompatible_with`.
- `Style/HashExcept` runs below Ruby 3.0 in projects with rubocop-rails, also in files where nothing else needs RuboCop.
- If RuboCop comes from another bundle than the project's, a change of the project's lockfile counts for cops that ask for
  a gem's version, such as `Rails/HttpStatusNameConsistency`.
- The same for a symbol right after a name (`a = b:c`), `...` without parentheses, code after the `=end` of a comment,
  `__END__` after a string between newlines (`%`), an operator after `a..`, a comment between a sign and its operand, and
  a few patterns. Below Ruby 2.7, a `rescue` after `a, b = c` is for the whole statement.
- Below Ruby 3.3, cops have the `\` of `/\é/` in a regexp's text, as from the parser gem.
- A directive right below the `=end` of a comment that follows a continued line counts for that line alone.
- `Style/AccessorGrouping` counts the `attr_reader` in `class << attr_reader(:a)`.
- `Style/SymbolArray` keeps what follows a continued line in `%I`, and `Layout/HeredocIndentation` has the whole text of
  a heredoc whose last line starts another, for targets below Ruby 3.3.
- `--no-fallback` no longer calls a `rubocop:disable` comment unnecessary if it is for a cop that only RuboCop has, in
  projects with a version of rubocop-rspec or rubocop-rails that RustyCop matches in part.
- If RustyCop has a bug that makes it leave a file to RuboCop, a run says so on stderr, with where to report it.
- **Large generated files** take far less time, those with thousands of unused variables, accessors, directives, `when`
  branches, constants, `let`s or corrections, and those with long lines, above all with characters that aren't ASCII.
- **Correcting a very long line** needs far less memory: 42 MB in place of 1.9 GB for 11,200 statements on one line.
- **Large projects with many offenses need far less memory**, as results no longer pile up behind the output: with 3
  million offenses in 50,000 files, under 100 MB in place of 1 to 2 GB. The formats `progress` and `github`, which print
  offenses at the end, still keep their text until then.
- **In a container with little memory, RuboCop runs in fewer processes**, so the run isn't killed: about 10 with 2 GB,
  where it was one for each core of the node. This is for Linux. `PARALLEL_PROCESSOR_COUNT` still sets the number, and
  `--profile` says how many ran and why.
- A config with aliases for more than a million values, or with more than 200 levels of nesting, is an error, where it
  used up the memory or ended in a crash.

## 0.0.3 (2027-01-02)

### New

- **Keep typing `rubocop`:** `require: rustycop/takeover` in `.rubocop.yml` has it hand its run to RustyCop, `--stdin`
  included. See [docs/keep-calling-rubocop.md](docs/keep-calling-rubocop.md).
- **A plugin for Claude Code:** Claude hears of the offenses in an edit right away, and of what is left when it is done.
  It also knows how to work with cops and config. See [docs/claude-code.md](docs/claude-code.md).
- **`--changed`** lints only the files that differ from a git revision.
- `--max-offenses-per-cop`, `--display-only-safe-correctable` and `--report-unused-todo-entries` run natively.
- `--no-fallback` also reports what is known of RuboCop's part from earlier runs, without starting it. With `--cache
  false` it runs native cops only.

### Faster

- `-a` and `-A` leave far fewer files to RuboCop, on a first run too: only those where one of its cops has something to
  correct.
- Runs over a project that was linted before take about a quarter less CPU where RuboCop's cops count too. They need
  memory for all source files at once.
- RuboCop starts sooner after the first run, as when it confirms an offense in a file that you edited.
- Runs after the first also take less time where cops run natively from their Ruby code.
- A first run with many plugin cops takes less CPU.

### Native cops

- These 136 cops of RuboCop, and so all 394 that are on by default: `Bundler/DuplicatedGem`,
  `Bundler/DuplicatedGroup`, `Bundler/GemFilename`, `Bundler/InsecureProtocolSource`, `Bundler/OrderedGems`,
  `Gemspec/DuplicatedAssignment`, `Gemspec/OrderedDependencies`, `Gemspec/RequiredRubyVersion`,
  `Gemspec/RubyVersionGlobalsUsage`, `Layout/BeginEndAlignment`, `Layout/FirstParameterIndentation`,
  `Layout/SpaceAfterNot`, `Layout/SpaceInLambdaLiteral`, `Layout/SpaceInsideRangeLiteral`, `Lint/BigDecimalNew`,
  `Lint/BinaryOperatorWithIdenticalOperands`, `Lint/CircularArgumentReference`, `Lint/ConstantDefinitionInBlock`,
  `Lint/DeprecatedClassMethods`, `Lint/DeprecatedOpenSSLConstant`, `Lint/DisjunctiveAssignmentInConstructor`,
  `Lint/DuplicateCaseCondition`, `Lint/DuplicateElsifCondition`, `Lint/DuplicateRescueException`,
  `Lint/EachWithObjectArgument`, `Lint/ElseLayout`, `Lint/EmptyConditionalBody`, `Lint/EmptyEnsure`, `Lint/EmptyFile`,
  `Lint/EmptyWhen`, `Lint/EnsureReturn`, `Lint/ErbNewArguments`, `Lint/FlipFlop`, `Lint/FloatComparison`,
  `Lint/FormatParameterMismatch`, `Lint/HashCompareByIdentity`, `Lint/IdentityComparison`, `Lint/LiteralAsCondition`,
  `Lint/LiteralInInterpolation`, `Lint/Loop`, `Lint/MultipleComparison`, `Lint/NonDeterministicRequireOrder`,
  `Lint/NonLocalExitFromIterator`, `Lint/PercentSymbolArray`, `Lint/RandOne`, `Lint/RedundantRequireStatement`,
  `Lint/RedundantSafeNavigation`, `Lint/RedundantSplatExpansion`, `Lint/RedundantStringCoercion`,
  `Lint/RegexpAsCondition`, `Lint/RescueException`, `Lint/RescueType`, `Lint/ReturnInVoidContext`,
  `Lint/SafeNavigationWithEmpty`, `Lint/SendWithMixinArgument`, `Lint/StructNewOverride`, `Lint/SuppressedException`,
  `Lint/ToJSON`, `Lint/TrailingCommaInAttributeDeclaration`, `Lint/UriEscapeUnescape`, `Lint/UriRegexp`,
  `Lint/UselessElseWithoutRescue`, `Lint/UselessTimes`, `Naming/ClassAndModuleCamelCase`, `Naming/ConstantName`,
  `Security/Eval`, `Security/JSONLoad`, `Security/MarshalLoad`, `Security/Open`, `Security/YAMLLoad`,
  `Style/AccessModifierDeclarations`, `Style/AndOr`, `Style/ArrayJoin`, `Style/Attr`, `Style/BeginBlock`,
  `Style/BlockComments`, `Style/CaseLikeIf`, `Style/ClassMethods`, `Style/ClassVars`, `Style/ColonMethodDefinition`,
  `Style/CommandLiteral`, `Style/DefWithParentheses`, `Style/Dir`, `Style/DoubleNegation`, `Style/EmptyCaseCondition`,
  `Style/EndBlock`, `Style/EvalWithLocation`, `Style/EvenOdd`, `Style/ExponentialNotation`, `Style/FloatDivision`,
  `Style/GlobalVars`, `Style/HashLikeCase`, `Style/IdenticalConditionalBranches`, `Style/IfInsideElse`,
  `Style/IfUnlessModifierOfIfUnless`, `Style/IfWithSemicolon`, `Style/MinMax`, `Style/MissingRespondToMissing`,
  `Style/MixinGrouping`, `Style/MixinUsage`, `Style/ModuleFunction`, `Style/MultilineIfThen`,
  `Style/MultilineMemoization`, `Style/MultilineTernaryOperator`, `Style/MultilineWhenThen`, `Style/NestedModifier`,
  `Style/NilComparison`, `Style/NonNilCheck`, `Style/Not`, `Style/OneLineConditional`,
  `Style/OptionalBooleanParameter`, `Style/ParenthesesAroundCondition`, `Style/PerlBackrefs`,
  `Style/PreferredHashMethods`, `Style/RandomWithOffset`, `Style/RedundantCapitalW`, `Style/RedundantCondition`,
  `Style/RedundantConditional`, `Style/RedundantException`, `Style/RedundantFileExtensionInRequire`,
  `Style/RedundantFreeze`, `Style/RedundantInterpolation`, `Style/RedundantSort`, `Style/Sample`,
  `Style/SingleArgumentDig`, `Style/StabbyLambdaParentheses`, `Style/Strip`, `Style/StructInheritance`,
  `Style/TrailingBodyOnClass`, `Style/TrailingBodyOnModule`, `Style/UnlessElse`, `Style/UnpackFirst`,
  `Style/VariableInterpolation`, `Style/WhenThen`, `Style/WhileUntilDo` and `Style/ZeroLengthPredicate`.
- These 19 cops of rubocop-rspec, with its versions 3.11.0 and 3.12.0 and RuboCop 1.92.0 to 1.93.0:
  `RSpec/EmptyExampleGroup`, `RSpec/EmptyLineAfterExample`, `RSpec/EmptyLineAfterExampleGroup`,
  `RSpec/EmptyLineAfterFinalLet`, `RSpec/EmptyLineAfterHook`, `RSpec/EmptyLineAfterSubject`, `RSpec/ExampleWording`,
  `RSpec/Focus`, `RSpec/InstanceSpy`, `RSpec/LetSetup`, `RSpec/MultipleSubjects`, `RSpec/NamedSubject`,
  `RSpec/PendingWithoutReason`, `RSpec/RepeatedDescription`, `RSpec/RepeatedExample`, `RSpec/RepeatedExampleGroupBody`,
  `RSpec/RepeatedExampleGroupDescription`, `RSpec/SharedExamples` and `RSpec/SubjectStub`. Seven of them have
  3.10.0 too: `Focus`, `InstanceSpy`, `LetSetup`, `MultipleSubjects`, `NamedSubject`, `RepeatedDescription` and
  `SubjectStub`. With any other version they run in Ruby, and also if the gem comes from a path or from git, or if the
  project changes its code.

### Closer to RuboCop

- Cops that remember other files report the same as in RuboCop. With options such as `--cache false`, `--cache-root` and
  `--fail-fast`, RuboCop inspects one file after the other, and so does RustyCop then. That takes longer if many files
  need RuboCop, so keep the cache on, and set its place with `RUBOCOP_CACHE_ROOT`.
- A bug in RustyCop that made it panic on a file no longer ends the run: RuboCop gets that file, and `--no-fallback`
  names it and fails.
- A syntax error at a letter outside ASCII, as in `/(?é)/`, is reported instead of ending the run.
- `Lint/RedundantCopDisableDirective` accepts a directive for `Layout/LineContinuationLeadingSpace` after a line that ends
  in `%q(…) \`, and one for `Layout/MultilineMethodCallBraceLayout` in `a(b(<<~C, d`.
- `Style/BlockDelimiters` leaves a commented-out directive after a block's `}` where it is.
- `Layout/LineLength` measures a line of a `=begin` comment or with two directives as RuboCop does.
- A cop that config turns off and a `# rubocop:enable` comment turns on always runs, or `--no-fallback` names it, also if
  nothing else in the run needs RuboCop.
- `Lint/RedundantCopDisableDirective` reports a directive that covers only an offense that the report drops, because
  another with the same message starts at the same place.
- `-f offenses` and todo files say that a plugin's cop can correct even if Ruby didn't start.
- RuboCop reports the syntax error in files that only the parser gem rejects:
  - below Ruby 3.3, `a (b; c)`, `a (b)` with an empty line before the `)`, `A::B { }`, `::A ||= b c`, a `:` and a
    symbol's name on two lines, or a `=begin` comment right before a method's name
  - below 3.1, `def a = b c` or `def a(&)`
  - on older targets, newer syntax, such as `&.` below 2.3 or `rescue` in a block below 2.5
- Below Ruby 3.3, a comment that ends with two `\r` keeps the first, as in the parser gem.
- Cops find the comments in a heredoc's `#{…}` if there is one on the line where the heredoc starts too.

## 0.0.2 (2027-01-01)

- The gem installs without Rust on macOS and Linux, on ARM and x86-64. Elsewhere it compiles the program, as before. If
  your `Gemfile.lock` lists only one platform, add the others: `bundle lock --add-platform x86_64-linux-gnu`.
- Every run starts faster, as config loads faster. With `--no-fallback`, one file takes about half the time. A duplicate
  key in a plugin's own config is reported once, as in RuboCop.
- `rubocop` can hand its run to rustycop: put `-r rustycop/takeover` in `.rubocop`. See
  [docs/keep-calling-rubocop.md](docs/keep-calling-rubocop.md).
- Every option and format of RuboCop works: what rustycop doesn't have itself, such as `-f junit`, a formatter class or
  `--lsp`, runs your project's RuboCop.
- `-a`, `-A` and `-x` correct files here, in parallel, and no longer run RuboCop for the whole command. Files and report are
  the ones that RuboCop leaves. RuboCop still corrects a file when a cop that needs it might have something to correct
  there; `--profile` says which files and why. A file that changed while rustycop was running is left alone, with an
  error. `--diff` and `--disable-uncorrectable` still run RuboCop.
- RuboCop can run your cops in Rust: give each a class, `class NoSleep < Rustycop::Cop; end`, and it asks your program. It
  needs that program wherever it runs. See [docs/custom-cops.md](docs/custom-cops.md).
- If a plugin in Rust has the name of a gem, the gem's `config/default.yml` counts, as in RuboCop. Cops that the gem lacks
  are named.
- New native cops: `Layout/MultilineBlockLayout`, `Layout/SpaceAfterMethodName`, `Lint/DuplicateBranch`,
  `Lint/ImplicitStringConcatenation`, `Lint/UselessSetterCall`, `Style/ClassCheck`, `Style/EmptyMethod`, `Style/Lambda`,
  `Style/LambdaCall`, `Style/RedundantAssignment` and `Style/RedundantReturn`.
- More new native cops: `Layout/BlockEndNewline`, `Layout/CaseIndentation`, `Layout/ClosingHeredocIndentation`,
  `Lint/IneffectiveAccessModifier`, `Lint/RedundantWithObject`, `Lint/TopLevelReturnWithArgument`,
  `Lint/UnifiedInteger`, `Naming/RescuedExceptionsVariableName`, `Style/Alias`, `Style/CaseEquality`,
  `Style/CombinableLoops`, `Style/EachForSimpleLoop`, `Style/EachWithObject`, `Style/EmptyLambdaParameter`,
  `Style/EmptyLiteral`, `Style/ExpandPathArguments`, `Style/For`, `Style/MultipleComparison`, `Style/NegatedIf`,
  `Style/NegatedUnless`, `Style/NegatedWhile`, `Style/OrAssignment`, `Style/Proc`, `Style/RedundantFetchBlock`,
  `Style/RedundantSortBy`, `Style/SingleLineMethods`, `Style/StderrPuts`, `Style/TernaryParentheses` and
  `Style/TrailingBodyOnMethodDefinition`.
- And twenty others: `Layout/EmptyLinesAroundAttributeAccessor`, `Lint/EmptyExpression`, `Lint/NestedMethodDefinition`,
  `Lint/UselessMethodDefinition`, `Naming/AccessorMethodName`, `Naming/BinaryOperatorParameterName`,
  `Naming/HeredocDelimiterCase`, `Naming/HeredocDelimiterNaming`, `Naming/MemoizedInstanceVariableName`,
  `Style/ClassEqualityComparison`, `Style/EmptyElse`, `Style/FormatString`, `Style/KeywordParametersOrder`,
  `Style/MultilineIfModifier`, `Style/OptionalArguments`, `Style/RaiseArgs`, `Style/SlicingWithRange`,
  `Style/TrailingMethodEndStatement`, `Style/TrailingUnderscoreVariable` and `Style/YodaCondition`.
- `Style/IfUnlessModifier` reports `unless defined?(defined?(a))`. Below Ruby 3.3, `Naming/AsciiIdentifiers` reports the
  new name in `alias :a é!`.
- Below Ruby 3.3, files with `nil!=a`, `A!=a` or `a, ((b, c)) = d` are left to RuboCop, and below Ruby 2.5 those with `a
  (b)` where `a` is a variable too: the parser gem reads them in its own way.
- Runs on large projects take about a quarter less time, apart from what RuboCop does: directories are listed in
  parallel, Include and Exclude patterns match faster, and a run with nothing changed looks at fewer of them.
- `Lint/ShadowedException` rarely needs RuboCop for a file that rescues exceptions of a gem, of the project or of Ruby's
  library. That goes for projects with cops of their own too, unless their code
  loads files or defines constants in ways that its text doesn't show.
- Directives in a file with a syntax error aren't reported as unnecessary: to RuboCop, such a file has no comments.
- `Style/LineEndConcatenation` finds a concatenation after a heredoc that has another heredoc in it.
- Below Ruby 3.3, `Style/RedundantParentheses` finds `(` at the end of a continued line.
- Below Ruby 3.3, `Style/RedundantStringEscape` leaves files to RuboCop where the parser gem reads the text of a nested
  heredoc twice.

## 0.0.1 (2027-01-01)

- Cops that rustycop lacks, including your own and those from gems, run in your project's RuboCop 1.93.0 and appear in
  the same report. Results are cached; an unchanged run doesn't start Ruby. Without RuboCop the run exits 2;
  `--no-fallback` skips those cops and lists them. Set `RUSTYCOP_RUBOCOP` to choose the command.
- Custom cops and plugin cops written in Ruby run without Ruby, unchanged, once they have agreed with RuboCop on the
  whole project. RuboCop confirms what they find. This includes cops that look at local variables, such as
  `RSpec/LeakyLocalVariable`, and those that depend on `db/schema.rb`, which are compared again after it changes.
  `--explain` says who runs a cop and why, and `--profile` which cops still needed RuboCop and why.
- Files that a cop or the parser here can't judge go to RuboCop. `--no-fallback` lists them instead.
- Projects on RuboCop 1.88.0 to 1.92.3 keep their version's behavior and get rustycop's cache: a repeated run doesn't
  start Ruby. Native cops run there only where they were seen to match that version. Releases that weren't compared, and
  options that RuboCop has changed since, still run RuboCop. `-f json` has that version's fields: corrections and errors
  are in it from 1.92 on.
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
- Plugins can leave a file to the project's RuboCop with `cx.hand_over(reason)`, where a cop can't be sure.
- Plugins can read a file's RuboCop directives with `cx.directives()`.
- A crate can add its own cops with `rustycop::cli::main_with`, and test them with `rustycop::testing::check`.
- Native cops, each with its correction where RuboCop has one: `Layout/AccessModifierIndentation`,
  `Layout/ArgumentAlignment`, `Layout/ArrayAlignment`, `Layout/AssignmentIndentation`, `Layout/BlockAlignment`,
  `Layout/ClosingParenthesisIndentation`, `Layout/CommentIndentation`, `Layout/ConditionPosition`,
  `Layout/DefEndAlignment`, `Layout/DotPosition`, `Layout/ElseAlignment`, `Layout/EmptyComment`,
  `Layout/EmptyLineAfterGuardClause`, `Layout/EmptyLineAfterMagicComment`, `Layout/EmptyLineBetweenDefs`,
  `Layout/EmptyLines`, `Layout/EmptyLinesAroundAccessModifier`, `Layout/EmptyLinesAroundArguments`,
  `Layout/EmptyLinesAroundBeginBody`, `Layout/EmptyLinesAroundBlockBody`, `Layout/EmptyLinesAroundClassBody`,
  `Layout/EmptyLinesAroundExceptionHandlingKeywords`, `Layout/EmptyLinesAroundMethodBody`,
  `Layout/EmptyLinesAroundModuleBody`, `Layout/EndAlignment`, `Layout/EndOfLine`, `Layout/ExtraSpacing`,
  `Layout/FirstArgumentIndentation`, `Layout/FirstArrayElementIndentation`, `Layout/FirstHashElementIndentation`,
  `Layout/HashAlignment`, `Layout/HeredocIndentation`, `Layout/IndentationConsistency`, `Layout/IndentationStyle`,
  `Layout/IndentationWidth`, `Layout/InitialIndentation`, `Layout/LeadingCommentSpace`, `Layout/LeadingEmptyLines`,
  `Layout/LineContinuationLeadingSpace`, `Layout/LineContinuationSpacing`,
  `Layout/LineEndStringConcatenationIndentation`, `Layout/LineLength`, `Layout/MultilineArrayBraceLayout`,
  `Layout/MultilineHashBraceLayout`, `Layout/MultilineMethodCallBraceLayout`, `Layout/MultilineMethodCallIndentation`,
  `Layout/MultilineMethodDefinitionBraceLayout`, `Layout/MultilineOperationIndentation`, `Layout/ParameterAlignment`,
  `Layout/RedundantLineBreak`, `Layout/RescueEnsureAlignment`, `Layout/SpaceAfterColon`, `Layout/SpaceAfterComma`,
  `Layout/SpaceAfterSemicolon`, `Layout/SpaceAroundBlockParameters`, `Layout/SpaceAroundEqualsInParameterDefault`,
  `Layout/SpaceAroundKeyword`, `Layout/SpaceAroundMethodCallOperator`, `Layout/SpaceAroundOperators`,
  `Layout/SpaceBeforeBlockBraces`, `Layout/SpaceBeforeComma`, `Layout/SpaceBeforeComment`,
  `Layout/SpaceBeforeFirstArg`, `Layout/SpaceBeforeSemicolon`, `Layout/SpaceInsideArrayLiteralBrackets`,
  `Layout/SpaceInsideArrayPercentLiteral`, `Layout/SpaceInsideBlockBraces`, `Layout/SpaceInsideHashLiteralBraces`,
  `Layout/SpaceInsideParens`, `Layout/SpaceInsidePercentLiteralDelimiters`, `Layout/SpaceInsideReferenceBrackets`,
  `Layout/SpaceInsideStringInterpolation`, `Layout/TrailingEmptyLines`, `Layout/TrailingWhitespace`,
  `Lint/AmbiguousAssignment`, `Lint/AmbiguousBlockAssociation`, `Lint/AmbiguousOperator`,
  `Lint/AmbiguousRegexpLiteral`, `Lint/ArgumentMismatch`, `Lint/AssignmentInCondition`, `Lint/BooleanSymbol`,
  `Lint/ConstantReassignment`, `Lint/CopDirectiveSyntax`, `Lint/Debugger`, `Lint/DeprecatedConstants`,
  `Lint/DeprecatedReference`, `Lint/DuplicateHashKey`, `Lint/DuplicateMagicComment`, `Lint/DuplicateMethods`,
  `Lint/DuplicateRegexpCharacterClassElement`, `Lint/DuplicateRequire`, `Lint/EmptyInterpolation`,
  `Lint/FloatOutOfRange`, `Lint/InheritException`, `Lint/InterpolationCheck`, `Lint/MisplacedMagicComment`,
  `Lint/MissingCopEnableDirective`, `Lint/MissingSuper`, `Lint/MixedCaseRange`, `Lint/MixedRegexpCaptureTypes`,
  `Lint/NameTypo`, `Lint/NestedPercentLiteral`, `Lint/NextWithoutAccumulator`, `Lint/NumberedParameterAssignment`,
  `Lint/OrderedMagicComments`, `Lint/OutOfRangeRegexpRef`, `Lint/ParenthesesAsGroupedExpression`,
  `Lint/PercentStringArray`, `Lint/RaiseException`, `Lint/RedundantCopEnableDirective`,
  `Lint/RedundantRegexpQuantifiers`, `Lint/RedundantTypeConversion`, `Lint/RedundantWithIndex`,
  `Lint/RequireParentheses`, `Lint/SafeNavigationChain`, `Lint/SafeNavigationConsistency`, `Lint/ScriptPermission`,
  `Lint/SelfAssignment`, `Lint/ShadowedArgument`, `Lint/ShadowedException`, `Lint/ShadowingOuterLocalVariable`,
  `Lint/SuperArgumentMismatch`, `Lint/SymbolConversion`, `Lint/UnderscorePrefixedVariableName`,
  `Lint/UnescapedBracketInRegexp`, `Lint/UnreachableCode`, `Lint/UnreachableLoop`, `Lint/UnusedBlockArgument`,
  `Lint/UnusedMethodArgument`, `Lint/UselessAccessModifier`, `Lint/UselessAssignment`, `Lint/Void`, `Metrics/AbcSize`,
  `Metrics/BlockLength`, `Metrics/BlockNesting`, `Metrics/ClassLength`, `Metrics/CollectionLiteralLength`,
  `Metrics/CyclomaticComplexity`, `Metrics/MethodLength`, `Metrics/ModuleLength`, `Metrics/ParameterLists`,
  `Metrics/PerceivedComplexity`, `Migration/DepartmentName`, `Naming/AsciiIdentifiers`, `Naming/BlockParameterName`,
  `Naming/FileName`, `Naming/MethodName`, `Naming/MethodParameterName`, `Naming/PredicateMethod`,
  `Naming/PredicatePrefix`, `Naming/VariableName`, `Naming/VariableNumber`, `Style/AccessorGrouping`,
  `Style/ArgumentsForwarding`, `Style/BarePercentLiterals`, `Style/BisectedAttrAccessor`, `Style/BlockDelimiters`,
  `Style/CharacterLiteral`, `Style/ClassAndModuleChildren`, `Style/ColonMethodCall`, `Style/CommentAnnotation`,
  `Style/CommentedKeyword`, `Style/ConditionalAssignment`, `Style/DirectiveScope`, `Style/Documentation`,
  `Style/EmptyBlockParameter`, `Style/Encoding`, `Style/ExactRegexpMatch`, `Style/ExplicitBlockArgument`,
  `Style/FileNull`, `Style/FormatStringToken`, `Style/FrozenStringLiteralComment`, `Style/GlobalStdStream`,
  `Style/GuardClause`, `Style/HashAsLastArrayItem`, `Style/HashEachMethods`, `Style/HashSyntax`,
  `Style/HashTransformKeys`, `Style/HashTransformValues`, `Style/IfUnlessModifier`, `Style/InfiniteLoop`,
  `Style/InverseMethods`, `Style/LineEndConcatenation`, `Style/MagicCommentFormat`, `Style/MapIntoArray`,
  `Style/MethodCallWithoutArgsParentheses`, `Style/MethodDefParentheses`, `Style/MultilineBlockChain`,
  `Style/MutableConstant`, `Style/NestedParenthesizedCalls`, `Style/NestedTernaryOperator`, `Style/Next`,
  `Style/NumericLiteralPrefix`, `Style/NumericLiterals`, `Style/NumericPredicate`, `Style/OneClassPerFile`,
  `Style/ParallelAssignment`, `Style/PercentLiteralDelimiters`, `Style/PercentQLiterals`, `Style/RedundantArgument`,
  `Style/RedundantBegin`, `Style/RedundantHeredocDelimiterQuotes`, `Style/RedundantInitialize`,
  `Style/RedundantLineContinuation`, `Style/RedundantParentheses`, `Style/RedundantPercentQ`,
  `Style/RedundantRegexpCharacterClass`, `Style/RedundantRegexpEscape`, `Style/RedundantSelf`,
  `Style/RedundantSelfAssignment`, `Style/RedundantStringEscape`, `Style/RegexpLiteral`, `Style/RescueModifier`,
  `Style/RescueStandardError`, `Style/SafeNavigation`, `Style/SelfAssignment`, `Style/Semicolon`,
  `Style/SignalException`, `Style/SoleNestedConditional`, `Style/SpecialGlobalVars`, `Style/StringConcatenation`,
  `Style/StringLiterals`, `Style/StringLiteralsInInterpolation`, `Style/SuperArguments`, `Style/SwapValues`,
  `Style/SymbolArray`, `Style/SymbolLiteral`, `Style/SymbolProc`, `Style/TrailingCommaInArguments`,
  `Style/TrailingCommaInArrayLiteral`, `Style/TrailingCommaInHashLiteral`, `Style/TrivialAccessors`,
  `Style/WhileUntilModifier` and `Style/WordArray`.
