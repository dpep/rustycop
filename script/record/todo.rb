# frozen_string_literal: true

# usage: todo.rb FIXTURE_DIR OUT.json
#
# What RuboCop makes of several files: runs a cop over a few of its examples in a row, and records
# which settings would allow all of them. RuboCop's own methods do the sum here, without the hooks
# that took the examples' notes, so it checks what we make of those.

require "fileutils"
require "tmpdir"
require_relative "replay"
require_relative "fixture"

fixtures, out = ARGV
RUNS = 60
FORMATTER = RuboCop::Formatter::DisabledConfigFormatter

def run(cop, examples, dir)
  FORMATTER.config_to_allow_offenses = {}
  FORMATTER.detected_styles = {}
  RuboCop::ExcludeLimit.tmp_dir = Pathname(dir)
  FileUtils.rm_rf(Dir.glob("#{dir}/*"))
  klass = RuboCop::Cop::Registry.global.find_by_cop_name(cop)
  klass.largest_brackets = nil if klass.respond_to?(:largest_brackets=)
  examples.each { |example| Replay.call(Fixture.expand(example, cop)) }
  settings = FORMATTER.config_to_allow_offenses.fetch(cop, {}).map { |option, value| [option, value.to_s] }
  [settings, RuboCop::ExcludeLimit.read_limits(cop).sort]
end

$stderr = StringIO.new
random = Random.new(1)
lines = File.readlines("#{fixtures}/index.tsv").flat_map do |row|
  cop = row.split("\t").first
  examples = JSON.parse(File.read("#{fixtures}/#{cop}.json"))["examples"]
  noted = examples.each_index.select { |i| examples[i]["allows"] }
  # Files under one config, as in a project.
  groups = noted.group_by { |i| examples[i].slice("config", "bare", "ruby") }.values.select { |group| group.size > 1 }
  next [] if groups.empty?

  Dir.mktmpdir do |dir|
    runs = Array.new(RUNS) { groups.sample(random:).then { |group| group.sample(random.rand(2..4), random:) } }
    runs.uniq.map { |files| JSON.generate([cop, files, *run(cop, files.map { |i| examples[i] }, dir)]) }
  end
end
File.write(out, "[\n#{lines.join(",\n")}\n]\n")
puts "#{lines.size} runs over several files"
