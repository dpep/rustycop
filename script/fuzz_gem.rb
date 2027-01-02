#!/usr/bin/env ruby
# frozen_string_literal: true

# script/fuzz.rb for the cops of a gem: script/fuzz_gem.rb rubocop-rspec [COP ...] [options]
#
# It has no --keep: add what it finds to tests/fixtures/ours-GEM by hand.

require_relative "fuzz/command"

GEM = ARGV.shift
# Cops of a gem can be for some files only, as those of rubocop-rspec.
DEFAULT_FILES = { "rubocop-rspec" => "a_spec.rb" }.freeze

module GemExamples
  def initialize(cop)
    @cop = cop
    files = [GEM, "ours-#{GEM}"].map { |set| File.join(Examples::FIXTURES, set, "#{cop}.json") }.select { |path| File.exist?(path) }
    @examples = files.flat_map { |path| JSON.parse(File.read(path))["examples"] }.filter_map { |example| sample(example) }
    @names = []
  end

  private

  def sample(example) = super&.tap { |sample| sample.file ||= DEFAULT_FILES[GEM] }
end

module GemComparison
  private

  def yaml(...) = super.sub("---\n", "---\nplugins: [#{GEM}]\n")
end

class << Examples
  def native
    ported = Dir[File.join(Command::ROOT, "src/cops/*/*.rs")].map { |path| key(path.split("/").last(2).join("/").delete_suffix(".rs")) }
    Dir.glob("*/*.json", base: File.join(Examples::FIXTURES, GEM)).map { |path| path.delete_suffix(".json") }
       .select { |cop| ported.include?(key(cop)) }.sort
  end
end
Examples.prepend(GemExamples)
Comparison.prepend(GemComparison)

begin
  raise Broken, "usage: script/fuzz_gem.rb GEM [COP ...] [options]" unless GEM && Dir.exist?(File.join(Examples::FIXTURES, GEM))
  raise Broken, "no --keep for the cops of a gem" if ARGV.include?("--keep")

  status = Command.new(ARGV).call
rescue StandardError => e
  warn "fuzz: #{e.is_a?(Broken) ? e.message : e.full_message}"
  status = 2
end
exit status
