#!/usr/bin/env ruby
# frozen_string_literal: true

# Shows which cops of gems RustyCop interprets rightly where they find something. A clean project can't show that: both
# sides find nothing there, and agree.
#
# usage: bundle exec script/rubycop/controls.rb [--binary PATH] [--check | --record] [GEM ...]
#
# Makes a project of the code that the cops' own documentation calls bad, switches every cop on, and has RustyCop compare
# itself with RuboCop there, as on any first full run. Cops that found nothing get more rounds, with the options that
# their documentation names. Needs a release build and the bundle of script/fallback/Gemfile.
#
# --record writes tests/rubycop/controls.tsv: for each cop `same` and the number of offenses, `silent` if it ran but no
# example makes RuboCop find something, `left` if it gives each file with an offense to RuboCop, `differs`, or `refused`
# if it never runs here. --check compares with that file.
#
# Exit status: 0 no cop differs, and with --check none has less to show than recorded; 1 otherwise; 2 it couldn't be run.

require "fileutils"
require "json"
require "open3"
require "optparse"
require "rubocop"
require "tmpdir"

class Controls
  ROOT = File.expand_path("../..", __dir__)
  RECORD = File.join(ROOT, "tests/rubycop/controls.tsv")
  GEMS = %w[rubocop-performance rubocop-rails rubocop-rspec rubocop-capybara rubocop-factory_bot rubocop-rspec_rails].freeze
  # Where a cop without `Include` looks. Some want a model, a controller or a migration by its superclass or its path.
  USUAL = %w[app/models/NAME.rb app/controllers/NAME_controller.rb spec/models/NAME_spec.rb].freeze
  ROUNDS = 4
  # Examples often leave out what has to be around them.
  AROUND = {
    "RSpec" => ["RSpec.describe Thing do\n%send\n", "RSpec.describe Thing do\n  it 'works' do\n%s  end\nend\n"],
    "FactoryBot" => ["FactoryBot.define do\n  factory :thing do\n%s  end\nend\n"],
    "Rails" => ["class Thing < ApplicationRecord\n%send\n", "Rails.application.routes.draw do\n%send\n",
                "class AddThing < ActiveRecord::Migration[8.0]\n  def change\n%s  end\nend\n"]
  }.freeze
  # What some cops look up. They don't run if the project lacks a gem.
  PROJECT = {
    "db/schema.rb" => "ActiveRecord::Schema[8.0].define(version: 1) do\n  create_table \"users\" do |t|\n" \
                      "    t.string \"account\"\n    t.string \"name\", null: false\n  end\nend\n",
    "Gemfile.lock" => "GEM\n  remote: https://rubygems.org/\n  specs:\n    rack (3.1.0)\n    timecop (0.9.10)\n\n" \
                      "PLATFORMS\n  ruby\n\nDEPENDENCIES\n  rack\n  timecop\n"
  }.freeze
  # Code and options for cops whose documentation has none that they find something in.
  MORE = YAML.safe_load_file(File.join(__dir__, "controls.yml"))

  # A cop, its code that is bad, and the options that its documentation has examples for.
  Subject = Struct.new(:name, :examples, :options)
  Answer = Struct.new(:state, :detail)

  def initialize(gems, binary)
    @gems = gems.empty? ? GEMS : gems
    @binary = File.expand_path(binary)
    raise "no binary at #{@binary}; build it with `cargo build --release`" unless File.executable?(@binary)
  end

  def versions = ["rubocop", *@gems].map { |gem| "#{gem} #{spec(gem).version}" }

  def answers
    plugins = @gems.reject { |gem| gem == "rubocop" }
    FileUtils.cd(ROOT) { RuboCop::Plugin.integrate_plugins(RuboCop::Config.new, plugins) }
    @defaults = RuboCop::ConfigLoader.default_configuration
    subjects = @gems.flat_map { |gem| subjects(gem) }
    found = {}
    ROUNDS.times do |round|
      left = subjects.reject { |subject| found[subject.name] && !%w[silent left].include?(found[subject.name].state) }
      left.select! { |subject| subject.options[round - 1] } if round > 1
      break if left.empty?

      found.merge!(ask(subjects, left, plugins, round)) { |_, before, now| now.state == "silent" ? before : now }
    end
    found.sort.to_h
  end

  private

  def spec(gem) = Gem.loaded_specs[gem] || raise("the bundle lacks #{gem}")

  def subjects(gem)
    files = Dir[File.join(spec(gem).full_gem_path, "lib/rubocop/cop/**/*.rb")].to_h { |path| [File.realpath(path), true] }
    cops = RuboCop::Cop::Registry.global.to_a.select { |cop| files[File.realpath(Object.const_source_location(cop.name).first)] }
    cops.map { |cop| Subject.new(cop.cop_name, *documented(cop)) }
  end

  def documented(cop)
    examples = []
    options = []
    current = nil
    comment(cop).each do |line|
      case line
      when /\A\s*@example(?:\s+(\w+): (.+?)(?: \(default\))?)?\s*\z/
        options << { $1 => YAML.safe_load($2) } if $1 && !line.include?("(default)")
        current = nil
      when /\A\s*# *bad/i then examples << (current = [])
      when /\A\s*# *good/i then current = nil
      else current&.push(line)
      end
    end
    # Lines apart are often alternatives.
    code = examples.flat_map { |lines| [lines.join("\n"), *lines.join("\n").split(/\n\s*\n/)] }
    code = code.map { |text| "#{text.gsub(/^ {2}/, "").strip}\n" } + Array(MORE[cop.cop_name]).grep(String)
    options = Array(MORE[cop.cop_name]).grep(Hash) + options
    around = AROUND.select { |name, _| cop.cop_name.start_with?(name) }.values.flatten
    code = code.flat_map { |text| [text, *around.map { |outer| outer.sub("%s") { text.gsub(/^(?=.)/, "    ") } }] }.uniq
    [code.select { |text| text != "\n" && valid?(text) }, options.uniq]
  rescue Psych::Exception
    [[], []]
  end

  # That of its class.
  def comment(cop)
    path, line = Object.const_source_location(cop.name)
    above = File.readlines(path, chomp: true).first(line - 1).reverse
    above.take_while { |text| text.match?(/\A\s*#/) }.reverse.map { |text| text.sub(/\A\s*# ?/, "") }
  end

  def valid?(text) = RuboCop::ProcessedSource.new(text, 3.4).valid_syntax?

  def ask(subjects, asked, plugins, round)
    Dir.mktmpdir("controls") do |dir|
      dir = File.realpath(dir)
      subjects.each { |subject| write(dir, subject) }
      cops = round.zero? ? {} : asked.to_h { |subject| [subject.name, subject.options[round - 1]] }.compact
      config = { "AllCops" => { "EnabledByDefault" => true, "SuggestExtensions" => false, "TargetRubyVersion" => 3.4,
                                # Some cops are about older ones only.
                                "TargetRailsVersion" => round.zero? ? 8.0 : 7.1 }, **cops }
      PROJECT.each { |path, text| FileUtils.mkdir_p(File.dirname("#{dir}/#{path}")) && File.write("#{dir}/#{path}", text) }
      File.write("#{dir}/.rubocop.yml", YAML.dump({ "plugins" => plugins, **config }.reject { |_, value| value == [] }))
      report = JSON.parse(run(dir, "-f", "json", "--display-suppressed"))
      theirs = report["files"].flat_map { |file| file["offenses"].map { |offense| offense["cop_name"] } }.tally
      explain(dir, asked.map(&:name)).to_h do |cop, answer|
        # It gave up on each file with an offense, which is safe but shows nothing.
        answer = Answer.new("left", theirs[cop]) if answer.state == "silent" && theirs[cop]
        [cop, answer]
      end
    end
  end

  def write(dir, subject)
    base = subject.name.tr("/", "_").downcase
    subject.examples.each_with_index do |code, i|
      paths(subject.name).each do |path|
        path = path.include?("NAME") ? path.gsub("NAME", "#{base}_#{i}") : "#{base}_#{i}/#{path}"
        path = File.join(dir, path)
        FileUtils.mkdir_p(File.dirname(path))
        File.write(path, code)
      end
    end
  end

  def paths(cop)
    own, department = [cop, File.dirname(cop)].map { |name| Array(@defaults.for_cop(name)["Include"]).grep(String) }
    usual = own.empty? ? USUAL : []
    usual + (own.empty? ? department : own).map do |pattern|
      pattern.gsub("**/", "").sub(/\*(?=[^*]*\z)/, "NAME").tr("*", "a").sub(%r{/NAME\z}, "/NAME.rb")
    end
  end

  def explain(dir, cops)
    said = run(dir, "--explain", cops.join(","))
    blocks = said.split(/^(?=[A-Z]\w*(?:\/\w+)+$)/)
    answers = blocks.to_h { |block| [block.lines.first.chomp, answer(block[/Run by: +(.*)/, 1], dir)] }
    missing = cops - answers.keys
    raise "no answer for #{missing.first(3).join(", ")}:\n#{said[0, 400]}" if missing.any?

    answers.slice(*cops)
  end

  def answer(said, dir)
    case said
    when "RustyCop" then Answer.new("native")
    when /two agreed on \d+ files?, with (\d+) offenses?/ then Answer.new("same", $1)
    when /two agreed on|had no file to compare/ then Answer.new("silent")
    when /had another result .* at (.*)/ then Answer.new("differs", $1)
    when /can't interpret its Ruby code: (.*)/ then Answer.new("refused", $1.sub(%r{\A.*/gems/}, "").sub("#{dir}/", ""))
    else raise "can't read what --explain says: #{said.inspect}"
    end
  end

  def run(dir, *args)
    env = { "RUBOCOP_CACHE_ROOT" => "#{dir}.cache", "RUSTYCOP_RUBOCOP" => "bundle exec rubocop", "RUBOCOP_OPTS" => nil }
    out, err, status = Open3.capture3(env, @binary, *args, chdir: dir)
    raise "#{args.first} ended with #{status.exitstatus}:\n#{err[0, 1000]}" unless status.exitstatus&.between?(0, 1)

    out
  ensure
    FileUtils.rm_rf("#{dir}.cache") if args.first == "--explain"
  end
end

def read(path) = File.readlines(path, chomp: true).grep_v(/\A#/).to_h { |line| line.split("\t", 2) }

mode = nil
binary = File.join(Controls::ROOT, "target/release/rustycop")
begin
  OptionParser.new do |options|
    options.on("--binary PATH") { |path| binary = path }
    options.on("--check") { mode = :check }
    options.on("--record") { mode = :record }
  end.parse!
  controls = Controls.new(ARGV, binary)
  answers = controls.answers.reject { |_, answer| answer.state == "native" }
rescue StandardError => e
  warn "controls: #{e.message}", e.backtrace.first(3)
  exit 2
end

counts = answers.values.group_by(&:state).transform_values(&:size)
puts "#{controls.versions.join(", ")}: #{counts.map { |state, count| "#{count} #{state}" }.join(", ")}"
%w[differs left silent].each do |state|
  cops = answers.select { |_, answer| answer.state == state }
  puts "", "#{state}:", cops.map { |cop, answer| "  #{[cop, answer.detail].compact.join(": ")}" } if cops.any?
end
bad = answers.values.any? { |answer| answer.state == "differs" }
if mode == :record
  lines = answers.map { |cop, answer| [cop, answer.state, answer.detail].compact.join("\t") }
  File.write(Controls::RECORD, "# By script/rubycop/controls.rb, with #{controls.versions.join(", ")}\n#{lines.join("\n")}\n")
elsif mode == :check
  recorded = read(Controls::RECORD).select { |_, state| state.start_with?("same") }.keys
  recorded &= answers.keys unless ARGV.empty?
  lost = recorded.reject { |cop| answers[cop].nil? || answers[cop].state == "same" }
  puts "", "These were shown to be right, and aren't any more:", lost.map { |cop| "  #{cop}: #{answers[cop].state}" } if lost.any?
  bad ||= lost.any?
end
exit bad ? 1 : 0
