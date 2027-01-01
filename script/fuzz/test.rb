#!/usr/bin/env ruby
# frozen_string_literal: true

# The tests of script/fuzz.rb: that it can fail, above all. Needs its bundle, but no binary.
#
# usage: bundle exec script/fuzz/test.rb

require "tmpdir"
require_relative "command"

COP = "Style/NilComparison"
DIR = File.realpath(Dir.mktmpdir("fuzz"))
at_exit { FileUtils.rm_rf(DIR) }
SOURCE = "def a\n  b = 1\n  c == nil\nend\n"

# Stands in for rustycop with what RuboCop said, changed by the block. `nil` is a crash.
class Parrot < Comparison
  def initialize(&change)
    super(nil, DIR)
    @change = change || :itself.to_proc
  end

  def rubocop(...) = @said = super

  def limited(arguments, _) = @change.call(Marshal.load(Marshal.dump(@said.slice(*arguments))))
end

def test(name)
  yield
  puts "ok   #{name}"
rescue StandardError => e
  puts "FAIL #{name}: #{e.full_message}"
  $failed = true
end

def equal(expected, actual)
  raise "expected #{expected.inspect}, not #{actual.inspect}" unless expected == actual
end

def sample(source = SOURCE, ruby: "3.4", config: {}) = Sample.new(source, nil, ruby, config)

def compare(*samples, &) = Parrot.new(&).call(COP, samples)

def offenses(said) = said.values.flat_map { |file| file["offenses"] }

test("the same answer is no difference") do
  answer = compare(sample).first
  equal [1, false, nil], [answer.theirs.size, answer.differs?, answer.skipped]
end

test("a file that is left to RuboCop is not compared") do
  answer = compare(sample) { |said| said.transform_values { { "offenses" => [], "left" => true } } }.first
  equal [:left, false], [answer.skipped, answer.differs?]
end

{
  "message" => "no", "severity" => "error", "correctable" => false, "cop_name" => "Style/Not",
  "correction" => { "safe" => true, "edits" => [] }, "location" => {}
}.each do |field, value|
  test("another #{field} is a difference") do
    equal true, compare(sample) { |said| said.tap { offenses(said).each { |offense| offense[field] = value } } }.first.differs?
  end
end

test("an offense more or less is a difference") do
  less = compare(sample) { |said| said.transform_values { { "offenses" => [] } } }.first
  more = compare(sample) { |said| said.transform_values { |file| { "offenses" => file["offenses"] * 2 } } }.first
  equal [true, true, ["order"]], [less.differs?, more.differs?, Shrinker.kinds(more)]
end

test("a crash is a difference, and only for its file") do
  first, second = compare(sample, sample("a\n")) { |said| said if said.size == 1 && offenses(said).empty? }
  equal [true, true, false], [first.differs?, first.died?, second.differs?]
end

test("a crash that no single file causes breaks the run") do
  compare(sample, sample("a\n")) { |said| said if said.size == 1 }
  raise "nothing raised"
rescue Broken => e
  equal true, e.message.include?("together")
end

test("a file that rustycop leaves out breaks the run") do
  compare(sample) { {} }
  raise "nothing raised"
rescue Broken => e
  equal true, e.message.include?("inspected")
end

test("syntax errors and refused options are not counted as compared") do
  equal [:unparsed, nil], [compare(sample("a(")).first.skipped, compare(sample(config: { COP => { "EnforcedStyle" => "no" } })).first]
end

test("options reach RuboCop") do
  answer = compare(sample("a.nil?\n", config: { COP => { "EnforcedStyle" => "comparison" } })).first
  equal 1, answer.theirs.size
end

test("a difference is made small, with the options it doesn't need gone") do
  deaf = Parrot.new { |said| said.transform_values { { "offenses" => [] } } }
  small = Shrinker.new(deaf, COP).call(sample(config: { COP => { "EnforcedStyle" => "predicate" } })).sample
  equal [{}, true], [small.config, small.source.size < 9]
end

test("the same seed gives the same samples, and another seed others") do
  make = ->(seed) { Examples.new(COP).samples(50, seed) }
  equal [true, false], [make.call(1) == make.call(1), make.call(1) == make.call(2)]
end

test("samples parse, and nearly all are new") do
  sources = Examples.new(COP).samples(300, 1).map(&:source)
  equal [true, true], [sources.all? { |source| Mutator.valid?(source) }, sources.uniq.size > 200]
end

Mutator::STEPS.uniq.each do |step|
  test("#{step} changes something") do
    source = "a&.b(\"c\", 1) { |d| d + 1 }\nif a && b then c end\n"
    mutator = Mutator.new(Random.new(1), [source], COP)
    equal true, Array.new(50) { mutator.send(step, source) }.compact.any? { |text| text != source && Mutator.valid?(text) }
  end
end

test("the exit status tells a match, a difference and silence apart") do
  result = ->(offenses, differing) { Command::Result.new(COP, { files: 1, refused: 0, parse: 1, compared: 1, left: 0, options: 1, firing: 1, offenses: }, differing, []) }
  status = lambda do |*arguments, results|
    shown = $stdout
    $stdout = StringIO.new
    Command.new(arguments).send(:report, results)
  ensure
    $stdout = shown
  end
  matches, differs, silent = [[1, 0], [1, 1], [0, 0]].map { |numbers| result.call(*numbers) }
  equal [0, 1, 3, 0, 1], [status.call([matches]), status.call([matches, differs]), status.call([matches, silent]),
                          status.call("--allow-silent", [silent]), status.call("--allow-silent", [silent, differs])]
end

test("an example is written as the recorder reads it") do
  example = Command.new([]).send(:example, COP, Sample.new("a\r\n", "b.rb", "2.7", { COP => { "A" => 1 }, "C/D" => { "E" => 2 } }))
  equal %(#--- {"ruby":"2.7","file":"b.rb","config":{"A":1},"others":{"C/D":{"E":2}},"source":"a\\r\\n"}\n), example
  example = Command.new([]).send(:example, COP, Sample.new("\u00a0a\n", nil, Examples::RUBY, {}))
  equal %(#--- {"source":"\\u00a0a\\n"}\n), example
end

exit($failed ? 1 : 0)
