# frozen_string_literal: true

# What RuboCop makes of some files with custom cops, for comparison with
# `cargo run --example ruby_cops`:
#
#     ruby script/rubycop/lint.rb COP.rb... < PATHS
#
# `ruby -r` loads what the cops' gem would, such as Active Support.
#
# One line for each cop and file with offenses, or where the cop raised.

require "rubocop"
require_relative "../record/shared"

before = RuboCop::Cop::Registry.global.to_a
ARGV.each { |path| require File.expand_path(path) }
cops = RuboCop::Cop::Registry.global.to_a - before
config = RuboCop::Config.new({ "AllCops" => { "TargetRubyVersion" => 3.4 } }, "/project/.rubocop.yml")
registry = RuboCop::Cop::Registry.new(cops)

$stdin.each_line(chomp: true) do |path|
  source = RuboCop::ProcessedSource.new(File.binread(path), 3.4, path)
  source.config = config
  source.registry = registry
  next unless source.valid_syntax?

  cops.each do |cop|
    line = { "cop" => cop.cop_name, "path" => path }
    begin
      report = RuboCop::Cop::Commissioner.new([cop.new(config)], [], raise_error: true).investigate(source)
      line["offenses"] = Recording.offenses(report.offenses.sort)
      next if line["offenses"].empty?
    rescue StandardError => e
      line["raised"] = "#{e.class}: #{e.message.lines.first}"
    end
    puts JSON.generate(line)
  end
end
