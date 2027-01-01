# frozen_string_literal: true

# usage: inputs.rb RAW.jsonl > INPUTS.jsonl
#        inputs.rb FIXTURE_DIR > INPUTS.jsonl
#
# What one version's specs ask, one example per line, as fixtures put it: a config holds only what
# differs from that version's defaults, so that another version can be asked the same under its own.

require "digest"
require "rubocop"
require_relative "fixture"

from = ARGV.fetch(0)
examples =
  if File.directory?(from)
    File.readlines("#{from}/index.tsv").lazy.flat_map do |row|
      cop = row.split("\t").first
      JSON.parse(File.read("#{from}/#{cop}.json"))["examples"].flat_map do |example|
        input = example.slice("spec", "ruby", "file", "bare", "prior", "config", "source")
        [[cop, input], ([cop, input.merge("source" => example["corrected"])] if example["corrected"])].compact
      end
    end
  else
    core = RuboCop::ConfigLoader.default_configuration
    File.foreach(from).lazy.map { |line| JSON.parse(line) }
        .select { |entry| entry["observed"] && core.key?(entry["cop"]) }
        .map { |entry| [entry["cop"], Fixture.from(entry)] }
  end

seen = {}
examples.each do |cop, input|
  id = Digest::MD5.hexdigest(JSON.generate([cop, input.except("spec").sort]))[0, 16]
  next if seen[id]

  seen[id] = true
  puts JSON.generate({ "id" => id, "cop" => cop, **input })
end
