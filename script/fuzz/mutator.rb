# frozen_string_literal: true

require "prism"

# Turns small Ruby sources into others that still parse. All choices come from `random`.
class Mutator
  # Code of the kinds that cops ask about, for where an example has an expression.
  ATOMS = [
    "a", "@a", "A::B", "nil", "true", "self", "1", "-1.5", ":a", "'a'", '"é漢"', '"a#{b}"', "%w[a b]", "/a/", "?a", "`a`",
    "[a, 1]", "[]", "{ a: 1, 'b' => c }", "{}", "a..b", "a.b", "a&.b", "a&.b&.c(1)", "a.b.c", "a::b", "a[0]", "a b, c", "a(b)",
    "a.b(c, d: 1)", "a(*b, **c, &d)", "a = 1", "a += 1", "a ||= b", "a.b = 1", "a&.b = 1", "a[0] = 1", "a.b += 1", "a, b = b, a", "A = 1",
    "!a", "not a", "a + b", "a == b", "a && b", "a || b", "a and b", "a ? b : c", "(a; b)", "(a)", "()", "begin; a; end",
    "if a then b else c end", "a if b", "a unless b", "a while b", "begin\n  a\nend while b", "a rescue b", "a in { b: }",
    "case a\nwhen 1 then b\nelse c\nend", "case a\nin [b, *] then b\nend", "begin\n  a\nrescue B => e\n  c\nensure\n  d\nend",
    "a { b }", "a { |b, c = 1| b }", "a.b do |c|\n  c\nend", "a(\n  b\n) { c }", "a { _1 }", "a { it }", "lambda { |a| a }", "->(a) { a }",
    "-> do\n  a\nend", "proc { a }", "a.b { c }.d", "a\n  .b\n  .c", "a(b,\n  c)", "[\n  a,\n  b\n]", "{\n  a: 1,\n  bc: 2\n}", "a <<~B\n  c\nB\n",
    "<<-A.b\n  c \#{d}\nA\n", "def a; end", "def a(b, c: 1) = b", "def self.a(b)\n  b\nend", "private def a\nend",
    "class A < B\n  a\nend", "class << self\n  a\nend", "module A\nend", "return", "return a, b", "break", "next a", "yield a", "super", "super(a)",
    "raise A, 'b'", "defined?(a)", "alias a b", "$1", "__FILE__", "a =~ /b/", "puts a", "a.nil?", "a.each { |b| b.c }",
  ].freeze

  WRAPS = [
    "(%s)", "((%s))", "!%s", "not(%s)", "%s.a", "%s&.a", "%s.a(1) { b }", "%s\n  .a", "%s[0]", "a(%s)", "a %s", "a.b(%s, c)", "a&.b(%s)", "a(b: %s)",
    "a(\n  %s\n)", "a = %s", "a =\n  %s", "a ||= %s", "a.b = %s", "a[0] = %s", "a, b = %s", "@a = %s", "A = %s", "[%s]", "[b, %s]", "[\n  %s,\n]",
    "{ a: %s }", "{\n  a: %s,\n  'bcd' => 1\n}", '"#{%s}"', "%s + a", "a + %s", "a == %s", "%s && a", "a && %s", "a || %s", "a and %s", "%s or a",
    "a ? %s : b", "%s ? a : b", "%s if a", "%s unless a", "%s while a", "%s rescue a", "return %s", "a { %s }", "a { |b| %s }",
    "a do |b|\n  %s\nend", "a.b(c) do\n  %s\nend", "a { %s }.b", "-> { %s }", "lambda do |a|\n  %s\nend", "if %s\n  a\nend", "if a\n  %s\nend",
    "if a\n  b\nelse\n  %s\nend", "if a\n  b\nelsif %s\n  c\nend", "unless a\n  %s\nend", "while a\n  %s\nend", "case %s\nwhen a\n  b\nend",
    "case a\nwhen b\n  %s\nelse\n  c\nend", "case a\nin b\n  %s\nend", "begin\n  %s\nend", "begin\n  %s\nrescue A\n  b\nend", "begin\n  a\nensure\n  %s\nend",
    "def a\n  %s\nend", "def a = %s", "def self.a(b)\n  %s\n  c\nend", "private def a\n  %s\nend", "class A\n  %s\nend", "module A\n  %s\nend",
    "class << self\n  %s\nend", "%s; a", "a; %s", "a\n%s", "%s\na", "%s\n%s", "%s\n\n\n%s", "yield(%s)", "super(%s)", "%s => a", "%s in a", "..%s",
  ].freeze

  TOKENS = {
    "&&" => %w[and ||], "||" => %w[or &&], "and" => ["&&"], "or" => ["||"], "!" => ["not ", "!!"], "not" => ["!"],
    "if" => %w[unless while], "unless" => ["if"], "while" => ["until"], "until" => ["while"], "elsif" => ["when"],
    "." => ["&.", "::", " .", ". "], "&." => [".", "&.\n"], "::" => ["."], "==" => ["!=", "===", "="], "=" => ["||=", "+=", "==", " = "],
    "," => [" ,", ",", ",\n"], "=>" => ["=> ", ":"], "+" => ["-", "<<", "\\\n+"], "{" => ["{ ", "{\n"], "}" => [" }", "\n}"],
    "(" => ["( ", " (", "(\n"], ")" => [" )", ",)", "\n)"], "[" => ["[ ", "[\n"], "]" => [" ]", ",]", "\n]"],
    "private" => %w[protected public], "def" => ["private def"], "self" => %w[a super], "nil" => %w[true []], "return" => %w[next break],
    "then" => ["\n"], "do" => ["do\n"], "end" => ["end\n", "end.a", "end if a"], "class" => ["module"], "when" => ["in"]
  }.freeze

  DELIMITERS = {
    "'" => [['"', '"'], ["%q(", ")"]], '"' => [["'", "'"], ["%(", ")"], ["%Q[", "]"]], "/" => [["%r{", "}"]],
    "{" => [["do", "end"], ["do |a|", "end"]], "do" => [["{", "}"]], "(" => [[" ", ""], ["((", "))"]],
    "%w[" => [["%w(", ")"], ["%i[", "]"]], "[" => [["{", "}"], ["(", ")"]]
  }.freeze

  NUMBERS = %w[1 0x1 1.0 1r 1.0r 1i 1_0 1e1 -1].freeze
  SPACES = ["", " ", "  ", "\t", "\n", "\n  ", "\n    ", "\n\n", " \\\n", " # a\n", "; "].freeze
  WIDE = ["é", "漢字", "😀", "e\u0301"].freeze
  STEPS = %i[replace replace replace replace replace replace wrap wrap wrap wrap respace respace respace retoken retoken reindent reindent
             swap unwrap drop respell comment widen widen navigate redelimit append line_ends].freeze
  MAX_SIZE = 4000

  def initialize(random, sources, cop)
    @random = random
    @sources = sources
    @cop = cop
    own = sources.flat_map { |source| nodes(source).map { |node| Mutator.text(node) } }
    @donors = own.uniq.select { |code| code.bytesize < 200 && valid?(code) }
  end

  # One in eight stays as it is: another example's options may be news to it.
  def call(source)
    return source if @random.rand(8).zero?

    (1 + @random.rand(5)).times { source = step(source) }
    source
  end

  # Disables the cop on a line or a few, or from one on.
  def disable(source)
    12.times do
      lines = source.lines
      (1 + @random.rand(3)).times { disable_some(lines) }
      changed = lines.join
      return changed if valid?(changed)
    end
    source
  end

  def self.valid?(source) = Prism.parse_success?(source, version: "3.4.0")

  def self.nodes(source)
    found = []
    queue = [Prism.parse(source, version: "3.4.0").value]
    while (node = queue.shift)
      found << node if node.location.length.positive?
      queue.concat(node.compact_child_nodes)
    end
    found
  end

  # In UTF-8, whatever a magic comment says.
  def self.text(piece) = piece.slice.dup.force_encoding(Encoding::UTF_8)

  def self.splice(source, from, to, text)
    (source.byteslice(0, from).b << text.b << source.byteslice(to..).b).force_encoding(Encoding::UTF_8)
  end

  private

  def valid?(source) = Mutator.valid?(source)
  def nodes(source) = Mutator.nodes(source)
  def text(piece) = Mutator.text(piece)
  def pick(list) = list.sample(random: @random)

  def step(source)
    12.times do
      changed = send(pick(STEPS), source)
      return changed if changed && changed != source && changed.bytesize < MAX_SIZE && changed.valid_encoding? && valid?(changed)
    end
    source
  end

  def put(source, node, text) = Mutator.splice(source, node.location.start_offset, node.location.end_offset, text)

  def donor = @donors.empty? || @random.rand(3).positive? ? pick(ATOMS) : pick(@donors)

  def replace(source) = (node = pick(nodes(source))) && put(source, node, donor)

  def swap(source)
    first, second = [pick(nodes(source)), pick(nodes(source))].compact.sort_by { |node| node.location.start_offset }
    return if second.nil? || first.location.end_offset > second.location.start_offset

    put(put(source, second, text(first)), first, text(second))
  end

  def wrap(source) = (node = pick(nodes(source))) && put(source, node, pick(WRAPS).gsub("%s") { text(node) })

  def unwrap(source)
    node = pick(nodes(source)) or return
    inner = pick(node.compact_child_nodes) and put(source, node, text(inner))
  end

  def drop(source) = (node = pick(nodes(source))) && put(source, node, "")

  def tokens(source) = Prism.lex(source, version: "3.4.0").value.map(&:first).reject { |token| token.type == :EOF }

  def respace(source)
    before, after = tokens(source).sort_by { |token| token.location.start_offset }.each_cons(2).to_a.then { |pairs| pick(pairs) }
    return if after.nil? || after.location.start_offset < before.location.end_offset

    Mutator.splice(source, before.location.end_offset, after.location.start_offset, pick(SPACES))
  end

  def retoken(source)
    token = pick(tokens(source).select { |candidate| TOKENS.key?(text(candidate.location)) }) or return
    put(source, token, pick(TOKENS[text(token.location)]))
  end

  # Numbers that are equal, or only look it.
  def respell(source)
    integers = tokens(source).select { |token| token.type == :INTEGER }
    integers.reverse.reduce(source) { |result, token| put(result, token, pick(NUMBERS).sub("1") { text(token.location) }) }
  end

  def reindent(source)
    lines = source.lines
    return if lines.empty?

    first = @random.rand(lines.size)
    by = pick([-4, -2, -1, 1, 2, 3, 6])
    count = pick([1, 1, 2, lines.size])
    lines.each_with_index.map do |line, i|
      next line unless i.between?(first, first + count - 1) && !line.strip.empty?

      by.positive? ? (" " * by) + line : line.sub(/\A {0,#{-by}}/, "")
    end.join
  end

  def disable_some(lines)
    at = @random.rand(lines.size + 1)
    case @random.rand(6)
    when 0 then lines.insert(at, "# rubocop:disable #{@cop}\n")
    when 1
      lines.insert(at, "# rubocop:disable #{@cop}\n")
      lines.insert(at + 1 + @random.rand(lines.size - at), "# rubocop:enable #{@cop}\n")
    else
      at = [at - 1, 0].max
      lines[at] = "#{lines[at]&.chomp} # rubocop:disable #{@cop}\n"
    end
  end

  def comment(source)
    lines = source.lines
    at = @random.rand(lines.size + 1)
    directive = pick(%w[disable enable todo])
    text = pick(["# a", "#a", "#", "# é漢 b", "  # a", "# rubocop:#{directive} #{@cop}", "=begin\na\n=end"])
    return [*lines[0...at], "#{text}\n", *lines[at..]].join if lines.empty? || @random.rand(2).zero?

    lines[at - 1] = "#{lines[at - 1].chomp} #{text}\n"
    lines.join
  end

  def widen(source)
    wide = pick(WIDE)
    found = tokens(source)
    texts = found.select { |token| %i[STRING_CONTENT COMMENT].include?(token.type) }
    names = found.select { |token| token.type == :IDENTIFIER }
    case @random.rand(3)
    when 0 then (token = pick(texts)) && put(source, token, text(token.location) + wide)
    when 1
      name = pick(names)&.then { |token| text(token.location) } or return
      names.select { |token| text(token.location) == name }.reverse.reduce(source) { |result, token| put(result, token, "é#{name}") }
    else
      node = pick(nodes(source).grep(Prism::StatementsNode)) or return
      put(source, node, "\"#{wide}\"; #{text(node)}")
    end
  end

  def navigate(source)
    call = pick(nodes(source).grep(Prism::CallNode).select(&:call_operator_loc)) or return
    at = call.call_operator_loc
    Mutator.splice(source, at.start_offset, at.end_offset, text(at) == "&." ? "." : "&.")
  end

  # Other quotes, braces and parentheses around the same content.
  def redelimit(source)
    node = pick(nodes(source).select { |candidate| candidate.respond_to?(:opening_loc) && candidate.opening_loc && candidate.closing_loc })
    return unless node

    from, to = pick(DELIMITERS.fetch(text(node.opening_loc), [["", ""]]))
    closed = Mutator.splice(source, node.closing_loc.start_offset, node.closing_loc.end_offset, to)
    Mutator.splice(closed, node.opening_loc.start_offset, node.opening_loc.end_offset, from)
  end

  def append(source) = [source, pick(["", "\n", "\n\n"]), pick(@sources)].join

  def line_ends(source)
    case @random.rand(6)
    when 0 then source.gsub(/\r?\n/, "\r\n")
    when 1 then "\n#{source}"
    when 2 then "#{source}\n"
    when 3 then "\uFEFF#{source}"
    else source.chomp
    end
  end
end
