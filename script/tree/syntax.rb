# frozen_string_literal: true

# Records what Lint/Syntax says of invalid code, for src/engine/tests.rs.
#
#   bundle exec ruby script/tree/syntax.rb > src/engine/syntax.txt
#
# A case is the source with `\n` for its newlines, then a line per offense.

require 'rubocop'

SOURCES = [
  "1 +", "foo(", "a = ", "def a\n  1\n", "foo(&a) { 1 }", "def a(B); end", "def a(@b); end",
  "def a(@@b); end", "def a($b); end", "def a; b(&); end", "def a; b(*); end",
  "def a; b(**); end", "begin; 1; else; 2; end", "class a; end", "module a; end",
  "def a; class B; end; end", "def a; module B; end; end", "def a=(b) = 1", "=begin\nfoo\n",
  "@@", "@1", "$", "proc { |x| _1 }", "-> { _1; -> { _1 } }", "def a(b, b); end",
  "_1 = 1", "/a/z", "def (1).a; end", "'abc", "foo ]", "def a; B = 1; end", "é = (\n", "}", "end",
  "a b: 1, b", "x = /(?é)/", "é = /(?aé)/", "x = /a/é", "%é1é", '"\\u{é}"', '"\\xé"'
].freeze

config = RuboCop::Config.new('AllCops' => { 'TargetRubyVersion' => 3.4 })
SOURCES.each do |code|
  source = RuboCop::AST::ProcessedSource.new(code, 3.4, 't.rb')
  cop = RuboCop::Cop::Lint::Syntax.new(config)
  offenses = RuboCop::Cop::Commissioner.new([cop]).investigate(source).offenses.sort
  puts code.gsub("\n", '\n')
  offenses.each do |o|
    at = "#{o.line}:#{o.real_column}-#{o.last_line}:#{o.real_last_column}"
    puts "#{at} #{o.severity.name} #{o.message.gsub("\n", '\n')}"
  end
  puts
end
