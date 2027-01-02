# frozen_string_literal: true

require "fileutils"
require "json"
require "rubocop"
require "stringio"
require "yaml"
require_relative "../record/shared"

# The comparison cannot be made, so it must not look like a match.
class Broken < StandardError; end

# A correction that doubles the code each time never gets to RuboCop's 200 rounds.
RuboCop::Runner.prepend(Module.new do
  def check_for_infinite_loop(source, offenses)
    raise RuboCop::Runner::InfiniteCorrectionLoop.new(source.path, offenses) if source.raw_source.size > 50_000

    super
  end
end)

# One file to lint. `config` has the options of every cop by name, as fixtures write them.
Sample = Struct.new(:source, :file, :ruby, :config) do
  def options = [ruby, config]
end

# What both sides said of a sample. `skipped` says why there is nothing to compare.
Answer = Struct.new(:sample, :theirs, :ours, :skipped) do
  def died? = ours == Comparison::DIED["errors"]
  def differs? = skipped.nil? && theirs != ours
  # Only RuboCop's parser rejects it. Then no cop runs there, so this says nothing about the cop.
  def rejected? = differs? && theirs.any? && theirs.all? { |said| said.is_a?(Hash) && said["cop_name"] == Comparison::SYNTAX }
  def missing = theirs - ours
  def extra = ours - theirs
end

