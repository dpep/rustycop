# frozen_string_literal: true

# usage: ours.rb FIXTURE_DIR
#
# Records what RuboCop says of the examples we wrote, `COP.rb`, into `COP.json`
# beside it. tests/fixtures/README.md describes both.

require_relative "replay"
require_relative "fixture"

dir = ARGV.fetch(0)
HEAD = /^#---(.*)\n/

def examples(cop, text)
  before, *parts = text.split(HEAD)
  abort "#{cop}.rb: starts with #---" unless before.empty?

  line = 1
  parts.each_slice(2).map do |head, source|
    spec = "ours/#{cop}.rb:#{line}"
    line += 1 + source.count("\n")
    options = head.strip.empty? ? {} : JSON.parse(head)
    fixture = { "spec" => spec, "ruby" => options.fetch("ruby", "3.4") }
    fixture["file"] = options["file"] if options["file"]
    fixture["config"] = { cop => options["config"] } if options["config"]
    fixture["source"] = Recording.encode_source(source)
    fixture.merge(answer(cop, fixture))
  end
end

def answer(cop, fixture)
  input = Fixture.expand(fixture, cop)
  parsed = RuboCop::ProcessedSource.new(Recording.decode_source(input["source"]), input["ruby"])
  abort "#{fixture["spec"]}: invalid Ruby" unless parsed.valid_syntax?

  offenses, notes = Replay.with_notes(input)
  { "offenses" => offenses, "allows" => notes }.reject { |key, value| key == "allows" && value.empty? }
end

Rustycop::Allowed.install

index = Dir.glob("#{dir}/*/*.rb").sort.map do |path|
  cop = path.delete_prefix("#{dir}/").delete_suffix(".rb")
  list = examples(cop, File.read(path))
  text = Fixture.render(cop, list)
  File.write("#{dir}/#{cop}.json", text)
  puts "#{cop}: #{list.map { |example| example["offenses"].size }.join(" ")}"
  [cop, list.size, Fixture.checksum(text)]
end
File.write("#{dir}/index.tsv", index.map { |row| row.join("\t") }.join("\n") + "\n")
