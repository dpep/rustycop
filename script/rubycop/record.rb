# frozen_string_literal: true

# usage: record.rb RAW.jsonl OUT.json
#
# Turns what script/record/hook.rb saw of a plugin's specs into RuboCop's answers
# for plain lint runs: each source once per cop, with a fresh cop and no config.
# Examples that need config, or a file on disk, are left out.

require "rubocop"
require_relative "../record/shared"

raw, out = ARGV
abort "usage: record.rb RAW.jsonl OUT.json" unless out

config = RuboCop::Config.new({ "AllCops" => { "TargetRubyVersion" => 3.4 } }, "/project/.rubocop.yml")
inputs = File.foreach(raw).map { |line| JSON.parse(line) }.select { |entry| entry["observed"] }
inputs = inputs.map { |entry| entry.values_at("cop", "file", "source") }.uniq.sort_by(&:to_json)
inputs.reject! { |_, file, _| file&.start_with?("/") }
examples = inputs.filter_map do |name, file, lines|
  path = file && File.expand_path(file, "/project")
  source = RuboCop::ProcessedSource.new(Recording.decode_source(lines), 3.4, path)
  source.config = config
  cop = RuboCop::Cop::Registry.global.find_by_cop_name(name)
  source.registry = RuboCop::Cop::Registry.new([cop])
  example = { "cop" => name, "path" => path, "source" => lines }.compact
  begin
    report = RuboCop::Cop::Commissioner.new([cop.new(config)], [], raise_error: true).investigate(source)
    example.merge("offenses" => Recording.offenses(report.offenses.sort))
  rescue NoMethodError => e
    warn "#{name}: #{e.message.lines.first}"
  end
end
File.write(out, "[\n#{examples.map { |example| JSON.generate(example) }.join(",\n")}\n]\n")
