# frozen_string_literal: true

# usage: build.rb RAW.jsonl FIXTURE_DIR INVENTORY.tsv
#
# Turns what the hook saw into one fixture file per cop. Every expectation is
# RuboCop's answer to the fixture as written, replayed away from its spec.

require "fileutils"
require "set"
require "tmpdir"
require_relative "replay"
require_relative "fixture"
require_relative "inventory"

raw, out, inventory = ARGV
abort "usage: build.rb RAW.jsonl FIXTURE_DIR INVENTORY.tsv" unless inventory

# Notes about old-style directives in the sources under test.
def quietly
  stderr = $stderr
  $stderr = StringIO.new
  yield
ensure
  $stderr = stderr
end

# The runner checks every file against the index, so that an expectation cannot
# be edited by hand unnoticed.
def fnv1a(text)
  text.each_byte.reduce(0xcbf29ce484222325) { |hash, byte| ((hash ^ byte) * 0x100000001b3) & 0xffffffffffffffff }
end

core = RuboCop::ConfigLoader.default_configuration.keys.grep(%r{/}).sort
entries = File.foreach(raw).map { |line| JSON.parse(line) }
core_entries, = entries.partition { |entry| !entry["cop"] || core.include?(entry["cop"]) }

omitted = core_entries.filter_map { |e| [e["cop"], Fixture.spec(e), e["skipped"]] if e["skipped"] }
investigations = core_entries.select { |entry| entry["observed"] }

# A spec's corrected source, found again by the example and the source it began with.
corrections = entries.select { |e| e["corrected"] }.to_h { |e| [[e["id"], e["corrected"]], e["to"]] }
results = investigations.to_h { |e| [[e["id"], e["source"]], e] }

Rustycop::Allowed.install

lint_differs = 0
replayable = Set.new
examples = {}
answer = lambda do |entry|
  fixture = Fixture.from(entry)
  input = Fixture.expand(fixture, entry["cop"])
  offenses, notes = quietly { Replay.with_notes(input) }
  # RuboCop's command line passes absolute paths, the specs relative ones.
  relative = offenses.map { |offense| offense.merge("message" => offense["message"].gsub("#{Replay::ROOT}/", "")) }
  unless relative == entry["observed"]
    # The specs correct as they go, pick their own parser, and keep one cop
    # across passes, with what it remembers of the last. If that alone explains
    # the difference, the plain lint run's answer stands.
    as_spec = quietly { Replay.call(input, engine: entry["engine"].to_sym, options: { autocorrect: true }) }
    unless as_spec == entry["observed"] || (entry["pass"] && replayable.include?(entry["id"]))
      omitted << [entry["cop"], Fixture.spec(entry), "needs more than its source and config: stubs, files on disk, options, LSP mode or an earlier file"]
      next
    end
    lint_differs += 1
  end
  replayable << entry["id"]
  fixture["offenses"] = offenses
  fixture["allows"] = notes unless notes.empty?
  fixture
rescue StandardError => e
  omitted << [entry["cop"], Fixture.spec(entry), "RuboCop raises outside the spec: #{e.class}"]
  nil
end

# The last pass of a correction is stored with the example it corrects.
final_passes = corrections.to_set { |(id, _), to| [id, to] }
investigations.each do |entry|
  next if entry["pass"] && final_passes.include?([entry["id"], entry["source"]])

  key = [entry["cop"], Fixture.from(entry).except("spec")]
  next if examples.key?(key)

  fixture = answer.call(entry) or next
  if (corrected = corrections[[entry["id"], entry["source"]]])
    last = results[[entry["id"], corrected]]
    left = last && answer.call(last)
    if left
      fixture["corrected"] = corrected
      fixture["left"] = left["offenses"] unless left["offenses"].empty?
      fixture["left_allows"] = left["allows"] if left["allows"]
    end
  end
  examples[key] = fixture
end

by_cop = examples.group_by { |(cop, _), _| cop }.transform_values { |pairs| pairs.map(&:last) }
FileUtils.rm_rf(Dir.glob("#{out}/*/"))
local = [Dir.home, Dir.tmpdir, File.realpath(Dir.tmpdir), ENV.fetch("RUBOCOP_SRC")]
index = by_cop.sort.map do |cop, list|
  path = "#{out}/#{cop}.json"
  text = Fixture.render(cop, list)
  leak = local.find { |dir| text.include?(dir) } and abort "#{cop}: a fixture names this machine's #{leak}"
  FileUtils.mkdir_p(File.dirname(path))
  File.write(path, text)
  [cop, list.size, format("%016x", fnv1a(text))]
end
File.write("#{out}/index.tsv", index.map { |row| row.join("\t") }.join("\n") + "\n")
tally = omitted.tally.sort_by { |(cop, spec, _), _| [cop, spec] }
File.write("#{out}/omitted.tsv", (["cop\tspec\treason\ttimes"] + tally.map { |row, n| [*row, n].join("\t") }).join("\n") + "\n")
Inventory.write(inventory, core, by_cop)

puts "#{investigations.size} investigations, #{examples.size} distinct examples, #{by_cop.size} of #{core.size} cops"
puts "#{examples.count { |_, f| f["corrected"] }} with a corrected source"
puts "#{examples.count { |_, f| f["allows"] }} with notes for a todo file"
puts "#{lint_differs} answers differ between a spec's run and a plain lint run; the lint run is recorded"
puts "#{omitted.size} omitted, see omitted.tsv"
puts "no example: #{(core - by_cop.keys).join(", ")}"