# Runs RuboCop and rustycop as their command lines do, one cop at a time, on files in `dir`.
# RuboCop remembers the directory it runs in: a process can use only one.
class Comparison
  SYNTAX = "Lint/Syntax"
  REDUNDANT = "Lint/RedundantCopDisableDirective"
  OUTPUT = 100_000_000
  DIED = { "offenses" => [], "errors" => ["rustycop crashed or did not end"] }.freeze

  # With `directives` the cop runs beside the one that finds redundant directives, and
  # offenses that a directive disables count as well.
  def initialize(binary, dir, directives: false)
    @binary = binary
    @dir = dir
    @directives = directives
    @runs = 0
  end

  # Answers in the order of the samples, `nil` where RuboCop refuses the options.
  def call(cop, samples, until_death: false)
    answers = {}.compare_by_identity
    samples.group_by(&:options).each_value do |same|
      same.each_slice(1000) { |group| run(cop, group, until_death).each { |answer| answers[answer.sample] = answer } }
    end
    samples.map { |sample| answers[sample] }
  end

  private

  def run(cop, samples, until_death)
    name = "#{cop.tr("/", "-")}.#{@runs += 1}"
    config = File.join(@dir, "#{name}.yml")
    File.write(config, yaml(samples.first, cop))
    paths = samples.each_with_index.to_h { |sample, i| [File.join(name, i.to_s, sample.file || "a.rb"), sample] }
    write(paths)
    arguments = ["--config", config, "--cache", "false", "--format", "json"]
    arguments += @directives ? ["--display-suppressed"] : ["--only", cop]
    theirs = rubocop([*arguments, *paths.keys], "#{name}.json") or return []
    ours = rustycop([*arguments, "--no-fallback"], paths, until_death:)
    unless [theirs, ours].all? { |said| said.keys.sort == paths.keys.sort }
      raise Broken, "#{cop}: of #{paths.size} files, RuboCop inspected #{theirs.size} and rustycop #{ours.size}"
    end

    answers = theirs.filter_map { |path, said| [path, answer(paths.fetch(path), said, ours[path])] if ours[path] }.to_h
    correct(arguments, answers, "#{name}.json", until_death) unless @directives
    answers.values
  ensure
    FileUtils.rm_rf([File.join(@dir, name), config, File.join(@dir, "#{name}.json")])
  end

  def write(samples)
    samples.each do |path, sample|
      path = File.join(@dir, path)
      FileUtils.mkdir_p(File.dirname(path))
      File.binwrite(path, sample.source)
    end
  end

  # Adds what both sides say and write under `-A` to the answers that are the same so far.
  def correct(arguments, answers, report, until_death)
    answers = answers.select { |_, answer| !answer.skipped && !answer.differs? && answer.theirs.any? { |offense| offense["correctable"] } }
    return if answers.empty?

    theirs = corrected(answers) { |samples| corrected_by_rubocop([*arguments, "-A"], samples, report) }
    ours = corrected(answers) { |samples| rustycop([*arguments, "-A", "--no-fallback"], samples, until_death:) }
    answers.each do |path, answer|
      next if theirs[path].nil? || ours[path].nil? || ours[path]["left"]

      answer.theirs, answer.ours = [theirs[path], ours[path]].map { |said| said["offenses"] + said.fetch("errors", []) + said["text"] }
    end
  end

  def corrected(answers)
    said = yield answers.transform_values(&:sample)
    said.to_h { |path, file| [path, file&.merge("text" => ["The corrected file:\n#{File.binread(File.join(@dir, path)).force_encoding("UTF-8")}"])] }
  end

  # Without the files on which it fails.
  def corrected_by_rubocop(arguments, samples, report)
    write(samples)
    said = rubocop([*arguments, *samples.keys], report) || {}
    said.reject { |_, file| file["errors"] }
  rescue SystemStackError
    return {} if samples.one?

    samples.each_slice((samples.size / 2.0).ceil).map { |half| corrected_by_rubocop(arguments, half.to_h, report) }.reduce(:merge)
  end

  def yaml(sample, cop)
    # Specs write styles as symbols, which a file of options can't.
    config = Recording.decode(sample.config).transform_values do |options|
      options.transform_values { |value| value.is_a?(Symbol) ? value.to_s : value }
    end
    config["AllCops"] = { "TargetRubyVersion" => sample.ruby.to_f, "SuggestExtensions" => false, "NewCops" => "disable",
                          **config.fetch("AllCops", {}) }
    if @directives
      config = config.to_h { |name, options| [name, name.include?("/") ? { **options, "Enabled" => name == cop } : options] }
      config["AllCops"]["DisabledByDefault"] = true
      config[REDUNDANT] = { "Enabled" => true }
    end
    config[cop] = { "Enabled" => true, **config.fetch(cop, {}) }
    YAML.dump(config)
  end

  def answer(sample, theirs, ours)
    skipped = if theirs["errors"] then :raised
              elsif ours["left"] then :left
              # Below 3.3 RuboCop has another parser, and what only rustycop rejects is left to it.
              elsif syntax?(ours) && (syntax?(theirs) || sample.ruby.to_f < 3.3) then :unparsed
              # What only that parser rejects is found without `directives`.
              elsif @directives && syntax?(theirs) && sample.ruby.to_f < 3.3 then :unparsed
              end
    Answer.new(sample, *[theirs, ours].map { |said| said["offenses"] + said.fetch("errors", []) }, skipped)
  end

  def syntax?(said) = said["offenses"].any? { |offense| offense["cop_name"] == SYNTAX }

  # By path; `nil` if it refuses the config. Runs in this process, which spares its start.
  def rubocop(arguments, report)
    status, errors = in_dir { RuboCop::CLI.new.run([*arguments, "--out", report]) }
    raised = errors.scan(/^(?:An error occurred while \S+ cop was inspecting|Infinite loop detected in) (.*?)(?::\d+:\d+)?(?:\.$| and caused by)/).flatten
    return if status == 2 && raised.empty?

    files = JSON.parse(File.read(File.join(@dir, report)))["files"].to_h { |file| [file["path"], file.slice("offenses")] }
    edits = files.each_value.flat_map { |file| file["offenses"] }.flat_map { |offense| offense.dig("correction", "edits") || [] }
    # Lint/UselessTimes has its text in an array.
    edits.each { |edit| edit["replacement"] = Array(edit["replacement"]).join }
    raised.each { |path| files.fetch(path.delete_prefix("#{@dir}/"))["errors"] = ["raised"] }
    files
  end

  def in_dir
    streams = [$stdout, $stderr]
    $stdout = StringIO.new
    $stderr = StringIO.new
    status = Dir.chdir(@dir) { yield }
    [status, $stderr.string]
  ensure
    $stdout, $stderr = streams
  end

  # By path. If it dies, each file is tried alone: those it dies on have that for an answer.
  # With `until_death` they are tried alone from the start, and it is `nil` for those after one.
  def rustycop(arguments, samples, until_death:)
    write(samples)
    said = limited([*arguments, *samples.keys], 2 + (samples.size / 200)) unless until_death
    return said if said

    died = false
    alone = samples.to_h do |path, sample|
      next [path, nil] if died && until_death

      # A run that died may have corrected some.
      write(path => sample)
      said = limited([*arguments, path], 1)
      died ||= said.nil?
      [path, said ? said[path] : DIED]
    end
    raise Broken, "rustycop crashes on #{samples.size} files together, and on none alone" unless died || until_death

    alone
  end

  # `nil` if it crashes, or uses more than these seconds of CPU or writes without end.
  def limited(arguments, seconds)
    out, err = %w[out err].map { |name| File.join(@dir, "#{Process.pid}.#{name}") }
    limits = { rlimit_cpu: seconds, rlimit_fsize: OUTPUT }
    Process.wait(Process.spawn(@binary, *arguments, chdir: @dir, out:, err:, **limits))
    return if $?.signaled? || $?.exitstatus > 2 || File.size(out) >= OUTPUT

    # Files that are RuboCop's are named with the reason, once for each cop or for all.
    left = File.read(err).scan(/^  (.+?): /).flatten.to_set
    JSON.parse(File.read(out))["files"].to_h do |file|
      said = file.slice("offenses", "errors")
      [file["path"], left.include?(file["path"]) ? said.merge("left" => true) : said]
    end
  rescue JSON::ParserError
    raise Broken, "rustycop printed no report (#{$?}): #{File.read(err)[0, 1000]}"
  end
end
